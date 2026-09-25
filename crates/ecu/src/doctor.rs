//! Doctor mode: noticing how this engine drifts from its own past.
//!
//! There is no list of what a healthy engine looks like. Once the engine is warm and the
//! futures engine has it, the doctor spends a while writing down what this engine does at
//! steady idle, and from then on compares it only with that. It keeps, per window of cycles:
//!
//! - how much more or less work each cylinder does than the average cylinder;
//! - how long each coil's spark lasts compared with the others;
//! - `mixture`: the air implied by fuel and mixture, against the air model as it was then;
//! - `throttle`: the air going into the cylinders, against the throttle model as it was then;
//! - how far the two throttle tracks disagree.
//!
//! One symptom often has several causes, so it asks the engine: each cylinder in turn is given
//! a little more fuel, or a little less, and its work is compared with the others. The same
//! questions are asked once while the engine is healthy, because cylinders differ, and later
//! answers are compared with those. A starved cylinder picks up on more fuel by more than it
//! used to. A cylinder with a leaking injector stops minding when it is given less.
//!
//! It reports the evidence, how sure it is, and when it first noticed. It never changes a
//! safety limit and the tests it makes are small fuel changes at idle.

use crate::rhythm::MAX_CYL;
use libm::{expf, fabsf, sqrtf};

/// Cycles averaged into one window.
pub const WINDOW_CYCLES: u16 = 24;
/// Windows that make up "its own past".
pub const BASE_WINDOWS: u16 = 10;
/// A change counts when it is this many standard deviations out, three windows running.
pub const Z_ALARM: f32 = 5.0;
const HITS: u8 = 3;
/// Size of the fuel change used to ask a cylinder a question.
pub const TEST_STEP: f32 = 0.15;
const TEST_CYCLES: u16 = 20;
/// Cycles ignored after a fuel change, while the port wall settles.
const TEST_SKIP: u16 = 5;
/// Cycles of quiet idling before anything is written down.
const SETTLE_CYCLES: u16 = 50;
pub const MAX_FINDINGS: usize = 8;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Part {
    /// One injector delivers less than it did.
    InjectorWeak,
    /// One injector lets fuel past when shut.
    InjectorLeak,
    /// One cylinder does less work and it is neither fuel nor spark.
    Compression,
    /// One coil's spark has become shorter: weak coil, worn plug or a tired lead.
    Ignition,
    /// Air is getting in that did not come past the throttle.
    AirLeak,
    /// The manifold pressure reading has moved against everything else.
    PressureSensor,
    /// The two throttle tracks no longer agree.
    ThrottleSensor,
    /// Every cylinder is getting less fuel than asked for.
    FuelDelivery,
}

#[derive(Clone, Copy, Debug)]
pub struct Finding {
    pub part: Part,
    /// Cylinder, by coil number, or 255 when it is not about one cylinder.
    pub slot: u8,
    /// 0 to 1.
    pub confidence: f32,
    /// The measured change, as a fraction (for example -0.12: twelve percent less).
    pub change: f32,
    /// How many standard deviations of this engine's own scatter that is.
    pub sigmas: f32,
    /// What the engine answered when it was asked, as a fraction of a firing's work. 0 if not asked.
    pub answer: f32,
    /// Doctor windows between the start of watching and this finding.
    pub window: u32,
}

/// What the doctor is told about one firing.
#[derive(Clone, Copy, Debug)]
pub struct Firing {
    /// Which cylinder, by the coil that fires it. That name survives a restart; a place in the
    /// firing order does not.
    pub slot: usize,
    /// This firing ends a cycle.
    pub last: bool,
    /// Work of this firing, and what a firing's fuel is worth here (same units).
    pub work: f32,
    pub worth: f32,
    /// Fuel asked for, mg, and the mixture read (0 if the sensor is not there).
    pub fuel_mg: f32,
    pub air_implied: f32,
    /// Air by the model as it was when watching started, mg.
    pub air_then: f32,
    /// Air flow into the cylinders and through the throttle by the models as they were then, mg/s.
    pub flow_then: f32,
    pub throttle_then: f32,
    /// Speed, thousands of rpm.
    pub speed: f32,
    /// Difference between the two throttle tracks, 0 to 1. NaN if there is only one.
    pub tracks: f32,
    /// Warm, idling, futures engine in control, no other test running.
    pub quiet: bool,
    /// A passing wobble: skip this firing but keep the notes.
    pub wobble: bool,
}

