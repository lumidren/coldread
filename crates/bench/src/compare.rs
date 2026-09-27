//! COLDREAD against a perfect tune and against a table ECU, on a simulated dyno.
//!
//! All three run the same engine at the same speed and the same throttle opening. COLDREAD
//! has met the engine that minute. The perfect tune is found by trying every spark timing on
//! the engine itself and reading the hidden truth. The table ECU is what a careful person
//! would build with a dyno: spark and air measured at the four table cells around the point,
//! interpolated between them, with the usual margin taken off the spark.
//!
//! Neither rival exists in the ECU. They live here, on the side that may see the truth.

use crate::stats::quantiles;
use coldread_ecu::ecu::ControlMode;
use coldread_ecu::Phase;
use coldread_rig::json::{esc, get_bool, get_num, num, obj};
use coldread_rig::Rig;
use coldread_wire::{EcuOut, OutCmd, OutMode, NEVER, N_OUT};
use engines_dev::{dev_engine, Level, Options};
use hidden_engine::{Engine, Human, Load as OutLoad};

const DWELL_US: f64 = 3200.0;
/// Degrees a tuner leaves in hand on every cell of a spark table.
const TABLE_MARGIN: f64 = 3.0;
const THROTTLE_CELLS: [f64; 9] = [0.02, 0.05, 0.08, 0.12, 0.18, 0.28, 0.45, 0.7, 1.0];

/// Holds the crank at one speed and measures what the engine makes of it.
struct Dyno {
    w0: f64,
    i: f64,
    size: f64,
}

impl Dyno {
    fn new(rpm: f64, disp: f64) -> Dyno {
        Dyno { w0: rpm * std::f64::consts::PI / 30.0, i: 0.0, size: disp / 0.002 }
    }
    fn hold(&mut self, e: &Engine, h: &mut Human) {
        let err = e.rpm() * std::f64::consts::PI / 30.0 - self.w0;
        self.i = (self.i + 4.0 * self.size * err * 50.0e-6).clamp(-60.0 * self.size, 400.0 * self.size);
        h.load_torque = 3.0 * self.size * err + self.i;
        h.load_inertia = 1.5 * self.size;
    }
}

/// A controller that is allowed to see everything.
struct Oracle {
    adv: f64,
    lambda: f64,
    throttle: f64,
    /// Air per cylinder to meter fuel for. None: read it from the truth.
    air: Option<f64>,
    jobs: [OutCmd; N_OUT],
    fired: [f64; 8],
    fed: [f64; 8],
}

