//! Small statistics for the summaries.

/// 10th percentile, median and 90th percentile. NaN for an empty list.
pub fn quantiles(mut v: Vec<f64>) -> (f64, f64, f64) {
    v.retain(|x| x.is_finite());
    if v.is_empty() {
        return (f64::NAN, f64::NAN, f64::NAN);
    }
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let at = |q: f64| {
        let pos = q * (v.len() - 1) as f64;
        let i = pos.floor() as usize;
        let frac = pos - i as f64;
        if i + 1 < v.len() {
            v[i] + (v[i + 1] - v[i]) * frac
        } else {
            v[i]
        }
    };
    (at(0.1), at(0.5), at(0.9))
}

/// Wilson 95 % interval for a share `k` of `n`.
pub fn wilson(k: usize, n: usize) -> (f64, f64) {
    if n == 0 {
        return (f64::NAN, f64::NAN);
    }
    let z = 1.959_964f64;
    let (k, n) = (k as f64, n as f64);
    let p = k / n;
    let den = 1.0 + z * z / n;
    let mid = (p + z * z / (2.0 * n)) / den;
    let half = z * ((p * (1.0 - p) / n + z * z / (4.0 * n * n)).sqrt()) / den;
    ((mid - half).max(0.0), (mid + half).min(1.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quantiles_of_a_ramp() {
        let v: Vec<f64> = (0..=100).map(|x| x as f64).collect();
        let (lo, med, hi) = quantiles(v);
        assert!((lo - 10.0).abs() < 1e-9 && (med - 50.0).abs() < 1e-9 && (hi - 90.0).abs() < 1e-9);
        assert!(quantiles(vec![]).1.is_nan());
        assert_eq!(quantiles(vec![3.0]).1, 3.0);
    }

    #[test]
    fn wilson_matches_known_values() {
        // 0 of 100: upper bound about 3.7 %. 50 of 100: about 40 % to 60 %.
        let (lo, hi) = wilson(0, 100);
        assert_eq!(lo, 0.0);
        assert!((hi - 0.037).abs() < 0.002, "{hi}");
        let (lo, hi) = wilson(50, 100);
        assert!((lo - 0.404).abs() < 0.003 && (hi - 0.596).abs() < 0.003);
        let (lo, hi) = wilson(100, 100);
        assert!(lo > 0.96 && hi == 1.0);
    }
}