/// One quantity compared with its own past.
#[derive(Clone, Copy, Debug)]
pub struct Channel {
    n: u16,
    mean: f32,
    m2: f32,
    now: f32,
    hits: i8,
}

impl Channel {
    pub const NEW: Channel = Channel { n: 0, mean: 0.0, m2: 0.0, now: 0.0, hits: 0 };
    /// Add one window's value. `floor` is the smallest scatter believed.
    fn push(&mut self, x: f32, floor: f32) {
        if self.n < BASE_WINDOWS {
            self.n += 1;
            let d = x - self.mean;
            self.mean += d / self.n as f32;
            self.m2 += d * (x - self.mean);
            self.now = self.mean;
            return;
        }
        self.now += 0.4 * (x - self.now);
        let z = self.z(floor);
        self.hits = if z > Z_ALARM {
            if self.hits < 0 { 1 } else { (self.hits + 1).min(100) }
        } else if z < -Z_ALARM {
            if self.hits > 0 { -1 } else { (self.hits - 1).max(-100) }
        } else {
            0
        };
    }
    pub fn change(&self) -> f32 {
        self.now - self.mean
    }
    /// The change against this channel's own scatter alone.
    pub fn sigmas(&self) -> f32 {
        self.z(1.0e-4)
    }
    fn z(&self, floor: f32) -> f32 {
        let var = if self.n > 1 { self.m2 / (self.n - 1) as f32 } else { 0.0 };
        self.change() / sqrtf(var + floor * floor)
    }
    fn high(&self) -> bool {
        self.hits >= HITS as i8
    }
    fn low(&self) -> bool {
        self.hits <= -(HITS as i8)
    }
}

/// Smallest believed scatter of each quantity.
const F_WORK: f32 = 0.006;
const F_SPARK: f32 = 0.006;
const F_AIR: f32 = 0.006;
const F_TRACK: f32 = 0.0015;

/// Why the engine is being questioned.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Why {
    /// To have healthy answers to compare with.
    Reference,
    /// This cylinder has gone weak.
    Weak(usize),
    /// Fuel is coming from nowhere.
    Leak,
    /// Less fuel is arriving than was asked for.
    Short,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Ask {
    why: Why,
    slot: usize,
    richer: bool,
}

#[derive(Clone, Debug)]
pub struct Doctor {
    n_cyl: usize,
    // The window being filled.
    k: [f32; MAX_CYL],
    work: [f32; MAX_CYL],
    spark: [f32; MAX_CYL],
    spark_k: [f32; MAX_CYL],
    worth: f32,
    air_i: f32,
    air_t: f32,
    flow: f32,
    thr: f32,
    total: f32,
    speed: f32,
    /// Speed at which its own past was written down, and windows spent away from it.
    speed_then: f32,
    away: u8,
    cycles: u16,
    // Against its own past.
    pub balance: [Channel; MAX_CYL],
    pub sparks: [Channel; MAX_CYL],
    pub mixture: Channel,
    pub throttle: Channel,
    pub track_gap: Channel,
    /// Relative compression of each cylinder at the last cranking and at the one before watching began.
    crank_then: [f32; MAX_CYL],
    crank_known: bool,
    // Asking the engine.
    ask: Option<Ask>,
    ask_cycles: u16,
    ask_work: [f32; MAX_CYL],
    ask_k: [f32; MAX_CYL],
    answers: [f32; MAX_CYL],
    /// Healthy answers to less fuel and to more fuel.
    healthy: [[f32; MAX_CYL]; 2],
    healthy_known: [bool; 2],
    last_rel: [f32; MAX_CYL],
    last_worth: f32,
    suspect: [u8; MAX_CYL],
    track_sum: f32,
    track_k: f32,
    settle: u16,
    pub windows: u32,
    pub findings: [Option<Finding>; MAX_FINDINGS],
    pub n_findings: usize,
}

impl Default for Doctor {
    fn default() -> Self {
        Doctor::new(1)
    }
}

