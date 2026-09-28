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

/// Recursive least squares, written as a Kalman filter on constant coefficients.
///
/// There is no exponential forgetting: an engine that sits at one operating point would
/// inflate the covariance in every direction it is not exercising, and the coefficients
/// would then run away on noise. Instead the filter re-opens only when it is surprised:
/// if an observation lands more than two standard deviations from what was predicted,
/// each coefficient gets back a fraction of its prior variance, never past the prior.
/// So what has been learned stays learned while it keeps predicting well, a direction
/// never visited stays as uncertain as it was at the start, and wear is still followed.
#[derive(Clone, Copy, Debug)]
pub struct Rls<const N: usize> {
    pub w: [f32; N],
    pub p: [[f32; N]; N],
    /// Prior variance of each coefficient.
    pub p0: [f32; N],
    /// Fraction of the prior variance returned when an observation is a surprise.
    pub regrow: f32,
    pub surprises: u32,
    pub updates: u32,
}

impl<const N: usize> Rls<N> {
    pub fn new(w: [f32; N], var: [f32; N], regrow: f32) -> Self {
        let mut r = Rls { w, p: [[0.0; N]; N], p0: var, regrow, surprises: 0, updates: 0 };
        r.set_prior(w, var);
        r
    }
    /// Replace the prior: mean and one variance per coefficient.
    pub fn set_prior(&mut self, w: [f32; N], var: [f32; N]) {
        self.w = w;
        self.p = [[0.0; N]; N];
        self.p0 = var;
        for i in 0..N {
            self.p[i][i] = var[i];
        }
        self.updates = 0;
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
        let mut s = r;
        for i in 0..N {
            s += x[i] * px[i];
        }
        let e = y - self.predict(x);
        if s <= 1.0e-20 || !e.is_finite() || !s.is_finite() {
            return e;
        }
        for i in 0..N {
            self.w[i] += px[i] * e / s;
        }
        for i in 0..N {
            for j in 0..N {
                self.p[i][j] -= px[i] * px[j] / s;
            }
        }
        if e * e > 4.0 * s && self.updates > 10 {
            self.surprises = self.surprises.saturating_add(1);
            for i in 0..N {
                if self.p[i][i] < self.p0[i] {
                    self.p[i][i] += self.regrow * self.p0[i];
                }
            }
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
        p[1][1] = 1.0;
        p[2][2] = 1.0;
        p[3][3] = 0.3;
        // Knock comes on steeply with timing: a handful of degrees takes an engine from quiet to
        // knocking on most firings. Hence the large weight on advance.
        KnockBelief { w: [0.5, 4.0, 4.0, -0.6], p, seen_knock: 0, seen_quiet: 0 }
    }
    /// Features: 1, advance relative to a fixed reference timing (per 10 degrees), load above 0.8, speed.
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
    /// Most advance (relative to the fixed reference timing, degrees) that keeps the knock probability under `eps`.
    pub fn limit(&self, load: f32, n: f32, eps_z: f32) -> f32 {
        // Solve m + w1 * a/10 = eps_z * sqrt(v) by two fixed-point passes (v depends weakly on a).
        let mut a = 0.0f32;
        for _ in 0..2 {
            let x = KnockBelief::x(a, load, n);
            let (m, v) = self.mv(&x);
            let rest = m - self.w[1] * x[1];
            let w1 = self.w[1].max(1.0);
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
        self.w[1] = self.w[1].max(1.0);
    }
}

/// Operations in one `Model::step_with`, counted by hand from the code, and the Cortex-M7
/// cycles charged for each. See docs/budget.md for where the cycle figures come from.
pub const STEP_ADD_MUL: u32 = 70;
pub const CYCLES_ADD_MUL: u32 = 3;
pub const STEP_DIV: u32 = 6;
pub const CYCLES_DIV: u32 = 18;
pub const STEP_SQRT: u32 = 2;
pub const CYCLES_SQRT: u32 = 17;
/// One error function, through `cdf`, for the knock probability.
pub const STEP_ERF: u32 = 1;
pub const CYCLES_ERF: u32 = 150;
/// The sum is multiplied by this for loads, stores, branches and the call.
pub const STEP_OVERHEAD: u32 = 2;
/// Estimated Cortex-M7 cycles of one model step.
pub const STEP_CYCLES: u32 = STEP_OVERHEAD * (STEP_ADD_MUL * CYCLES_ADD_MUL + STEP_DIV * CYCLES_DIV + STEP_SQRT * CYCLES_SQRT + STEP_ERF * CYCLES_ERF);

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
            air: Rls::new([0.0; 4], [1.0e4, 1.0e3, 1.0e4, 1.0e3], 0.02),
            thr: Rls::new([0.0; 3], [1.0e6, 1.0e8, 1.0e8], 0.02),
            kappa: 0.0,
            tq: Rls::new([0.0, 0.0, 0.0], [1.0e6, 1.0e8, 1.0e6], 0.02),
            // Prior from the shape of flame travel: slower in crank angle at speed and at light load.
            mbt: Rls::new([10.0, 4.0, 26.0], [16.0, 1.0, 25.0], 0.02),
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
    /// A fixed reference for spark timing, used only to give the knock belief a stable axis:
    /// knock depends on where the spark really is, not on where best torque is believed to be.
    /// The numbers are the general shape for petrol engines (flames need more crank angle at
    /// speed and in thin charges), set from the development engines.
    pub fn adv_ref(n: f32, load: f32) -> f32 {
        10.0 + 4.0 * n + 26.0 * (1.0 - load.min(1.0))
    }
    /// Best-torque advance the model believes in. It is learned, but never allowed more than
    /// 12 degrees from the reference: the evidence for it is weak (see docs/identifiability.md),
    /// and a belief that wanders costs torque one way and risks knock the other.
    pub fn mbt_adv(&self, n: f32, load: f32) -> f32 {
        let r = Model::adv_ref(n, load);
        self.mbt.predict(&[1.0, n, 1.0 - load]).clamp(r - 12.0, r + 12.0)
    }

    /// One firing forward. This is the function the futures engine calls thousands of times.
    pub fn step(&self, s: &State, a: &Action) -> Outcome {
        self.step_with(s, a, None)
    }

    /// One firing forward, where the charge that burns in this firing was drawn in earlier and
    /// is given as `air_burning`. Air let in now changes the manifold now, but it only makes
    /// torque a cycle later. Without this the planner would believe the throttle acts at once.
    pub fn step_with(&self, s: &State, a: &Action, air_burning: Option<f32>) -> Outcome {
        let omega = sqrtf(2.0 * s.e.max(1.0));
        let n = omega * 9.549_297e-3; // rad/s to krpm
        let dt = self.event_rad / omega;
        let air_in = self.air_mg(s.v, n);
        let air = air_burning.unwrap_or(air_in);
        let load = (air / self.air_wot(n)).clamp(0.0, 1.5);
        let adv_rel = a.adv - self.mbt_adv(n, load);
        let eta = (1.0 - self.k_spark * sq(adv_rel)).max(0.0);
        let x = air / self.afr * mixture_torque(a.lambda) * eta;
        let work = self.tq.w[0] * x - self.tq.w[1] - self.tq.w[2] * n - self.drag;
        let e = (s.e + work).max(1.0);
        let pr = self.pressure_ratio(s.v, n);
        let flow_in = self.thr_area(a.throttle) * psi(pr);
        let flow_out = air_in * self.n_cyl * n * (1000.0 / 120.0);
        let v = (s.v + self.kappa * (flow_in - flow_out) * dt).clamp(self.v_zero(n), self.v_baro);
        let p_knock = self.knock.prob(&KnockBelief::x(a.adv - Model::adv_ref(n, load), load, n));
        Outcome { e, v, air: air_in, work, p_knock, load, adv_rel }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rls_recovers_a_line() {
        let mut r: Rls<2> = Rls::new([0.0; 2], [1.0e3; 2], 0.0);
        for k in 0..200 {
            let x = (k % 17) as f32 * 0.3;
            r.update(&[1.0, x], 2.0 + 0.7 * x, 0.01);
        }
        assert!((r.w[0] - 2.0).abs() < 0.02 && (r.w[1] - 0.7).abs() < 0.01, "{:?}", r.w);
        // Asked far outside what it has seen, it says it is guessing.
        assert!(r.var(&[1.0, 50.0]) > 10.0 * r.var(&[1.0, 2.0]));
    }

    #[test]
    fn sitting_at_one_point_does_not_make_coefficients_run_away() {
        // Prior: y = 60 x1, offset and x2 terms near zero. Truth is y = 116.4 x1, seen only near x1 = 0.67.
        let mut r: Rls<3> = Rls::new([60.0, 0.0, 0.0], [900.0, 400.0, 100.0], 0.02);
        let mut seed = 12345u32;
        let mut noise = || {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            (seed >> 8) as f32 / 16_777_216.0 - 0.5
        };
        for _ in 0..50_000 {
            let x = [0.67 + 0.03 * noise(), 1.0, 1.24 + 0.02 * noise()];
            r.update(&x, 116.4 * x[0] + 2.0 * noise(), 4.0);
        }
        assert!((r.predict(&[0.67, 1.0, 1.24]) - 78.0).abs() < 1.0);
        // Far from that point the answer must still be of the prior's order, not thousands.
        let far = r.predict(&[4.3, 1.0, 5.0]);
        assert!(far > 100.0 && far < 600.0, "extrapolation ran away: {far} with {:?}", r.w);
        for i in 0..3 {
            assert!(r.p[i][i] <= r.p0[i] * 1.01);
        }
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
        let x = KnockBelief::x(lim1, 1.0, 2.0);
        let before = k.prob(&x);
        k.observe(&x, true);
        assert!(k.prob(&x) > before);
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
