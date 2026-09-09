//! The engine COLDREAD builds inside itself.
//!
//! An event-based, mean-value model: one step is one firing. It is deliberately not
//! the crank-angle simulation used for the hidden engines. Every coefficient starts
//! from a physical prior with a wide variance and is corrected by what the pins say.
//! Nothing here is a grid or a lookup: each relation is a short formula whose few
//! coefficients are learned on the engine it is bolted to, and each learner keeps a
//! covariance, so the model knows where it is guessing.
//!
//! Units: air and fuel in milligrams per cylinder per cycle, flows in mg/s, manifold
//! pressure in sensor volts (the sensor's scale is never needed, see
//! docs/identifiability.md), speed as n = rpm / 1000, energy as half the crank
//! speed squared (rad^2/s^2), work per firing in the same unit.

use crate::math::{cdf, phi, sq};
use libm::sqrtf;

/// Recursive least squares with exponential forgetting.
#[derive(Clone, Copy, Debug)]
pub struct Rls<const N: usize> {
    pub w: [f32; N],
    pub p: [[f32; N]; N],
    pub forget: f32,
    pub updates: u32,
}

impl<const N: usize> Rls<N> {
    pub fn new(w: [f32; N], var: [f32; N], forget: f32) -> Self {
        let mut p = [[0.0; N]; N];
        for i in 0..N {
            p[i][i] = var[i];
        }
        Rls { w, p, forget, updates: 0 }
    }
    pub fn predict(&self, x: &[f32; N]) -> f32 {
        let mut y = 0.0;
        for i in 0..N {
            y += self.w[i] * x[i];
        }
        y
    }
    /// Variance of the prediction at `x` (how much the model is guessing there).
    pub fn var(&self, x: &[f32; N]) -> f32 {
        let mut v = 0.0;
        for i in 0..N {
            let mut r = 0.0;
            for j in 0..N {
                r += self.p[i][j] * x[j];
            }
            v += x[i] * r;
        }
        v.max(0.0)
    }
    /// One observation `y` at `x` with measurement variance `r`. Returns the residual before the update.
    pub fn update(&mut self, x: &[f32; N], y: f32, r: f32) -> f32 {
        let mut px = [0.0f32; N];
        for i in 0..N {
            for j in 0..N {
                px[i] += self.p[i][j] * x[j];
            }
        }
        let mut s = r * self.forget;
        for i in 0..N {
            s += x[i] * px[i];
        }
        let e = y - self.predict(x);
        if s <= 1.0e-20 || !e.is_finite() {
            return e;
        }
        for i in 0..N {
            self.w[i] += px[i] * e / s;
        }
        for i in 0..N {
            for j in 0..N {
                self.p[i][j] = (self.p[i][j] - px[i] * px[j] / s) / self.forget;
            }
        }
        // Keep the covariance from blowing up in directions that are never excited.
        for i in 0..N {
            self.p[i][i] = self.p[i][i].min(1.0e6);
        }
        self.updates = self.updates.saturating_add(1);
        e
    }
}

/// A belief about when knock happens: a probit model with a Gaussian belief over its weights,
/// updated one firing at a time (assumed-density filtering).
#[derive(Clone, Copy, Debug)]
pub struct KnockBelief {
    pub w: [f32; 4],
    pub p: [[f32; 4]; 4],
    pub seen_knock: u32,
    pub seen_quiet: u32,
}