fn sure(z: f32) -> f32 {
    (1.0 - expf(-(fabsf(z) - 3.0).max(0.0) / 3.0)).clamp(0.3, 0.99)
}

impl Doctor {
    pub const fn new(n_cyl: usize) -> Doctor {
        Doctor {
            n_cyl,
            k: [0.0; MAX_CYL],
            work: [0.0; MAX_CYL],
            spark: [0.0; MAX_CYL],
            spark_k: [0.0; MAX_CYL],
            worth: 0.0,
            air_i: 0.0,
            air_t: 0.0,
            flow: 0.0,
            thr: 0.0,
            total: 0.0,
            speed: 0.0,
            speed_then: 0.0,
            away: 0,
            cycles: 0,
            balance: [Channel::NEW; MAX_CYL],
            sparks: [Channel::NEW; MAX_CYL],
            mixture: Channel::NEW,
            throttle: Channel::NEW,
            track_gap: Channel::NEW,
            crank_then: [0.0; MAX_CYL],
            crank_known: false,
            ask: None,
            ask_cycles: 0,
            ask_work: [0.0; MAX_CYL],
            ask_k: [0.0; MAX_CYL],
            answers: [0.0; MAX_CYL],
            healthy: [[0.0; MAX_CYL]; 2],
            healthy_known: [false; 2],
            last_rel: [0.0; MAX_CYL],
            last_worth: 1.0,
            suspect: [0; MAX_CYL],
            track_sum: 0.0,
            track_k: 0.0,
            settle: 0,
            windows: 0,
            findings: [None; MAX_FINDINGS],
            n_findings: 0,
        }
    }

    /// Enough of its own past is written down to compare with.
    pub fn watching(&self) -> bool {
        self.mixture.n >= BASE_WINDOWS && (self.n_cyl == 1 || self.healthy_known[1])
    }
    /// Nothing is written down yet.
    pub fn fresh(&self) -> bool {
        self.mixture.n == 0
    }
    /// How much of its own past is written down, 0 to 1.
    pub fn learned(&self) -> f32 {
        self.mixture.n as f32 / BASE_WINDOWS as f32
    }
    /// Fuel multiplier for a cylinder while a question is being asked. 1 otherwise.
    pub fn fuel_gain(&self, slot: usize) -> f32 {
        match self.ask {
            Some(a) if a.slot == slot => 1.0 + if a.richer { TEST_STEP } else { -TEST_STEP },
            _ => 1.0,
        }
    }
    pub fn asking(&self) -> bool {
        self.ask.is_some()
    }

    fn clear_window(&mut self) {
        self.k = [0.0; MAX_CYL];
        self.work = [0.0; MAX_CYL];
        self.spark = [0.0; MAX_CYL];
        self.spark_k = [0.0; MAX_CYL];
        self.worth = 0.0;
        self.air_i = 0.0;
        self.air_t = 0.0;
        self.flow = 0.0;
        self.thr = 0.0;
        self.total = 0.0;
        self.speed = 0.0;
        self.cycles = 0;
    }

    fn known(&self, part: Part, slot: u8) -> bool {
        self.findings[..self.n_findings].iter().flatten().any(|f| f.part == part && f.slot == slot)
    }
    /// Has this cylinder's weakness already been explained by something?
    fn explained(&self, slot: u8) -> bool {
        self.findings[..self.n_findings].iter().flatten().any(|f| f.slot == slot)
    }
    fn report(&mut self, part: Part, slot: u8, confidence: f32, change: f32, sigmas: f32, answer: f32) {
        if self.known(part, slot) || self.n_findings >= MAX_FINDINGS {
            return;
        }
        self.findings[self.n_findings] = Some(Finding { part, slot, confidence, change, sigmas, answer, window: self.windows });
        self.n_findings += 1;
    }

    /// One spark's length, from the low side of the coil, at steady idle.
    pub fn on_spark(&mut self, slot: usize, fly_us: f32) {
        if slot < self.n_cyl && self.ask.is_none() && self.settle >= SETTLE_CYCLES {
            self.spark[slot] += fly_us;
            self.spark_k[slot] += 1.0;
        }
    }

