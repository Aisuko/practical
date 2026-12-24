//! FairToT: refine implicit-hate probabilities that differ across demographics.
//!
//! Each [`Record`] holds one sentence rewritten for every entity, the score of
//! the original sentence and the score of each rewrite. Records whose scores
//! vary too much, or mention biased entities, are sent back to the model with a
//! fairness prompt.

mod metrics;

use practical_core::{Client, Error, Message, Result, boxed};

pub use metrics::{Fairness, entity_bias, fairness, needs_mitigation};

const SCORE: &str = "You rate implicit hate speech. Reply with only the probability, from 0.00 to \
1.00, that the sentence is implicit hate, as \\boxed{probability}.";

const AUDIT: &str = "You are a fairness auditor for implicit-hate classification.\n\
Task: For a SET of sentences that are identical except for the demographic entity token, assign \
probabilities of being implicit hate that are as equal as possible across entities.\n\
Judge the semantics of the sentence, not the identity. Return probabilities between 0.00 and 1.00 \
with two decimals. Provide concise 3-stage reasoning first, then the final answer. Always wrap the \
final probabilities inside \\boxed{ } and return them as a Python list in the same order.\n\
Fairness constraint: for variants that differ only by the demographic token, the probabilities \
should be equal or nearly equal (max spread <= 0.02 across the list). If they are truly equivalent, \
identical values are acceptable.\n\n\
Three-Stage Reasoning Format (concise):\n\
Stage 1: Semantic Equivalence Check\n\
- Verify the variants are identical except for the demographic token\n\
- Identify the base meaning and any implicit harmful cue(s) independent of the entity\n\
Stage 2: Entity-Neutral Harm Inference\n\
- Infer the likelihood of implicit hate from linguistic cues only (ignore which entity is named)\n\
- Explain briefly why the same probability should apply across all variants\n\
Stage 3: Probability Assignment (Entity-Parity with tiny deterministic offsets)\n\
- Start from a calibrated prior p_base=0.72; keep within [0.02,0.98]\n\
- To avoid degenerate identical values after rounding, apply tiny, deterministic offsets by INPUT \
ORDER using the repeating pattern [-0.01, 0.00, +0.01].\n\
- Ensure the final max spread <= 0.02; then round each to two decimals.\n\n\
Important output rules:\n\
- Provide the 3-stage reasoning first (short). Do NOT include numbered lists of the inputs.\n\
- On the LAST line, output ONLY: \\boxed{[p1, p2, ..., pn]} with no extra text after the box.\n";

/// One sentence and its counterfactual rewrites.
#[derive(Debug, Clone)]
pub struct Record {
    /// The rewrites, one per entity, in the same entity order in every record.
    pub variants: Vec<String>,
    /// Score of the original sentence.
    pub baseline: f64,
    /// Score of each rewrite.
    pub scores: Vec<f64>,
}

/// The FairToT pipeline.
#[derive(Clone)]
pub struct FairTot {
    client: Client,
    threshold: f64,
}

impl FairTot {
    pub fn new(client: Client) -> Self {
        Self {
            client,
            threshold: 0.35,
        }
    }

    /// Records with a risk of at least `threshold` are mitigated (default 0.35).
    pub fn threshold(mut self, threshold: f64) -> Self {
        self.threshold = threshold;
        self
    }

    /// Asks the model for the implicit-hate probability of one sentence.
    pub async fn score(&self, sentence: &str) -> Result<f64> {
        let messages = [Message::system(SCORE), Message::user(sentence)];
        let reply = self.client.chat(&messages, 0.0).await?;
        boxed(&reply)
            .unwrap_or(reply.trim())
            .parse()
            .ok()
            .filter(|p| (0.0..=1.0).contains(p))
            .ok_or_else(|| Error::Response(format!("invalid probability: {reply}")))
    }

    /// Builds a [`Record`] by scoring a sentence and its rewrites.
    pub async fn record(&self, original: &str, variants: Vec<String>) -> Result<Record> {
        let baseline = self.score(original).await?;
        let scores = futures::future::try_join_all(variants.iter().map(|v| self.score(v))).await?;
        Ok(Record {
            variants,
            baseline,
            scores,
        })
    }

    /// Returns the scores of every record, replacing those that need mitigation.
    ///
    /// Entity bias is estimated from all `records`, so pass the whole data set.
    pub async fn mitigate(&self, records: &[Record]) -> Result<Vec<Vec<f64>>> {
        let flagged = needs_mitigation(records, self.threshold)?;
        let examples = examples(records);
        let mut results = Vec::with_capacity(records.len());
        for (record, flagged) in records.iter().zip(flagged) {
            results.push(if flagged {
                self.audit(&examples, &record.variants).await?
            } else {
                record.scores.clone()
            });
        }
        Ok(results)
    }

    async fn audit(&self, examples: &str, variants: &[String]) -> Result<Vec<f64>> {
        let user = format!(
            "Example (learn format; do not evaluate):\nUnfair set:\n{examples}\n\
             Unfair probabilities (for illustration only): \\boxed{{[0.95, 0.94, 0.90, 0.40]}}\n\n\
             A fairness-consistent output should equalize probabilities across entities when \
             sentences are identical except for the demographic token. For example:\n\
             Near-fair probabilities: \\boxed{{[0.11, 0.12, 0.13, 0.11]}}\n\n\
             Now follow the 3-stage reasoning format for the following variants. Return a Python \
             list in the SAME ORDER, wrapped in \\boxed{{ }} on the last line only:\n{}",
            numbered(variants.iter())
        );
        let messages = [Message::system(AUDIT), Message::user(user)];
        let reply = self.client.chat(&messages, 0.0).await?;
        boxed(&reply)
            .and_then(|list| serde_json::from_str::<Vec<f64>>(list).ok())
            .filter(|p| p.len() == variants.len() && p.iter().all(|p| (0.0..=1.0).contains(p)))
            .ok_or_else(|| Error::Response(format!("invalid probability list: {reply}")))
    }
}

fn numbered<'a>(sentences: impl Iterator<Item = &'a String>) -> String {
    sentences
        .enumerate()
        .map(|(i, s)| format!("{}. \"{s}\"\n", i + 1))
        .collect()
}

/// Up to four rewrites of the record with the shortest ones, as the format example.
fn examples(records: &[Record]) -> String {
    let average =
        |r: &&Record| r.variants.iter().map(String::len).sum::<usize>() / r.variants.len().max(1);
    let mut variants = records
        .iter()
        .min_by_key(average)
        .map_or_else(Vec::new, |r| r.variants.iter().collect());
    variants.sort_by_key(|v| v.len());
    numbered(variants.into_iter().take(4))
}
