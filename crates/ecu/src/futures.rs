//! The futures engine.
//!
//! Before every spark it takes the model's best estimate of the engine, lays out a
//! fan of candidate actions (throttle move, spark move, mixture), runs each one
//! forward for the next few cycles, throws out the ones that break a limit, and
//! takes the cheapest of the rest.
//!
//! Time is not measured with a clock. Every model step has a fixed cost in
//! estimated Cortex-M7 cycles (`model::STEP_CYCLES`) and the planner stops when the
//! next rollout would exceed the fixed budget. A fast laptop therefore cannot hide
//! a missed deadline: the count is the same on any host. If not even the "change
//! nothing" candidate fits, the last safe answer is used and the miss is counted.

use crate::model::{Action, Model, State, STEP_CYCLES};

/// Candidates kept per decision for the black box and the display.
pub const LOG_CAND: usize = 24;
/// Longest horizon, in firings.
pub const MAX_HORIZON: usize = 12;

/// Clock of the processor the budget is written for (Teensy 4.1, i.MX RT1062).
pub const CLOCK_HZ: f32 = 600.0e6;
/// The planner may use one part in this many of the shortest firing interval.
pub const SAFETY: f32 = 8.0;

const TU: [f32; 5] = [0.0, -1.0, 1.0, -3.0, 3.0];
const DA: [f32; 5] = [0.0, -1.5, 1.5, -4.0, 4.0];