impl KnockBelief {
    /// Prior: assume the engine knocks easily at high load until shown otherwise.
    pub fn prior() -> KnockBelief {
        let mut p = [[0.0; 4]; 4];
        p[0][0] = 2.0;
        p[1][1] = 0.3;
        p[2][2] = 1.0;
        p[3][3] = 0.3;
        KnockBelief { w: [0.5, 1.2, 4.0, -0.6], p, seen_knock: 0, seen_quiet: 0 }
    }
    /// Features: 1, advance relative to best-torque timing (per 10 degrees), load above 0.8, speed.
    pub fn x(adv_rel: f32, load: f32, n: f32) -> [f32; 4] {
        [1.0, adv_rel / 10.0, load - 0.8, (n - 2.0) / 2.0]
    }
    fn mv(&self, x: &[f32; 4]) -> (f32, f32) {
        let mut m = 0.0;
        let mut v = 1.0; // cycle-to-cycle scatter of the knock index
        for i in 0..4 {
            m += self.w[i] * x[i];
            for j in 0..4 {
                v += x[i] * self.p[i][j] * x[j];
            }
        }
        (m, v.max(1.0))
    }
    /// Probability that this firing knocks, with the model's own doubt included.
    pub fn prob(&self, x: &[f32; 4]) -> f32 {
        let (m, v) = self.mv(x);
        cdf(m / sqrtf(v))
    }
    /// Most advance (relative to best-torque timing, degrees) that keeps the knock probability under `eps`.
    pub fn limit(&self, load: f32, n: f32, eps_z: f32) -> f32 {
        // Solve m + w1 * a/10 = eps_z * sqrt(v) by two fixed-point passes (v depends weakly on a).
        let mut a = 0.0f32;
        for _ in 0..2 {
            let x = KnockBelief::x(a, load, n);
            let (m, v) = self.mv(&x);
            let rest = m - self.w[1] * x[1];
            let w1 = self.w[1].max(0.2);
            a = 10.0 * (eps_z * sqrtf(v) - rest) / w1;
            a = a.clamp(-40.0, 10.0);
        }
        a
    }
    pub fn observe(&mut self, x: &[f32; 4], knocked: bool) {
        let (m, v) = self.mv(x);
        let sd = sqrtf(v);
        let z = m / sd;
        let (alpha, beta);
        if knocked {
            let c = cdf(z).max(1.0e-4);
            let r = phi(z) / c;
            alpha = r / sd;
            beta = r * (z + r) / v;
            self.seen_knock += 1;
        } else {
            let c = (1.0 - cdf(z)).max(1.0e-4);
            let r = phi(z) / c;
            alpha = -r / sd;
            beta = r * (r - z) / v;
            self.seen_quiet += 1;
        }
        let mut px = [0.0f32; 4];
        for i in 0..4 {
            for j in 0..4 {
                px[i] += self.p[i][j] * x[j];
            }
        }
        for i in 0..4 {
            self.w[i] += px[i] * alpha;
            for j in 0..4 {
                self.p[i][j] -= px[i] * px[j] * beta;
            }
        }
        // The belief never forgets completely that it could be wrong.
        self.p[0][0] = self.p[0][0].max(0.02);
        self.w[1] = self.w[1].max(0.3);
    }
}

/// Estimated Cortex-M7 cycles of one `Model::step`. Counted by hand from the code below:
/// about 70 single-precision adds and multiplies (3 cycles each as a pessimistic latency),
/// 6 divides (18), 2 square roots (17), one erf through `cdf` (about 150 with libm),
/// then doubled for loads, stores and branches. See docs/budget.md.
pub const STEP_CYCLES: u32 = 2 * (70 * 3 + 6 * 18 + 2 * 17 + 150);

/// Critical pressure ratio flow factor, same textbook form for any gas restriction.
pub fn psi(pr: f32) -> f32 {
    if pr <= 0.528 {
        1.0
    } else if pr >= 1.0 {
        0.0
    } else {
        let x = (pr - 0.528) / 0.472;
        sqrtf((1.0 - x * x).max(0.0))
    }
}

/// How torque changes with mixture, relative to stoichiometric, for the air in the cylinder.
/// Lean of stoichiometric the fuel runs out first; rich there is a small gain, then a loss.
pub fn mixture_torque(lambda: f32) -> f32 {
    if lambda >= 1.0 {
        1.0 / lambda
    } else {
        let r = 1.0 - lambda;
        1.0 + 0.3 * r - 1.9 * r * r
    }
}