    /// Relative compression from a cranking. Compared with the one before watching began.
    pub fn on_crank(&mut self, depth: &[f32; MAX_CYL], n: usize) {
        if n == 0 || n != self.n_cyl {
            return;
        }
        let mean = depth[..n].iter().sum::<f32>() / n as f32;
        if mean <= 0.0 {
            return;
        }
        if self.crank_known && self.watching() && n > 1 {
            for s in 0..n {
                let change = depth[s] / mean - self.crank_then[s];
                // The averaged cranking profile repeats to about one percent; four are asked for.
                if change < -0.06 {
                    self.report(Part::Compression, s as u8, sure(change / 0.015), change, change / 0.015, 0.0);
                }
            }
        } else {
            for s in 0..n {
                self.crank_then[s] = depth[s] / mean;
            }
            self.crank_known = true;
        }
    }

    /// One firing. Call for every firing while the engine runs.
    pub fn on_firing(&mut self, f: &Firing) {
        if self.n_cyl == 0 || f.slot >= self.n_cyl {
            return;
        }
        // The two throttle tracks can be compared at any speed and load.
        if f.tracks.is_finite() {
            self.track_sum += f.tracks;
            self.track_k += 1.0;
            if self.track_k >= 100.0 {
                self.track_gap.push(self.track_sum / self.track_k, F_TRACK);
                self.track_sum = 0.0;
                self.track_k = 0.0;
                if (self.track_gap.high() || self.track_gap.low()) && fabsf(self.track_gap.change()) > 0.006 {
                    let z = self.track_gap.z(F_TRACK);
                    self.report(Part::ThrottleSensor, 255, sure(z), self.track_gap.change(), z, 0.0);
                }
            }
        }
        if !f.quiet {
            self.clear_window();
            self.ask = None;
            self.settle = 0;
            return;
        }
        if f.wobble {
            return;
        }
        // An engine that has just come back from work is not the engine that has been idling.
        if self.settle < SETTLE_CYCLES {
            self.settle += f.last as u16;
            return;
        }
        if self.ask.is_some() {
            self.question(f);
            return;
        }
        self.k[f.slot] += 1.0;
        self.work[f.slot] += f.work;
        self.worth += f.worth;
        self.air_i += f.air_implied;
        self.air_t += f.air_then;
        self.flow += f.flow_then;
        self.thr += f.throttle_then;
        self.total += 1.0;
        self.speed += f.speed;
        if f.last {
            self.cycles += 1;
            if self.cycles >= WINDOW_CYCLES {
                self.close();
            }
        }
    }

    fn close(&mut self) {
        let n = self.n_cyl;
        let worth = (self.worth / self.total).max(1.0e-3);
        if self.k[..n].iter().any(|&k| k < 0.5 * WINDOW_CYCLES as f32) || self.air_t <= 0.0 || self.thr <= 0.0 {
            self.clear_window();
            return;
        }
        // Like is compared with like. A window at another speed is left out; if idle has moved
        // for good, the page is turned and its past is written down again.
        let speed = self.speed / self.total;
        if self.mixture.n == 0 {
            self.speed_then = speed;
        }
        if fabsf(speed / self.speed_then - 1.0) > 0.05 {
            self.away += 1;
            if self.away >= 8 {
                self.balance = [Channel::NEW; MAX_CYL];
                self.sparks = [Channel::NEW; MAX_CYL];
                self.mixture = Channel::NEW;
                self.throttle = Channel::NEW;
                self.healthy_known = [false; 2];
                self.suspect = [0; MAX_CYL];
                self.away = 0;
            }
            self.clear_window();
            return;
        }
        self.away = 0;
        self.windows += 1;
        let mut mean = [0.0f32; MAX_CYL];
        for s in 0..n {
            mean[s] = self.work[s] / self.k[s];
        }
        let all = mean[..n].iter().sum::<f32>() / n as f32;
        for s in 0..n {
            // Against the others. A single cylinder has nobody to be compared with, and its work
            // at steady idle is zero by definition, so this channel stays silent there.
            self.last_rel[s] = if n > 1 { (mean[s] - all) / worth * n as f32 / (n - 1) as f32 } else { 0.0 };
            self.balance[s].push(self.last_rel[s], F_WORK);
        }
        self.last_worth = worth;
        let sp_n = self.spark_k[..n].iter().filter(|&&k| k > 0.4 * WINDOW_CYCLES as f32).count();
        if sp_n == n {
            let mut sp = [0.0f32; MAX_CYL];
            for s in 0..n {
                sp[s] = self.spark[s] / self.spark_k[s];
            }
            let avg = sp[..n].iter().sum::<f32>() / n as f32;
            for s in 0..n {
                // Against the other coils where there are any; a lone coil against a fixed scale.
                let x = if n > 1 { (sp[s] * n as f32 - sp[s]) / (avg * n as f32 - sp[s]).max(1.0) } else { sp[s] / 1000.0 };
                self.sparks[s].push(x, if n > 1 { F_SPARK } else { 3.0 * F_SPARK });
            }
        }
        self.mixture.push(self.air_i / self.air_t - 1.0, F_AIR);
        self.throttle.push(self.flow / self.thr - 1.0, F_AIR * 1.5);
        self.clear_window();
        if self.mixture.n >= BASE_WINDOWS {
            if n > 1 && !(self.healthy_known[0] && self.healthy_known[1]) {
                self.begin(Why::Reference, self.healthy_known[0]);
            } else {
                self.think();
            }
        }
    }