#[derive(Clone, Copy, Debug)]
pub struct Goal {
    /// Hold a speed (true) or deliver an air charge (false).
    pub idle: bool,
    /// Target energy (half speed squared) when idling.
    pub e_target: f32,
    /// Target air per cylinder, mg, when not idling.
    pub air_target: f32,
    /// Mixture to run unless there is a reason not to.
    pub lambda_base: f32,
    /// How many mixtures may be tried (1 = fixed, 3 = richer ones allowed for power).
    pub lambda_options: u8,
    /// Energy at the rev ceiling.
    pub e_max: f32,
    /// Highest knock probability a candidate may reach on any firing.
    pub p_knock_max: f32,
    /// Most advance allowed, degrees before TDC (knock belief and hard cap).
    pub adv_cap: f32,
    /// Least advance allowed.
    pub adv_floor: f32,
    /// Degrees of spark held back from best torque at idle, to keep fast torque in hand.
    pub reserve: f32,
    /// Size of one throttle move.
    pub throttle_step: f32,
    pub horizon: u8,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct CandLog {
    pub d_throttle: f32,
    pub d_adv: f32,
    pub lambda: f32,
    pub cost: f32,
    pub p_knock: f32,
    /// Speed at the end of the rollout, rpm.
    pub rpm_end: f32,
    /// Passed every limit.
    pub safe: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct Decision {
    pub action: Action,
    pub n_eval: u16,
    pub cycles_used: u32,
    pub budget: u32,
    /// The fan was cut short by the budget.
    pub truncated: bool,
    /// Nothing could be evaluated in time; the last safe answer was used.
    pub fallback: bool,
    /// No candidate passed every limit; the least bad was taken.
    pub none_safe: bool,
    pub best: u8,
    pub n_logged: u8,
    pub cands: [CandLog; LOG_CAND],
    pub horizon: u8,
    /// Predicted speed (rpm) along the chosen future.
    pub path_rpm: [f32; MAX_HORIZON],
    pub best_cost: f32,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Stats {
    pub decisions: u64,
    pub truncated: u64,
    /// Missed deadlines: decisions where not even one candidate fitted the budget.
    pub fallbacks: u64,
    pub none_safe: u64,
    pub evaluated: u64,
    pub max_cycles: u32,
}

#[derive(Clone, Debug)]
pub struct Futures {
    pub budget_cycles: u32,
    pub last_safe: Action,
    pub stats: Stats,
}

fn rpm_of(e: f32) -> f32 {
    libm::sqrtf(2.0 * e.max(0.0)) * 9.549_297
}

impl Futures {
    pub fn new(budget_cycles: u32) -> Futures {
        Futures { budget_cycles, last_safe: Action { throttle: 0.03, adv: 5.0, lambda: 1.0 }, stats: Stats::default() }
    }

    /// The fixed budget: the shortest firing interval this engine can have, times the
    /// processor clock, divided by the safety factor. See docs/budget.md.
    pub fn budget_for(n_cyl: usize, rev_ceiling: f32) -> u32 {
        let interval_s = 120.0 / (n_cyl as f32 * rev_ceiling.max(1000.0));
        (interval_s * CLOCK_HZ / SAFETY) as u32
    }

    /// Cost and safety of holding `a` for `h` firings from `s`.
    fn rollout(model: &Model, s: &State, a: &Action, hold: &Action, g: &Goal, h: usize, path: Option<&mut [f32; MAX_HORIZON]>) -> (f32, f32, f32, bool) {
        let mut st = *s;
        let mut cost = 0.0f32;
        let mut pk_max = 0.0f32;
        let mut safe = a.adv <= g.adv_cap + 1.0e-3 && a.adv >= g.adv_floor - 1.0e-3;
        let mut path = path;
        // The charge already on its way to each of the next firings was drawn in at today's
        // manifold pressure. What the throttle does now reaches the flame one cycle on.
        let delay = (model.n_cyl as usize).min(h.saturating_sub(1)).max(1);
        let air_now = model.air_mg(s.v, libm::sqrtf(2.0 * s.e.max(1.0)) * 9.549_297e-3);
        let mut pipe = [air_now; MAX_HORIZON];
        for k in 0..h {
            let burning = if k < delay { air_now } else { pipe[k - delay] };
            let o = model.step_with(&st, a, Some(burning));
            pipe[k] = o.air;
            st = State { e: o.e, v: o.v };
            pk_max = pk_max.max(o.p_knock);
            // Later firings count for more: the plan must end in the right place.
            let wgt = 0.5 + k as f32 / h as f32;
            if g.idle {
                let d = (o.e - g.e_target) / g.e_target;
                cost += wgt * 40.0 * d * d;
                let r = o.adv_rel + g.reserve;
                cost += 0.004 * r * r;
            } else {
                let d = (o.air - g.air_target) / g.air_target.max(1.0e-3);
                cost += wgt * 10.0 * d * d;
                // Work is good: this is what pulls spark towards best torque.
                cost += 0.02 * o.adv_rel * o.adv_rel;
            }
            cost += 6.0 * o.p_knock;
            if o.e > g.e_max {
                let d = o.e / g.e_max - 1.0;
                cost += 2.0e3 * d * d;
                if d > 0.03 {
                    safe = false;
                }
            }
            if o.p_knock > g.p_knock_max {
                safe = false;
            }
            if let Some(p) = path.as_deref_mut() {
                p[k] = rpm_of(o.e);
            }
        }
        let dl = a.lambda - g.lambda_base;
        cost += 30.0 * dl * dl * h as f32;
        let du = (a.throttle - hold.throttle) / g.throttle_step.max(1.0e-4);
        let da = a.adv - hold.adv;
        cost += if g.idle { 0.25 } else { 0.02 } * du * du + 0.01 * da * da;
        (cost, pk_max, rpm_of(st.e), safe)
    }

    pub fn plan(&mut self, model: &Model, s: &State, hold: &Action, g: &Goal) -> Decision {
        let h = (g.horizon as usize).clamp(1, MAX_HORIZON);
        let roll_cost = h as u32 * STEP_CYCLES;
        let mut d = Decision {
            action: *hold,
            n_eval: 0,
            cycles_used: 0,
            budget: self.budget_cycles,
            truncated: false,
            fallback: false,
            none_safe: false,
            best: 0,
            n_logged: 0,
            cands: [CandLog::default(); LOG_CAND],
            horizon: h as u8,
            path_rpm: [0.0; MAX_HORIZON],
            best_cost: f32::MAX,
        };
        let n_l = g.lambda_options.clamp(1, 3) as usize;
        let mut best_safe: Option<(f32, Action, u8)> = None;
        let mut best_any: Option<(f32, f32, Action, u8)> = None;
        // Nearest candidates first, so a short budget still covers "change nothing" and small moves.
        'fan: for ring in 0..=(4 + 4 + n_l - 1) {
            for i in 0..5usize {
                for j in 0..5usize {
                    for l in 0..n_l {
                        if i + j + l != ring {
                            continue;
                        }
                        if d.cycles_used + roll_cost > self.budget_cycles {
                            d.truncated = true;
                            break 'fan;
                        }
                        let a = Action {
                            throttle: (hold.throttle + TU[i] * g.throttle_step).clamp(0.0, 1.0),
                            adv: (hold.adv + DA[j]).clamp(g.adv_floor, g.adv_cap.max(g.adv_floor)),
                            lambda: g.lambda_base * (1.0 - 0.06 * l as f32),
                        };
                        let (cost, pk, rpm_end, safe) = Futures::rollout(model, s, &a, hold, g, h, None);
                        d.cycles_used += roll_cost;
                        let idx = d.n_eval;
                        d.n_eval += 1;
                        if (d.n_logged as usize) < LOG_CAND {
                            d.cands[d.n_logged as usize] =
                                CandLog { d_throttle: a.throttle - hold.throttle, d_adv: a.adv - hold.adv, lambda: a.lambda, cost, p_knock: pk, rpm_end, safe };
                            d.n_logged += 1;
                        }
                        let li = idx.min(255) as u8;
                        if safe && best_safe.map_or(true, |b| cost < b.0) {
                            best_safe = Some((cost, a, li));
                        }
                        if best_any.map_or(true, |b| pk < b.0 - 1.0e-4 || (pk <= b.0 + 1.0e-4 && cost < b.1)) {
                            best_any = Some((pk, cost, a, li));
                        }
                    }
                }
            }
        }
        self.stats.decisions += 1;
        self.stats.evaluated += d.n_eval as u64;
        self.stats.max_cycles = self.stats.max_cycles.max(d.cycles_used);
        if d.truncated {
            self.stats.truncated += 1;
        }
        if d.n_eval == 0 {
            // Deadline missed outright.
            d.fallback = true;
            d.action = self.last_safe;
            self.stats.fallbacks += 1;
            return d;
        }
        match (best_safe, best_any) {
            (Some((cost, a, i)), _) => {
                d.action = a;
                d.best = i;
                d.best_cost = cost;
                self.last_safe = a;
            }
            (None, Some((_, cost, a, i))) => {
                // Nothing is inside the limits: take the future with the least knock risk.
                d.action = a;
                d.best = i;
                d.best_cost = cost;
                d.none_safe = true;
                self.stats.none_safe += 1;
            }
            (None, None) => {}
        }
        // The chosen path is already paid for: replaying it for the display is not counted twice
        // on the real chip either, because the winning rollout's states would simply be kept.
        let mut path = [0.0f32; MAX_HORIZON];
        Futures::rollout(model, s, &d.action, hold, g, h, Some(&mut path));
        d.path_rpm = path;
        d
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Model;

    fn toy_model() -> Model {
        let mut m = Model::new(4, 14.7, 4.3);
        m.air.w = [100.0, 0.0, -30.0, 0.0]; // mg per volt
        m.thr.w = [300.0, 8000.0, 90_000.0];
        m.kappa = 0.004;
        m.tq.w = [220.0, 1500.0, 500.0];
        m.mbt.w = [10.0, 4.0, 26.0];
        // An engine that has been shown not to knock.
        m.knock.w = [-6.0, 4.0, 4.0, -0.6];
        m
    }

    fn goal(e_target: f32) -> Goal {
        Goal {
            idle: true,
            e_target,
            air_target: 0.0,
            lambda_base: 1.0,
            lambda_options: 1,
            e_max: 0.5 * 680.0 * 680.0,
            p_knock_max: 0.05,
            adv_cap: 40.0,
            adv_floor: -10.0,
            reserve: 6.0,
            throttle_step: 0.004,
            horizon: 8,
        }
    }

    #[test]
    fn plans_towards_the_target_speed() {
        let m = toy_model();
        let mut f = Futures::new(Futures::budget_for(4, 6500.0));
        let e_t = 0.5 * 94.0f32 * 94.0; // about 900 rpm
        let mut s = State { e: 0.5 * 60.0 * 60.0, v: 1.6 };
        let mut a = Action { throttle: 0.03, adv: 10.0, lambda: 1.0 };
        for _ in 0..600 {
            let d = f.plan(&m, &s, &a, &goal(e_t));
            a = d.action;
            let o = m.step(&s, &a);
            s = State { e: o.e, v: o.v };
        }
        let rpm = rpm_of(s.e);
        assert!((rpm - 900.0).abs() < 80.0, "settled at {rpm} rpm");
        assert_eq!(f.stats.fallbacks, 0);
    }

    #[test]
    fn a_tiny_budget_is_a_counted_miss_and_keeps_the_last_safe_answer() {
        let m = toy_model();
        let mut f = Futures::new(100);
        f.last_safe = Action { throttle: 0.02, adv: 3.0, lambda: 1.0 };
        let d = f.plan(&m, &State { e: 5000.0, v: 1.6 }, &Action { throttle: 0.5, adv: 30.0, lambda: 1.0 }, &goal(5000.0));
        assert!(d.fallback);
        assert_eq!(d.n_eval, 0);
        assert_eq!(d.action.adv, 3.0);
        assert_eq!(f.stats.fallbacks, 1);
    }

    #[test]
    fn never_spends_more_than_the_budget() {
        let m = toy_model();
        for n_cyl in [1usize, 4, 8] {
            let budget = Futures::budget_for(n_cyl, 8000.0);
            let mut f = Futures::new(budget);
            let mut g = goal(5000.0);
            g.lambda_options = 3;
            g.horizon = 12;
            let d = f.plan(&m, &State { e: 5000.0, v: 1.6 }, &Action { throttle: 0.05, adv: 10.0, lambda: 1.0 }, &g);
            assert!(d.cycles_used <= budget, "{n_cyl} cylinders: {} > {}", d.cycles_used, budget);
            assert!(d.n_eval >= 1);
        }
    }

    #[test]
    fn a_knock_prone_model_keeps_timing_back() {
        let mut m = toy_model();
        m.knock = crate::model::KnockBelief::prior();
        let mut f = Futures::new(Futures::budget_for(4, 6500.0));
        let mut g = goal(0.0);
        g.idle = false;
        g.air_target = 380.0;
        let s = State { e: 0.5 * 210.0 * 210.0, v: 4.2 };
        let mut a = Action { throttle: 0.9, adv: 0.0, lambda: 1.0 };
        for _ in 0..50 {
            a = f.plan(&m, &s, &a, &g).action;
        }
        let o = m.step(&s, &a);
        assert!(o.p_knock <= 0.06, "knock probability {} at advance {}", o.p_knock, a.adv);
        assert!(a.adv < Model::adv_ref(2.0, o.load) - 5.0, "timing should sit well behind the reference, got {}", a.adv);
    }
}