#[derive(Clone, Copy, Debug)]
pub struct State {
    /// Half crank speed squared.
    pub e: f32,
    /// Manifold pressure, sensor volts.
    pub v: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Action {
    pub throttle: f32,
    /// Spark advance, degrees before TDC.
    pub adv: f32,
    pub lambda: f32,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Outcome {
    pub e: f32,
    pub v: f32,
    pub air: f32,
    pub work: f32,
    pub p_knock: f32,
    pub load: f32,
    pub adv_rel: f32,
}

#[derive(Clone, Debug)]
pub struct Model {
    pub n_cyl: f32,
    /// Mean crank angle between firings, radians.
    pub event_rad: f32,
    /// Air per cylinder = w . [V, V*n, 1, n].
    pub air: Rls<4>,
    /// Throttle flow area term = w . [1, u, u^2], mg/s at choked flow.
    pub thr: Rls<3>,
    /// Volts of manifold pressure per mg of net inflow.
    pub kappa: f32,
    /// Net work per firing = w . [x, -1, -n], x = air-limited fuel in mg times spark efficiency.
    pub tq: Rls<3>,
    /// Best-torque advance = w . [1, n, 1 - load].
    pub mbt: Rls<3>,
    pub knock: KnockBelief,
    /// Torque lost per degree squared away from best-torque timing.
    pub k_spark: f32,
    /// Sensor volts with the engine still (ambient pressure).
    pub v_baro: f32,
    /// Extra steady load, as work per firing, that the model cannot explain (something is being driven).
    pub drag: f32,
    pub afr: f32,
    /// Fraction of injected fuel that lands on the port wall, and how long it stays (seconds).
    pub film_x: f32,
    pub film_tau: f32,
}

impl Model {
    pub fn new(n_cyl: usize, afr: f32, v_baro: f32) -> Model {
        let event_rad = 4.0 * core::f32::consts::PI / n_cyl as f32;
        Model {
            n_cyl: n_cyl as f32,
            event_rad,
            air: Rls::new([0.0; 4], [1.0e4, 1.0e3, 1.0e4, 1.0e3], 0.999),
            thr: Rls::new([0.0; 3], [1.0e6, 1.0e8, 1.0e8], 0.999),
            kappa: 0.0,
            tq: Rls::new([0.0, 0.0, 0.0], [1.0e6, 1.0e8, 1.0e6], 0.9995),
            // Prior from the shape of flame travel: slower in crank angle at speed and at light load.
            mbt: Rls::new([8.0, 4.0, 18.0], [60.0, 6.0, 80.0], 0.9998),
            knock: KnockBelief::prior(),
            k_spark: 4.0e-4,
            v_baro,
            drag: 0.0,
            afr,
            film_x: 0.3,
            film_tau: 0.3,
        }
    }

    pub fn air_x(v: f32, n: f32) -> [f32; 4] {
        [v, v * n, 1.0, n]
    }
    pub fn air_mg(&self, v: f32, n: f32) -> f32 {
        self.air.predict(&Model::air_x(v, n)).max(0.0)
    }
    /// Air per cylinder with the throttle wide open at this speed.
    pub fn air_wot(&self, n: f32) -> f32 {
        self.air_mg(self.v_baro, n).max(1.0e-3)
    }
    /// Sensor volts at which the model says no air goes in. Stands in for the sensor's zero.
    pub fn v_zero(&self, n: f32) -> f32 {
        let slope = self.air.w[0] + self.air.w[1] * n;
        if slope > 1.0e-6 {
            (-(self.air.w[2] + self.air.w[3] * n) / slope).clamp(-2.0, self.v_baro - 0.5)
        } else {
            0.0
        }
    }
    pub fn pressure_ratio(&self, v: f32, n: f32) -> f32 {
        let vz = self.v_zero(n);
        ((v - vz) / (self.v_baro - vz).max(0.1)).clamp(0.0, 1.0)
    }
    pub fn thr_area(&self, u: f32) -> f32 {
        (self.thr.w[0] + self.thr.w[1] * u + self.thr.w[2] * u * u).max(0.0)
    }
    /// Throttle position that passes `flow` mg/s at pressure ratio `pr`.
    pub fn throttle_for(&self, flow: f32, pr: f32) -> f32 {
        let need = flow / psi(pr).max(0.05);
        let (c, b, a) = (self.thr.w[0] - need, self.thr.w[1], self.thr.w[2]);
        let u = if a.abs() > 1.0e-3 {
            let disc = b * b - 4.0 * a * c;
            if disc >= 0.0 {
                (-b + sqrtf(disc)) / (2.0 * a)
            } else {
                -b / (2.0 * a)
            }
        } else if b > 1.0e-6 {
            -c / b
        } else {
            0.05
        };
        u.clamp(0.0, 1.0)
    }
    pub fn mbt_adv(&self, n: f32, load: f32) -> f32 {
        self.mbt.predict(&[1.0, n, 1.0 - load]).clamp(-5.0, 60.0)
    }

    /// One firing forward. This is the function the futures engine calls thousands of times.
    pub fn step(&self, s: &State, a: &Action) -> Outcome {
        let omega = sqrtf(2.0 * s.e.max(1.0));
        let n = omega * 9.549_297e-3; // rad/s to krpm
        let dt = self.event_rad / omega;
        let air = self.air_mg(s.v, n);
        let load = (air / self.air_wot(n)).clamp(0.0, 1.5);
        let adv_rel = a.adv - self.mbt_adv(n, load);
        let eta = (1.0 - self.k_spark * sq(adv_rel)).max(0.0);
        let x = air / self.afr * mixture_torque(a.lambda) * eta;
        let work = self.tq.w[0] * x - self.tq.w[1] - self.tq.w[2] * n - self.drag;
        let e = (s.e + work).max(1.0);
        let pr = self.pressure_ratio(s.v, n);
        let flow_in = self.thr_area(a.throttle) * psi(pr);
        let flow_out = air * self.n_cyl * n * (1000.0 / 120.0);
        let v = (s.v + self.kappa * (flow_in - flow_out) * dt).clamp(self.v_zero(n), self.v_baro);
        let p_knock = self.knock.prob(&KnockBelief::x(adv_rel, load, n));
        Outcome { e, v, air, work, p_knock, load, adv_rel }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rls_recovers_a_line() {
        let mut r: Rls<2> = Rls::new([0.0; 2], [1.0e3; 2], 1.0);
        for k in 0..200 {
            let x = (k % 17) as f32 * 0.3;
            r.update(&[1.0, x], 2.0 + 0.7 * x, 0.01);
        }
        assert!((r.w[0] - 2.0).abs() < 0.02 && (r.w[1] - 0.7).abs() < 0.01, "{:?}", r.w);
        // Asked far outside what it has seen, it says it is guessing.
        assert!(r.var(&[1.0, 50.0]) > 10.0 * r.var(&[1.0, 2.0]));
    }

    #[test]
    fn knock_belief_starts_cautious_and_relaxes_with_quiet_firings() {
        let mut k = KnockBelief::prior();
        let lim0 = k.limit(1.0, 2.0, -1.64);
        assert!(lim0 < -10.0, "prior should hold timing well back at full load: {lim0}");
        for _ in 0..300 {
            let a = k.limit(1.0, 2.0, -1.64);
            k.observe(&KnockBelief::x(a, 1.0, 2.0), false);
        }
        let lim1 = k.limit(1.0, 2.0, -1.64);
        assert!(lim1 > lim0 + 5.0, "quiet firings should let timing creep forward: {lim0} -> {lim1}");
        // A knock pulls it back at once.
        let before = k.limit(1.0, 2.0, -1.64);
        k.observe(&KnockBelief::x(before, 1.0, 2.0), true);
        assert!(k.limit(1.0, 2.0, -1.64) < before);
    }

    #[test]
    fn throttle_inverse_matches_forward() {
        let mut m = Model::new(4, 14.7, 4.3);
        m.thr.w = [200.0, 3000.0, 60_000.0];
        for &u in &[0.02f32, 0.1, 0.4, 0.9] {
            let flow = m.thr_area(u) * psi(0.4);
            assert!((m.throttle_for(flow, 0.4) - u).abs() < 1.0e-3);
        }
    }

    #[test]
    fn mixture_shape() {
        assert!((mixture_torque(1.0) - 1.0).abs() < 1e-6);
        assert!(mixture_torque(0.92) > 1.0);
        assert!(mixture_torque(0.7) < mixture_torque(0.9));
        assert!((mixture_torque(1.25) - 0.8).abs() < 1e-6);
    }
}