    /// Turn symptoms into a finding, or into a question.
    fn think(&mut self) {
        let n = self.n_cyl;
        // Sensors before parts: a lying sensor makes everything else look broken.
        if self.known(Part::PressureSensor, 255) || self.known(Part::ThrottleSensor, 255) {
            return;
        }
        let track_moving = fabsf(self.track_gap.change()) > 0.004;
        let (mix, thr) = (self.mixture, self.throttle);
        let (dm, dt) = (mix.change(), thr.change());
        let opposed = (mix.high() && thr.low()) || (mix.low() && thr.high());
        if opposed && fabsf(dm) > 0.03 && fabsf(dt) > 0.03 && !track_moving {
            let z = mix.z(F_AIR);
            self.report(Part::PressureSensor, 255, sure(z), dt, z, 0.0);
            return;
        }
        for s in 0..n {
            if self.sparks[s].low() && self.sparks[s].change() < -0.03 {
                let z = self.sparks[s].z(F_SPARK);
                self.report(Part::Ignition, s as u8, sure(z), self.sparks[s].change(), z, 0.0);
            }
        }
        if thr.high() && dt > 0.03 && fabsf(dm) < 0.4 * dt && !track_moving {
            let z = thr.z(F_AIR * 1.5);
            self.report(Part::AirLeak, 255, sure(z), dt, z, 0.0);
        }
        let fuel_moved = fabsf(dt) < 0.5 * fabsf(dm);
        let leak_known = self.findings[..self.n_findings].iter().flatten().any(|f| f.part == Part::InjectorLeak);
        if mix.low() && dm < -0.03 && !leak_known && fuel_moved {
            if n == 1 {
                let z = mix.z(F_AIR);
                self.report(Part::InjectorLeak, 0, sure(z), dm, z, 0.0);
            } else {
                self.begin(Why::Leak, false);
            }
            return;
        }
        // A cylinder that has gone weak. Not while fuel is appearing from nowhere: a rich
        // cylinder makes its healthy neighbours look weak.
        if n > 1 && dm > -0.02 {
            let mut worst = (-0.025f32, n);
            for s in 0..n {
                if self.balance[s].low() && self.balance[s].change() < worst.0 && !self.explained(s as u8) {
                    worst = (self.balance[s].change(), s);
                }
            }
            if worst.1 < n {
                self.begin(Why::Weak(worst.1), true);
                return;
            }
        }
        let weak_known = self.findings[..self.n_findings].iter().flatten().any(|f| matches!(f.part, Part::InjectorWeak | Part::FuelDelivery));
        if mix.high() && dm > 0.04 && fuel_moved && !weak_known {
            if n == 1 {
                let z = mix.z(F_AIR);
                self.report(Part::InjectorWeak, 0, sure(z), -dm, z, 0.0);
            } else {
                self.begin(Why::Short, true);
            }
        }
    }

