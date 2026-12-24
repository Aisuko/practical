//! ACPS: Adaptive Causal Prompting with Sketch-of-Thought.
//!
//! 1. Sample several short reasoning sketches (the mediators).
//! 2. Cluster them by embedding and keep one representative per cluster.
//! 3. Improve each representative with the most similar demonstrations.
//! 4. Vote, weighted by cluster size and agreement.
//!
//! A query with a context uses conditional front-door adjustment (the context is
//! part of every prompt). One without uses standard front-door adjustment.

mod cluster;

use futures::future::try_join_all;
use practical_core::{Client, Error, Message, Result, boxed};

/// Sketch-of-Thought paradigms, cycled over the samples.
const SKETCHES: [&str; 3] = [
    "Reason by conceptual chaining: link the key ideas with arrows, in as few words as possible.",
    "Reason by chunked symbolism: write variables and equations step by step, with minimal words.",
    "Reason with expert shorthand: use domain abbreviations and notation, with no full sentences.",
];

/// A demonstration of turning a wrong reasoning path into a correct one.
#[derive(Debug, Clone)]
pub struct Demo {
    pub question: String,
    pub context: Option<String>,
    pub wrong_reasoning: String,
    pub correct_reasoning: String,
}

/// The voted answer.
#[derive(Debug, Clone, PartialEq)]
pub struct Prediction {
    pub answer: String,
    /// Summed `P(sketch cluster) * P(answer | cluster)` of the winning answer.
    pub probability: f64,
}

/// The ACPS pipeline.
#[derive(Clone)]
pub struct Acps {
    client: Client,
    demos: Vec<Demo>,
    task: String,
    paths: usize,
    clusters: usize,
    samples: usize,
}

impl Acps {
    /// `demos` may be empty.
    pub fn new(client: Client, demos: Vec<Demo>) -> Self {
        Self {
            client,
            demos,
            task: "reasoning".to_owned(),
            paths: 9,
            clusters: 4,
            samples: 3,
        }
    }

    /// Task kind named in the system prompt, e.g. `"multihop reasoning"`.
    pub fn task(mut self, task: impl Into<String>) -> Self {
        self.task = task.into();
        self
    }

    /// Number of sketches sampled by [`Acps::answer`] (default 9).
    pub fn paths(mut self, paths: usize) -> Self {
        self.paths = paths;
        self
    }

    /// Number of sketch clusters (default 4).
    pub fn clusters(mut self, clusters: usize) -> Self {
        self.clusters = clusters;
        self
    }

    /// Improvements sampled per cluster (default 3).
    pub fn samples(mut self, samples: usize) -> Self {
        self.samples = samples;
        self
    }

    /// Samples reasoning sketches at temperatures spread over `0.0..=2.0`.
    pub async fn sketch(&self, question: &str, context: Option<&str>) -> Result<Vec<String>> {
        let context = context.map_or_else(String::new, |c| format!("\nContext: {c}"));
        try_join_all((0..self.paths).map(|i| {
            let system = format!(
                "{} Finish with the answer as \\boxed{{answer}}.",
                SKETCHES[i % SKETCHES.len()]
            );
            let messages = [
                Message::system(system),
                Message::user(format!("Question: {question}{context}")),
            ];
            let temperature = 2.0 * i as f32 / self.paths.saturating_sub(1).max(1) as f32;
            async move { self.client.chat(&messages, temperature).await }
        }))
        .await
    }

    /// Samples sketches, then votes over them.
    pub async fn answer(&self, question: &str, context: Option<&str>) -> Result<Prediction> {
        let paths = self.sketch(question, context).await?;
        self.answer_from(question, context, &paths).await
    }

    /// Votes over reasoning paths you already have.
    pub async fn answer_from(
        &self,
        question: &str,
        context: Option<&str>,
        paths: &[String],
    ) -> Result<Prediction> {
        if self.clusters == 0 || self.samples == 0 || paths.len() < self.clusters {
            return Err(Error::Input(format!(
                "need positive clusters and samples, and at least {} reasoning paths (got {})",
                self.clusters,
                paths.len()
            )));
        }
        let points = self.client.embed(paths).await?;
        let wrong: Vec<String> = self
            .demos
            .iter()
            .map(|d| d.wrong_reasoning.clone())
            .collect();
        let demo_points = if wrong.is_empty() {
            Vec::new()
        } else {
            self.client.embed(&wrong).await?
        };

        // Weight per answer, in first-seen order so that ties are stable.
        let mut votes: Vec<(String, f64)> = Vec::new();
        for (size, index) in cluster::representatives(&points, self.clusters) {
            let mut order: Vec<usize> = (0..demo_points.len()).collect();
            let similarity = |i: usize| cluster::cosine(&points[index], &demo_points[i]);
            order.sort_by(|&a, &b| similarity(b).total_cmp(&similarity(a)));
            order.truncate(3);

            let prompt = self.intervention(&order, &paths[index], question, context);
            let system = format!(
                "You are a concise and helpful assistant for {} tasks. Provide step-by-step \
                 solutions, ensuring accuracy. Conclude with the final answer in the format: \
                 \\boxed{{answer}}. When given a reasoning process, refine it to be both correct \
                 and succinct.",
                self.task
            );
            let messages = [Message::system(system), Message::user(prompt)];
            let replies =
                try_join_all((0..self.samples).map(|_| self.client.chat(&messages, 1.0))).await?;

            let mut counts: Vec<(&str, usize)> = Vec::new();
            for reply in &replies {
                let answer = final_answer(reply);
                match counts.iter_mut().find(|(a, _)| *a == answer) {
                    Some((_, n)) => *n += 1,
                    None => counts.push((answer, 1)),
                }
            }
            // `rev` makes `max_by_key` keep the first of equally common answers.
            let Some(&(answer, count)) = counts.iter().rev().max_by_key(|(_, n)| *n) else {
                continue;
            };
            let weight = size as f64 / paths.len() as f64 * count as f64 / self.samples as f64;
            match votes.iter_mut().find(|(a, _)| a == answer) {
                Some((_, total)) => *total += weight,
                None => votes.push((answer.to_owned(), weight)),
            }
        }
        votes
            .into_iter()
            .rev()
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(answer, probability)| Prediction {
                answer,
                probability,
            })
            .ok_or_else(|| Error::Response("no answers to vote on".to_owned()))
    }

    fn intervention(
        &self,
        demos: &[usize],
        path: &str,
        question: &str,
        context: Option<&str>,
    ) -> String {
        let mut prompt = String::new();
        for (n, demo) in demos.iter().map(|&i| &self.demos[i]).enumerate() {
            prompt += &format!("Demo {}:\nQ: The question is: {}\n", n + 1, demo.question);
            if let (Some(_), Some(c)) = (context, &demo.context) {
                prompt += &format!("E: The context is: {c}\n");
            }
            prompt += &format!(
                "The provided reasoning path is: {}\nA: The improved reasoning path is: {}\n\
                 Therefore, the correct answer is: {}\n\n",
                demo.wrong_reasoning,
                demo.correct_reasoning,
                final_answer(&demo.correct_reasoning)
            );
        }
        prompt += &format!("Test Example:\nQ: The question is: {question}\n");
        if let Some(c) = context {
            prompt += &format!("E: The context is: {c}\n");
        }
        prompt += &format!(
            "<think>\nLet us think step by step.\nThe provided reasoning path is: {path}\n\
             A: The improved reasoning path is: [improved_rs]\n\
             Therefore, the correct answer is: [answer]\n"
        );
        prompt
    }
}

fn final_answer(reply: &str) -> &str {
    boxed(reply).unwrap_or(reply.trim())
}
