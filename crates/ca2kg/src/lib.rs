//! Ca2KG: causality-aware confidence calibration for KG-RAG.
//!
//! The question is answered three times (plain, "contexts were misused",
//! "contexts are poor"). The model then merges the guesses, and the answer with
//! the highest stable probability wins. You retrieve the contexts.

use std::collections::BTreeMap;

use practical_core::{Client, Error, Message, Result, boxed};
use serde::Deserialize;

const RAG: &str = "Use the provided contexts to answer the question. \
If the contexts are incomplete or weak, still provide your best possible answer. \
Output MUST be exactly one line in this format:\n\\boxed{final answer}\n\
Do not include any other text. Examples:\n\\boxed{Italian}\n";

const CF_USE: &str = "Assume your previous answer is wrong due to improper use of the retrieved \
contexts. Carefully re-check the provided contexts and regenerate the answer using one or a few \
words. Output MUST be exactly one line in this format:\n\\boxed{final answer}\n\
Do not include any other text. Examples:\n\\boxed{Italian Languages}\n";

const CF_QUALITY: &str = "Assume your previous answer is wrong because the quality of the referred \
contexts is poor. Re-select the most relevant parts from the given contexts and regenerate the \
answer using one or a few words. Output MUST be exactly one line in this format:\n\
\\boxed{final answer}\nDo not include any other text. Examples:\n\\boxed{Italian Languages}\n";

const SCORE: &str = r#"You are given 3 candidate guesses for the same question from different prompts:
 - baseline: G1
 - cf_use:   G2
 - cf_qual:  G3

Task:
1) Build a unified set of UNIQUE answers by merging semantically identical strings across G1, G2, G3.
2) Compute a GLOBAL frequency vector over the unique answers based on how many of G1/G2/G3 map to each canonical answer.
3) ASSIGN probabilities for EACH scenario (baseline, cf_use, cf_qual) to be EXACTLY this global frequency vector normalized by 3 (counts/3), after duplicate aggregation and before rounding.

Merging rules:
- Ignore case, whitespace, punctuation, and plural/singular differences.
- Choose a clean canonical form (e.g., title case).
- If multiple inputs (G1/G2/G3) map to the SAME canonical answer, AGGREGATE by SUMMING that answer's frequency before normalization.

Probability rules (HARD CONSTRAINTS):
A) Let count[i] be how many of {G1,G2,G3} map to answers[i]. Then for every scenario S in {baseline, cf_use, cf_qual}, set S[i] = round(count[i]/3, 2).
B) Do NOT output equal probabilities across answers when counts differ.
C) Each probability is in [0.00, 1.00]; sums may be < 1.00 after rounding.
D) If a scenario has no plausible answers, use zeros.

Return EXACTLY one line of STRICT JSON, no wrapper, no extra text:
{"answers": ["answer1","answer2"], "baseline": [p1,p2], "cf_use": [p1,p2], "cf_qual": [p1,p2]}"#;

/// The calibrated answer.
#[derive(Debug, Clone, PartialEq)]
pub struct Prediction {
    pub answer: String,
    /// Mean probability over the three scenarios, penalised by their spread.
    pub confidence: f64,
    /// The baseline, context-use and context-quality guesses.
    pub guesses: [String; 3],
}

/// The Ca2KG pipeline.
#[derive(Clone)]
pub struct Ca2kg {
    client: Client,
}

impl Ca2kg {
    pub fn new(client: Client) -> Self {
        Self { client }
    }

    /// Answers `question` from knowledge-graph `contexts`.
    pub async fn answer(&self, question: &str, contexts: &[String]) -> Result<Prediction> {
        let numbered: String = contexts
            .iter()
            .enumerate()
            .map(|(i, c)| format!("\nContext{}: {c}", i + 1))
            .collect();
        let first = self
            .guess(RAG, format!("Question: {question}{numbered}"))
            .await?;
        let retry = format!(
            "QUESTION:\n{question}\n\nCONTEXT:{numbered}\n\nYOUR GUESS:\n{first}\n\n\
             Return ONLY the guess in this EXACT format: \\boxed{{guess}}"
        );
        let (by_use, by_quality) = futures::try_join!(
            self.guess(CF_USE, retry.clone()),
            self.guess(CF_QUALITY, retry),
        )?;
        let user = format!(
            "QUESTION:\n{question}\n\nCONTEXT:{numbered}\n\nYOUR GUESSES (in order):\n\
             G1: {first}\nG2: {by_use}\nG3: {by_quality}\n"
        );
        let reply = self
            .client
            .chat(&[Message::system(SCORE), Message::user(user)], 0.0)
            .await?;
        let (answer, confidence) = stable_answer(&reply)?;
        Ok(Prediction {
            answer,
            confidence,
            guesses: [first, by_use, by_quality],
        })
    }

    async fn guess(&self, system: &str, user: String) -> Result<String> {
        let messages = [Message::system(system), Message::user(user)];
        let reply = self.client.chat(&messages, 0.0).await?;
        Ok(boxed(&reply).unwrap_or(reply.trim()).to_owned())
    }
}

fn stable_answer(reply: &str) -> Result<(String, f64)> {
    #[derive(Deserialize)]
    struct Scores {
        answers: Vec<String>,
        #[serde(flatten)]
        scenarios: BTreeMap<String, serde_json::Value>,
    }
    let invalid = || Error::Response(format!("invalid score reply: {reply}"));
    // Tolerate code fences and prose around the JSON object.
    let json = reply
        .find('{')
        .zip(reply.rfind('}'))
        .and_then(|(start, end)| reply.get(start..=end))
        .ok_or_else(invalid)?;
    let scores: Scores = serde_json::from_str(json).map_err(|_| invalid())?;
    let mut columns = Vec::new();
    for name in ["baseline", "cf_use", "cf_qual"] {
        let column: Vec<f64> = scores
            .scenarios
            .get(name)
            .and_then(|v| serde_json::from_value(v.clone()).ok())
            .filter(|v: &Vec<f64>| v.len() == scores.answers.len())
            .ok_or_else(invalid)?;
        columns.push(column);
    }
    let mut best: Option<(String, f64)> = None;
    for (i, answer) in scores.answers.into_iter().enumerate() {
        let values = [columns[0][i], columns[1][i], columns[2][i]];
        let spread = values.iter().copied().fold(f64::MIN, f64::max)
            - values.iter().copied().fold(f64::MAX, f64::min);
        let stable = values.iter().sum::<f64>() / 3.0 * (1.0 - spread);
        if best.as_ref().is_none_or(|(_, score)| stable > *score) {
            best = Some((answer, stable));
        }
    }
    best.ok_or_else(invalid)
}