impl Oracle {
    fn new(adv: f64, lambda: f64, throttle: f64, air: Option<f64>) -> Oracle {
        Oracle { adv, lambda, throttle, air, jobs: [OutCmd::OFF; N_OUT], fired: [-1.0e9; 8], fed: [-1.0e9; 8] }
    }
    fn step(&mut self, e: &Engine) -> EcuOut {
        let t = e.truth();
        let s = e.spec();
        let now = t.t_us as f64;
        let per_us = t.rpm.max(100.0) * 6.0e-6;
        let cyc = 720.0 / per_us;
        let mut out = EcuOut::SILENT;
        let inj_open = -s.inj_l / s.inj_r * (1.0 - s.inj_i_open * s.inj_r / (t.vbatt - 0.25)).max(0.05).ln() * 1.0e6 + 330.0 - 450.0;
        for o in 0..N_OUT {
            if self.jobs[o].mode == OutMode::Drive && now > self.jobs[o].off_at as f64 + 100.0 {
                self.jobs[o] = OutCmd::OFF;
            }
            match s.out_load[o] {
                OutLoad::PumpRelay => self.jobs[o] = OutCmd::drive(1, NEVER),
                OutLoad::Coil(c) => {
                    let c = c as usize;
                    let phi = (t.theta - s.tdc[c]).rem_euclid(720.0);
                    let until = (720.0 - self.adv - phi).rem_euclid(720.0) / per_us;
                    if until < DWELL_US + 150.0 && until > 0.6 * DWELL_US && now - self.fired[c] > 0.5 * cyc {
                        self.jobs[o] = OutCmd::drive((now + (until - DWELL_US).max(0.0)) as u64, (now + until) as u64);
                        self.fired[c] = now;
                    }
                }
                OutLoad::Injector(c) => {
                    let c = c as usize;
                    let phi = (t.theta - s.tdc[c]).rem_euclid(720.0);
                    let air = self.air.unwrap_or(t.cyl[c].air_kg);
                    let pw = air / (s.afr_stoich * self.lambda) / s.inj_flow[c] * 1.0e6 + inj_open;
                    let until = (300.0 - phi).rem_euclid(720.0) / per_us;
                    if until < pw + 150.0 && now - self.fed[c] > 0.5 * cyc && self.jobs[o].mode == OutMode::Off {
                        self.jobs[o] = OutCmd::drive(now as u64 + 50, (now + 50.0 + pw) as u64);
                        self.fed[c] = now;
                    }
                }
                _ => {}
            }
        }
        out.out = self.jobs;
        let off = self.throttle - s.etb.limp;
        let ff = (s.etb.k_spring * off + s.etb.preload * (off / 0.004).tanh()) / s.etb.k_motor;
        out.etb_duty = (ff + 5.0 * (self.throttle - t.throttle)).clamp(-1.0, 1.0) as f32;
        out
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct Reading {
    torque: f64,
    /// Fuel, grams per second.
    fuel: f64,
    knocks: f64,
    burns: f64,
    lambda: f64,
    air: f64,
    throttle: f64,
}

/// Average over `secs` of whatever `tick` does to the engine.
fn read(secs: f64, mut tick: impl FnMut() -> (f64, f64, f64, f64, f64)) -> [f64; 5] {
    let n = (secs / 50.0e-6) as u64;
    let mut a = [0.0; 5];
    for _ in 0..n {
        let x = tick();
        for (s, v) in a.iter_mut().zip([x.0, x.1, x.2, x.3, x.4]) {
            *s += v / n as f64;
        }
    }
    a
}

fn oracle_run(engine: &Engine, human: &Human, dyno: &mut Dyno, o: &mut Oracle, settle: f64, secs: f64) -> (Engine, Reading) {
    let mut e = engine.clone();
    let mut h = *human;
    let mut go = |e: &mut Engine| {
        dyno.hold(e, &mut h);
        let cmd = o.step(e);
        e.step(&cmd, &h);
    };
    for _ in 0..(settle / 50.0e-6) as u64 {
        go(&mut e);
    }
    let t0 = e.truth();
    let a = read(secs, || {
        go(&mut e);
        let t = e.truth();
        (t.torque_ind - t.torque_fric, t.lambda_exh, t.cyl[0].air_kg, t.throttle, 0.0)
    });
    let t1 = e.truth();
    let r = Reading {
        torque: a[0],
        lambda: a[1],
        air: a[2],
        throttle: a[3],
        fuel: (t1.fuel_kg - t0.fuel_kg) * 1000.0 / secs,
        knocks: (t1.counters.knock_events - t0.counters.knock_events) as f64,
        burns: (t1.counters.burns - t0.counters.burns) as f64,
    };
    (e, r)
}

/// Try spark timings until the best one that does not knock is found.
fn best_spark(engine: &Engine, human: &Human, rpm: f64, throttle: f64, lambda: f64) -> (f64, Reading) {
    let disp = engine.spec().displacement();
    let mut dyno = Dyno::new(rpm, disp);
    let mut base = engine.clone();
    let mut best = (0.0, Reading { torque: f64::MIN, ..Reading::default() });
    let mut at = 6.0;
    let (next, _) = oracle_run(&base, human, &mut dyno, &mut Oracle::new(at, lambda, throttle, None), 1.5, 0.1);
    base = next;
    let mut falling = 0;
    while at <= 58.0 && falling < 2 {
        let (next, r) = oracle_run(&base, human, &mut dyno, &mut Oracle::new(at, lambda, throttle, None), 0.25, 0.6);
        base = next;
        if r.knocks > 0.004 * r.burns {
            break;
        }
        if r.torque > best.1.torque {
            best = (at, r);
            falling = 0;
        } else {
            falling += 1;
        }
        at += 3.0;
    }
    best
}

pub fn job(seed: u64) -> String {
    let spec = dev_engine(seed, Options { level: Level::Two, start_c: 85.0 });
    let (n_cyl, ceiling, disp) = (spec.n_cyl, spec.rev_ceiling, spec.displacement());
    let mut out: Vec<(String, String)> = vec![("seed".into(), num(seed as f64)), ("label".into(), esc(&spec.label)), ("n_cyl".into(), num(n_cyl as f64)), ("litres".into(), num(disp * 1000.0))];
    let mut rig = Rig::new(spec, seed);
    let mut since = None;
    while rig.time_s() < 90.0 && rig.ecu.phase != Phase::Refused && since.map_or(true, |s| rig.time_s() < s + 3.0) {
        rig.tick();
        if since.is_none() && rig.ecu.mode == ControlMode::Futures {
            since = Some(rig.time_s());
        }
    }
    let reached = since.is_some() && rig.ecu.phase == Phase::Running;
    out.push(("reached".into(), reached.to_string()));
    if reached {
        rig.auto_key = false;
        for (name, pedal, share, lambda) in [("part", 0.30, 0.40, 1.0), ("full", 1.0, 0.62, 0.9)] {
            let rpm = share * ceiling;
            let mut dyno = Dyno::new(rpm, disp);
            rig.human.pedal = pedal;
            for _ in 0..(20.0 / 50.0e-6) as u64 {
                dyno.hold(&rig.engine, &mut rig.human);
                rig.tick();
            }
            let t0 = rig.engine.truth();
            let secs = 3.0;
            let a = read(secs, || {
                dyno.hold(&rig.engine, &mut rig.human);
                rig.tick();
                let t = rig.engine.truth();
                (t.torque_ind - t.torque_fric, t.lambda_exh, t.rpm, t.throttle, rig.ecu.adv_sent as f64)
            });
            let t1 = rig.engine.truth();
            let fuel = (t1.fuel_kg - t0.fuel_kg) * 1000.0 / secs;
            let knocks = (t1.counters.knock_events - t0.counters.knock_events) as f64;
            let alive = rig.ecu.phase == Phase::Running;
            let throttle = a[3];
            // The perfect tune, same throttle, same speed.
            let (adv, perfect) = best_spark(&rig.engine, &rig.human, rpm, throttle, lambda);
            // The table ECU: the four cells around this point, then interpolate.
            let r0 = (rpm / 1000.0).floor() * 1000.0;
            let fr = (rpm - r0) / 1000.0;
            let k = THROTTLE_CELLS.iter().rposition(|&c| c <= throttle.max(THROTTLE_CELLS[0])).unwrap_or(0).min(THROTTLE_CELLS.len() - 2);
            let ft = ((throttle - THROTTLE_CELLS[k]) / (THROTTLE_CELLS[k + 1] - THROTTLE_CELLS[k])).clamp(0.0, 1.0);
            let (mut t_adv, mut t_air) = (0.0, 0.0);
            for (dr, wr) in [(0.0, 1.0 - fr), (1000.0, fr)] {
                for (j, wt) in [(k, 1.0 - ft), (k + 1, ft)] {
                    if wr * wt < 0.02 {
                        continue;
                    }
                    let (a0, r) = best_spark(&rig.engine, &rig.human, (r0 + dr).max(1000.0), THROTTLE_CELLS[j], lambda);
                    t_adv += wr * wt * (a0 - TABLE_MARGIN);
                    t_air += wr * wt * r.air;
                }
            }
            let mut d2 = Dyno::new(rpm, disp);
            // Part throttle runs closed loop on the mixture sensor, as every table ECU does. Full
            // throttle runs on the table's air.
            let air = if name == "full" { Some(t_air) } else { None };
            let (_, table) = oracle_run(&rig.engine, &rig.human, &mut d2, &mut Oracle::new(t_adv, lambda, throttle, air), 1.5, 1.5);
            let mut add = |k: &str, v: f64| out.push((format!("{name}_{k}"), num(v)));
            add("alive", alive as u8 as f64);
            add("rpm", a[2]);
            add("throttle", throttle);
            add("torque", a[0]);
            add("lambda", a[1]);
            add("adv", a[4]);
            add("fuel", fuel);
            add("knocks", knocks);
            add("perfect_torque", perfect.torque);
            add("perfect_adv", adv);
            add("perfect_fuel", perfect.fuel);
            add("table_torque", table.torque);
            add("table_adv", t_adv);
            add("table_fuel", table.fuel);
            add("table_lambda", table.lambda);
            add("table_knocks", table.knocks);
            add("table_throttle", table.throttle);
        }
    }
    let pairs: Vec<(&str, String)> = out.iter().map(|(k, v)| (k.as_str(), v.clone())).collect();
    obj(&pairs)
}

pub fn summary(lines: &[String], command: &str) -> String {
    let ok: Vec<&String> = lines.iter().filter(|l| get_bool(l, "reached") == Some(true)).collect();
    let q = |v: Vec<f64>| {
        let n = v.len();
        let (lo, med, hi) = quantiles(v);
        obj(&[("n", num(n as f64)), ("p10", num(lo)), ("median", num(med)), ("p90", num(hi))])
    };
    let mut points = Vec::new();
    for name in ["part", "full"] {
        let g = |l: &str, k: &str| get_num(l, &format!("{name}_{k}"));
        let good: Vec<&&String> = ok.iter().filter(|l| g(l, "alive") == Some(1.0) && g(l, "perfect_torque").map_or(false, |t| t > 0.0)).collect();
        let ratio = |a: &str, b: &str| -> Vec<f64> { good.iter().filter_map(|l| Some(g(l, a)? / g(l, b)?)).filter(|x| x.is_finite()).collect() };
        // Fuel for the same work, against the rival.
        let burn = |rival: &str| -> Vec<f64> {
            good.iter()
                .filter_map(|l| Some((g(l, "fuel")? / g(l, "torque")?) / (g(l, &format!("{rival}_fuel"))? / g(l, &format!("{rival}_torque"))?)))
                .filter(|x| x.is_finite() && *x > 0.0)
                .collect()
        };
        points.push((
            name,
            obj(&[
                ("engines", num(good.len() as f64)),
                ("torque_vs_perfect", q(ratio("torque", "perfect_torque"))),
                ("torque_vs_table", q(ratio("torque", "table_torque"))),
                ("table_vs_perfect", q(ratio("table_torque", "perfect_torque"))),
                ("fuel_vs_perfect", q(burn("perfect"))),
                ("fuel_vs_table", q(burn("table"))),
                ("spark_minus_perfect_deg", q(good.iter().filter_map(|l| Some(g(l, "adv")? - g(l, "perfect_adv")?)).collect())),
                ("lambda", q(good.iter().filter_map(|l| g(l, "lambda")).collect())),
                ("knocks", num(good.iter().filter_map(|l| g(l, "knocks")).sum())),
                ("table_knocks", num(good.iter().filter_map(|l| g(l, "table_knocks")).sum())),
            ]),
        ));
    }
    obj(&[
        ("simulated", "true".into()),
        ("what", esc("COLDREAD against a perfect tune found from the hidden truth and a calibrated table ECU, same engine, same speed, same throttle. Level 2 development engines, warm, after 20 s at each point.")),
        ("command", esc(command)),
        ("engines", num(lines.len() as f64)),
        ("engines_reached", num(ok.len() as f64)),
        ("points", obj(&points)),
    ])
}
