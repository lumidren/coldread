//! Small maths helpers that work without `std`.

/// `x` wrapped into `0..m`.
pub fn wrap(x: f32, m: f32) -> f32 {
    let r = libm::fmodf(x, m);
    if r < 0.0 {
        r + m
    } else {
        r
    }
}

/// `x` wrapped into `-m/2..m/2`.
pub fn wrap_signed(x: f32, m: f32) -> f32 {
    let r = wrap(x, m);
    if r > 0.5 * m {
        r - m
    } else {
        r
    }
}

/// `x` wrapped into `0..m`, double precision.
pub fn wrap64(x: f64, m: f64) -> f64 {
    let r = libm::fmod(x, m);
    if r < 0.0 {
        r + m
    } else {
        r
    }
}

pub fn sq(x: f32) -> f32 {
    x * x
}

/// Standard normal density.
pub fn phi(z: f32) -> f32 {
    0.398_942_3 * libm::expf(-0.5 * z * z)
}

/// Standard normal cumulative distribution.
pub fn cdf(z: f32) -> f32 {
    0.5 * (1.0 + libm::erff(z * core::f32::consts::FRAC_1_SQRT_2))
}

/// Mean and standard deviation of a slice. Zero deviation for fewer than two values.
pub fn mean_sd(xs: &[f32]) -> (f32, f32) {
    let n = xs.len();
    if n == 0 {
        return (0.0, 0.0);
    }
    let m = xs.iter().sum::<f32>() / n as f32;
    if n < 2 {
        return (m, 0.0);
    }
    let v = xs.iter().map(|x| (x - m) * (x - m)).sum::<f32>() / (n - 1) as f32;
    (m, libm::sqrtf(v))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn wraps() {
        assert!((wrap(725.0, 720.0) - 5.0).abs() < 1e-4);
        assert!((wrap(-5.0, 720.0) - 715.0).abs() < 1e-4);
        assert!((wrap_signed(715.0, 720.0) + 5.0).abs() < 1e-4);
        assert!((wrap_signed(5.0, 720.0) - 5.0).abs() < 1e-4);
    }
    #[test]
    fn normal_functions() {
        assert!((cdf(0.0) - 0.5).abs() < 1e-6);
        assert!((cdf(1.96) - 0.975).abs() < 1e-3);
        assert!((phi(0.0) - 0.39894).abs() < 1e-4);
    }
}
