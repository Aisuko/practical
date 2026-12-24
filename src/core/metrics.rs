//! Calibration metrics over `(confidence, is_correct)` pairs.

/// Brier score, or `None` without samples.
pub fn brier(samples: &[(f64, bool)]) -> Option<f64> {
    let sum: f64 = samples
        .iter()
        .map(|&(p, correct)| (p - f64::from(u8::from(correct))).powi(2))
        .sum();
    (!samples.is_empty()).then(|| sum / samples.len() as f64)
}

/// Expected calibration error (L1) over equal-width bins `(a, b]`.
///
/// `None` without samples or bins.
pub fn ece(samples: &[(f64, bool)], bins: usize) -> Option<f64> {
    if samples.is_empty() || bins == 0 {
        return None;
    }
    // Per bin: sum of confidences and number correct.
    let mut totals = vec![(0.0, 0.0); bins];
    for &(p, correct) in samples {
        let bin = ((p.clamp(0.0, 1.0) * bins as f64).ceil() as usize).clamp(1, bins) - 1;
        totals[bin].0 += p.clamp(0.0, 1.0);
        totals[bin].1 += f64::from(u8::from(correct));
    }
    let gap: f64 = totals.iter().map(|(conf, acc)| (acc - conf).abs()).sum();
    Some(gap / samples.len() as f64)
}