    fn begin(&mut self, why: Why, richer: bool) {
        self.answers = [0.0; MAX_CYL];
        self.next_slot(Ask { why, slot: 0, richer });
    }
    fn next_slot(&mut self, a: Ask) {
        self.ask = Some(a);
        self.ask_cycles = 0;
        self.ask_work = [0.0; MAX_CYL];
        self.ask_k = [0.0; MAX_CYL];
        self.clear_window();
    }

    fn question(&mut self, f: &Firing) {
        let Some(a) = self.ask else { return };
        let n = self.n_cyl;
        if self.ask_cycles >= TEST_SKIP {
            self.ask_work[f.slot] += f.work;
            self.ask_k[f.slot] += 1.0;
        }
        if !f.last {
            return;
        }
        self.ask_cycles += 1;
        if self.ask_cycles < TEST_SKIP + TEST_CYCLES {
            return;
        }
        // Its work against the others, now, minus the same before the question. The idle control
        // evens out the engine's total, so only the difference between cylinders says anything.
        let mean = |s: usize| self.ask_work[s] / self.ask_k[s].max(1.0);
        let others = (0..n).filter(|&s| s != a.slot).map(mean).sum::<f32>() / (n - 1).max(1) as f32;
        self.answers[a.slot] = (mean(a.slot) - others) / self.last_worth - self.last_rel[a.slot];
        if a.slot + 1 < n {
            self.next_slot(Ask { slot: a.slot + 1, ..a });
            return;
        }
        self.ask = None;
        self.clear_window();
        let which = a.richer as usize;
        if a.why == Why::Reference {
            self.healthy[which] = self.answers;
            self.healthy_known[which] = true;
            return;
        }
        // How differently does each cylinder answer from when it was healthy?
        let mut d = [0.0f32; MAX_CYL];
        let mut best = 0;
        for s in 0..n {
            d[s] = self.answers[s] - self.healthy[which][s];
            if d[s] > d[best] {
                best = s;
            }
        }
        let rest = |k: usize| (0..n).filter(|&s| s != k).map(|s| d[s]).sum::<f32>() / (n - 1) as f32;
        let zm = self.mixture.z(F_AIR);
        let dm = self.mixture.change();
        match a.why {
            Why::Leak => {
                if d[best] - rest(best) > 0.015 {
                    self.report(Part::InjectorLeak, best as u8, sure(zm), dm, zm, d[best]);
                }
            }
            Why::Short => {
                let margin = d[best] - rest(best);
                if margin > 0.03 {
                    self.report(Part::InjectorWeak, best as u8, sure(zm), -dm * n as f32, zm, d[best]);
                } else if rest(best) > 0.01 {
                    self.report(Part::FuelDelivery, 255, sure(zm) * 0.9, -dm, zm, rest(best));
                }
            }
            Why::Weak(k) => {
                let deficit = -self.balance[k].change();
                let z = self.balance[k].z(F_WORK);
                // Two witnesses for a starved cylinder: it picks up on more fuel, and the mixture
                // sensor sees the missing fuel in the exhaust. Lost compression has neither.
                let picks_up = (d[k] - rest(k)) / deficit.min(TEST_STEP);
                let seen = dm * n as f32 / deficit;
                if picks_up + seen > 1.0 {
                    self.report(Part::InjectorWeak, k as u8, sure(z), -deficit, z, d[k]);
                } else if self.sparks[k].change() < -0.03 {
                    self.report(Part::Ignition, k as u8, sure(z) * 0.9, -deficit, z, d[k]);
                } else {
                    // What is left over is called compression, so it has to be found twice.
                    self.suspect[k] += 1;
                    if self.suspect[k] >= 2 {
                        self.report(Part::Compression, k as u8, sure(z) * 0.8, -deficit, z, d[k]);
                    }
                }
            }
            Why::Reference => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A toy four-cylinder: gives every firing the work its mixture earns, with scatter.
    struct Toy {
        fuel: [f32; 4],
        extra: [f32; 4],
        strength: [f32; 4],
        spark: [f32; 4],
        map_gain: f32,
        air_leak: f32,
        seed: u32,
    }
    impl Toy {
        fn healthy() -> Toy {
            Toy { fuel: [1.0; 4], extra: [0.0; 4], strength: [1.0; 4], spark: [1.0; 4], map_gain: 1.0, air_leak: 0.0, seed: 1 }
        }
        fn noise(&mut self) -> f32 {
            self.seed = self.seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (self.seed >> 8) as f32 / 16_777_216.0 - 0.5
        }
        fn run(&mut self, d: &mut Doctor, windows: u32) {
            for _ in 0..windows * WINDOW_CYCLES as u32 {
                for s in 0..4 {
                    let f = self.fuel[s] * d.fuel_gain(s) + self.extra[s];
                    let lam = 1.0 / f;
                    let t = if lam >= 1.0 { 1.0 / lam } else { 1.0 + 0.3 * (1.0 - lam) - 1.9 * (1.0 - lam) * (1.0 - lam) };
                    let work = 800.0 * (t * self.strength[s] - 1.0) + 60.0 * self.noise();
                    let total: f32 = (0..4).map(|i| self.fuel[i] + self.extra[i]).sum::<f32>() / 4.0;
                    d.on_spark(s, 1200.0 * self.spark[s] * (1.0 + 0.06 * self.noise()));
                    d.on_firing(&Firing {
                        slot: s,
                        last: s == 3,
                        work,
                        worth: 800.0,
                        fuel_mg: 7.0,
                        air_implied: 100.0 / total * (1.0 + 0.01 * self.noise()),
                        air_then: 100.0 * self.map_gain,
                        flow_then: 4000.0 * self.map_gain * (1.0 + self.air_leak),
                        throttle_then: 4000.0,
                        speed: 0.9,
                        tracks: 0.001 * self.noise(),
                        quiet: true,
                        wobble: false,
                    });
                }
            }
        }
    }

    fn first(d: &Doctor) -> Option<(Part, u8)> {
        d.findings[0].map(|f| (f.part, f.slot))
    }

    #[test]
    fn a_healthy_engine_gets_a_clean_bill() {
        let mut d = Doctor::new(4);
        Toy::healthy().run(&mut d, 400);
        assert!(d.watching());
        assert_eq!(d.n_findings, 0, "{:?}", d.findings[0]);
    }

    #[test]
    fn each_fault_is_named_and_placed() {
        type Break = fn(&mut Toy);
        let cases: [(Part, u8, Break); 6] = [
            (Part::InjectorWeak, 2, |t| t.fuel[2] = 0.86),
            (Part::InjectorLeak, 1, |t| t.extra[1] = 0.22),
            (Part::Compression, 3, |t| t.strength[3] = 0.93),
            (Part::Ignition, 0, |t| t.spark[0] = 0.9),
            (Part::AirLeak, 255, |t| t.air_leak = 0.08),
            (Part::PressureSensor, 255, |t| t.map_gain = 1.08),
        ];
        for (part, slot, break_it) in cases {
            let mut d = Doctor::new(4);
            let mut t = Toy::healthy();
            t.run(&mut d, 40);
            assert_eq!(d.n_findings, 0);
            break_it(&mut t);
            t.run(&mut d, 80);
            assert_eq!(first(&d), Some((part, slot)), "wanted {part:?} on {slot}, all findings {:?}", &d.findings[..d.n_findings]);
        }
    }

    #[test]
    fn leaving_idle_stops_a_question() {
        let mut d = Doctor::new(4);
        d.ask = Some(Ask { why: Why::Leak, slot: 1, richer: true });
        assert!(d.fuel_gain(1) > 1.0);
        let f = Firing { slot: 0, last: false, work: 0.0, worth: 1.0, fuel_mg: 0.0, air_implied: 1.0, air_then: 1.0, flow_then: 1.0, throttle_then: 1.0, speed: 0.9, tracks: f32::NAN, quiet: false, wobble: false };
        d.on_firing(&f);
        assert_eq!(d.fuel_gain(1), 1.0);
    }

    #[test]
    fn cranking_shows_lost_compression() {
        let mut d = Doctor::new(4);
        let mut even = [0.0; MAX_CYL];
        even[..4].copy_from_slice(&[1.7, 1.71, 1.69, 1.7]);
        d.on_crank(&even, 4);
        Toy::healthy().run(&mut d, 40);
        let mut worn = even;
        worn[2] = 1.45;
        d.on_crank(&worn, 4);
        assert_eq!(first(&d), Some((Part::Compression, 2)));
    }
}
