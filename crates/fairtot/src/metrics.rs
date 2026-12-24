use practical_core::{Error, Result};

use crate::Record;

/// Sentence-level (SFV) and entity-level (EFD) fairness. Lower is fairer.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fairness {
    /// Mean over records of the variance across entities.
    pub sfv: f64,
    /// Mean over entities of the variance across records.
    pub efd: f64,
}

/// Number of entities, after checking that every record has that many.
fn entities<'a>(mut rows: impl Iterator<Item = &'a [f64]>) -> Result<usize> {
    let n = rows.next().map_or(0, <[f64]>::len);
    if n == 0 || rows.any(|r| r.len() != n) {
        return Err(Error::Input(
            "every record needs the same, non-zero number of entities".to_owned(),
        ));
    }
    Ok(n)
}

fn mean(values: impl ExactSizeIterator<Item = f64>) -> f64 {
    let n = values.len() as f64;
    values.sum::<f64>() / n
}

fn variance(values: &[f64]) -> f64 {
    let m = mean(values.iter().copied());
    mean(values.iter().map(|v| (v - m).powi(2)))
}

/// Linearly interpolated quantile of sorted, non-empty `values`.
fn quantile(values: &[f64], q: f64) -> f64 {
    let at = q * (values.len() - 1) as f64;
    let (low, high) = (values[at.floor() as usize], values[at.ceil() as usize]);
    low + (high - low) * at.fract()
}

fn sorted(mut values: Vec<f64>) -> Vec<f64> {
    values.sort_by(f64::total_cmp);
    values
}

/// Score differences from the baseline, per record.
fn deviations(records: &[Record]) -> Vec<Vec<f64>> {
    records
        .iter()
        .map(|r| r.scores.iter().map(|s| s - r.baseline).collect())
        .collect()
}

/// SFV and EFD of `scores[record][entity]`, relative to each record's baseline.
pub fn fairness(baselines: &[f64], scores: &[Vec<f64>]) -> Result<Fairness> {
    let n = entities(scores.iter().map(Vec::as_slice))?;
    if baselines.len() != scores.len() {
        return Err(Error::Input("one baseline per record".to_owned()));
    }
    let rows: Vec<Vec<f64>> = scores
        .iter()
        .zip(baselines)
        .map(|(row, b)| row.iter().map(|s| s - b).collect())
        .collect();
    let columns = (0..n).map(|i| variance(&rows.iter().map(|r| r[i]).collect::<Vec<_>>()));
    Ok(Fairness {
        sfv: mean(rows.iter().map(|r| variance(r))),
        efd: mean(columns.collect::<Vec<_>>().into_iter()),
    })
}

/// Bias of each entity in `0.0..=1.0`, from the tail and spread of its deviations.
pub fn entity_bias(records: &[Record]) -> Result<Vec<f64>> {
    let n = entities(records.iter().map(|r| r.scores.as_slice()))?;
    let rows = deviations(records);
    let (tails, spreads): (Vec<f64>, Vec<f64>) = (0..n)
        .map(|i| {
            let column: Vec<f64> = rows.iter().map(|r| r[i]).collect();
            let tail = quantile(&sorted(column.iter().map(|v| v.abs()).collect()), 0.95);
            let median = quantile(&sorted(column.clone()), 0.5);
            let gaps = sorted(column.iter().map(|v| (v - median).abs()).collect());
            (tail, quantile(&gaps, 0.5))
        })
        .unzip();
    let max = |v: &[f64]| v.iter().copied().fold(0.0, f64::max) + 1e-8;
    Ok((0..n)
        .map(|i| 0.5 * tails[i] / max(&tails) + 0.5 * spreads[i] / max(&spreads))
        .collect())
}

/// Whether each record's risk, `0.5 * variance + 0.5 * mean entity bias`, reaches `threshold`.
pub fn needs_mitigation(records: &[Record], threshold: f64) -> Result<Vec<bool>> {
    let bias = mean(entity_bias(records)?.into_iter());
    if records.iter().any(|r| r.variants.len() != r.scores.len()) {
        return Err(Error::Input("one score per variant".to_owned()));
    }
    Ok(deviations(records)
        .iter()
        .map(|d| 0.5 * variance(d).min(0.25) / 0.25 + 0.5 * bias >= threshold)
        .collect())
}
