//! Small deterministic k-means and cosine similarity.

fn distance(a: &[f32], b: &[f32]) -> f32 {
    a.iter().zip(b).map(|(x, y)| (x - y).powi(2)).sum()
}

fn nearest(point: &[f32], centers: &[Vec<f32>]) -> usize {
    (0..centers.len())
        .min_by(|&a, &b| distance(point, &centers[a]).total_cmp(&distance(point, &centers[b])))
        .unwrap_or(0)
}

/// For each non-empty cluster: its size and the index of the point closest to its center.
///
/// `points` must hold at least `k` items and `k` must be positive.
pub(crate) fn representatives(points: &[Vec<f32>], k: usize) -> Vec<(usize, usize)> {
    // Farthest-point initialisation, so results do not depend on a random seed.
    let mut centers = vec![points[0].clone()];
    while centers.len() < k {
        let gap = |p: &[f32]| distance(p, &centers[nearest(p, &centers)]);
        let next = (0..points.len())
            .max_by(|&a, &b| gap(&points[a]).total_cmp(&gap(&points[b])))
            .unwrap_or(0);
        centers.push(points[next].clone());
    }
    let mut labels = vec![usize::MAX; points.len()];
    for _ in 0..100 {
        let next: Vec<usize> = points.iter().map(|p| nearest(p, &centers)).collect();
        if next == labels {
            break;
        }
        labels = next;
        for (cluster, center) in centers.iter_mut().enumerate() {
            let members: Vec<_> = (0..points.len())
                .filter(|&i| labels[i] == cluster)
                .collect();
            if members.is_empty() {
                continue;
            }
            for (d, value) in center.iter_mut().enumerate() {
                *value = members.iter().map(|&i| points[i][d]).sum::<f32>() / members.len() as f32;
            }
        }
    }
    centers
        .iter()
        .enumerate()
        .filter_map(|(cluster, center)| {
            let members = (0..points.len()).filter(|&i| labels[i] == cluster);
            let closest = members.clone().min_by(|&a, &b| {
                distance(&points[a], center).total_cmp(&distance(&points[b], center))
            })?;
            Some((members.count(), closest))
        })
        .collect()
}

pub(crate) fn cosine(a: &[f32], b: &[f32]) -> f32 {
    let dot: f32 = a.iter().zip(b).map(|(x, y)| x * y).sum();
    let norm = |v: &[f32]| v.iter().map(|x| x * x).sum::<f32>().sqrt();
    let norms = norm(a) * norm(b);
    if norms == 0.0 { 0.0 } else { dot / norms }
}
