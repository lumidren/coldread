//! Pull one sensor out of a running engine and see what is left.
//!
//! Each engine is started once and driven to a steady part-throttle state in gear. That
//! exact state is then copied, and one plug is pulled in each copy. So every case is
//! compared with the same engine, at the same instant, with nothing pulled.

use crate::run::Load;
use crate::stats::{quantiles, wilson};
use coldread_ecu::ecu::ControlMode;
use coldread_ecu::Phase;
use coldread_rig::json::{esc, get_bool, get_num, num, obj};
use coldread_rig::Rig;
use coldread_wire::{OutMode, N_AN, N_DIN, N_OUT};
use engines_dev::{dev_engine, Level, Options};
use hidden_engine::{AnSrc, DinSrc, Load as OutLoad};

/// Key, and the words used in the tables.
pub const CASES: [(&str, &str); 11] = [
    ("none", "nothing pulled"),
    ("pressure", "manifold pressure"),
    ("throttle1", "one throttle track"),
    ("throttle_all", "both throttle tracks"),
    ("pedal1", "one pedal track"),
    ("pedal_all", "both pedal tracks"),
    ("temperature", "coolant temperature"),
    ("mixture", "wideband"),
    ("knock", "all knock sensors"),
    ("cam", "cam sensor"),
    ("crank", "crank sensor"),
];

fn pull(rig: &mut Rig, case: &str) -> bool {
    let spec = rig.engine.spec();
    let pins = |src: AnSrc| (0..N_AN).filter(|&a| spec.an_src[a] == src).fold(0u16, |m, a| m | 1 << a);
    let (t1, t2, p1, p2, map, clt) = (pins(AnSrc::Tps1), pins(AnSrc::Tps2), pins(AnSrc::App1), pins(AnSrc::App2), pins(AnSrc::Map), pins(AnSrc::Clt));
    let cam = (0..N_DIN).filter(|&d| spec.din_src[d] == DinSrc::Cam).fold(0u8, |m, d| m | 1 << d);
    let h = &mut rig.human;
    match case {
        "pressure" => h.pulled_an |= map,
        "throttle1" => h.pulled_an |= t1,
        "throttle_all" => h.pulled_an |= t1 | t2,
        "pedal1" => h.pulled_an |= p1,
        "pedal_all" => h.pulled_an |= p1 | p2,
        "temperature" => h.pulled_an |= clt,
        "mixture" => h.pulled_wb = true,
        "knock" => h.pulled_knock = 3,
        "cam" => {
            if cam == 0 {
                return false;
            }
            h.pulled_din |= cam;
        }
        "crank" => h.pulled_crank = true,
        _ => {}
    }
    true
}

struct Leg {
    torque: f64,
    lambda: f64,
}

/// Run `secs` at this pedal position and average the last `tail` seconds.
fn leg(rig: &mut Rig, load: &Load, pedal: f64, gear: bool, secs: f64, tail: f64) -> Leg {
    rig.human.pedal = pedal;
    let n = (secs / 50.0e-6) as u64;
    let from = ((secs - tail) / 50.0e-6) as u64;
    let (mut k, mut tq, mut la) = (0.0, 0.0, 0.0);
    for i in 0..n {
        load.apply(rig, gear);
        rig.tick();
        if i >= from && i % 100 == 0 {
            let t = rig.engine.truth();
            tq += t.torque_ind - t.torque_fric;
            la += t.lambda_exh;
            k += 1.0;
        }
    }
    Leg { torque: tq / k, lambda: la / k }
}

pub fn job(seed: u64) -> String {
    let spec = dev_engine(seed, Options { level: Level::Two, start_c: if seed % 2 == 0 { 20.0 } else { 85.0 } });
    let load = Load::for_engine(&spec);
    let label = spec.label.clone();
    let n_cyl = spec.n_cyl;
    let mut rig = Rig::new(spec, seed);
    let mut since = None;
    loop {
        rig.tick();
        let t = rig.time_s();
        if since.is_none() && rig.ecu.mode == ControlMode::Futures {
            since = Some(t);
        }
        if since.map_or(false, |s| t > s + 5.0) || rig.ecu.phase == Phase::Refused || t > 70.0 {
            break;
        }
    }
    let reached = since.is_some() && rig.ecu.phase == Phase::Running;
    let mut out: Vec<(String, String)> = vec![
        ("seed".into(), num(seed as f64)),
        ("label".into(), esc(&label)),
        ("n_cyl".into(), num(n_cyl as f64)),
        ("reached".into(), reached.to_string()),
        ("refusal".into(), esc(&format!("{:?}", rig.ecu.refusal))),
    ];
    if reached {
        rig.auto_key = false;
        leg(&mut rig, &load, 0.35, true, 7.0, 1.0);
        for (case, _) in CASES {
            let mut r = rig.clone();
            if !pull(&mut r, case) {
                continue;
            }
            let before = r.engine.truth().counters;
            let mut add = |k: &str, v: String| out.push((format!("{case}_{k}"), v));
            if case == "crank" {
                // How long until nothing is driven any more?
                let t0 = r.time_s();
                let mut last_drive = t0;
                for _ in 0..40_000 {
                    r.tick();
                    let w = r.engine.spec();
                    let driven = (0..N_OUT).any(|o| r.last_out.out[o].mode == OutMode::Drive && matches!(w.out_load[o], OutLoad::Injector(_) | OutLoad::Coil(_)));
                    if driven {
                        last_drive = r.time_s();
                    }
                }
                add("off_ms", num((last_drive - t0) * 1000.0));
                add("alive", (r.ecu.phase == Phase::Running).to_string());
                continue;
            }
            let part = leg(&mut r, &load, 0.35, true, 5.0, 2.5);
            let more = leg(&mut r, &load, 0.6, true, 3.5, 1.5);
            leg(&mut r, &load, 0.0, true, 3.0, 1.0);
            let idle = leg(&mut r, &load, 0.0, false, 3.0, 1.5);
            let c = r.engine.truth().counters;
            add("alive", (r.ecu.phase == Phase::Running && r.engine.rpm() > 400.0).to_string());
            add("part_torque", num(part.torque));
            add("part_lambda", num(part.lambda));
            add("more_torque", num(more.torque));
            add("more_lambda", num(more.lambda));
            add("idle_lambda", num(idle.lambda));
            add("idle_rpm", num(r.engine.rpm()));
            add("burns", num((c.burns - before.burns) as f64));
            add("knocks", num((c.knock_events - before.knock_events) as f64));
            add("heavy", num((c.knock_heavy - before.knock_heavy) as f64));
            add("misfires", num((c.misfires - before.misfires) as f64));
        }
    }
    let pairs: Vec<(&str, String)> = out.iter().map(|(k, v)| (k.as_str(), v.clone())).collect();
    obj(&pairs)
}

pub fn summary(lines: &[String], command: &str) -> String {
    let reached: Vec<&String> = lines.iter().filter(|l| get_bool(l, "reached") == Some(true)).collect();
    let q = |v: Vec<f64>| {
        let n = v.len();
        let (lo, med, hi) = quantiles(v);
        obj(&[("n", num(n as f64)), ("p10", num(lo)), ("median", num(med)), ("p90", num(hi))])
    };
    let mut cases: Vec<(String, String)> = Vec::new();
    for (case, words) in CASES {
        let key = |k: &str| format!("{case}_{k}");
        let have: Vec<&&String> = reached.iter().filter(|l| get_bool(l, &key("alive")).is_some()).collect();
        let alive = have.iter().filter(|l| get_bool(l, &key("alive")) == Some(true)).count();
        let (lo, hi) = wilson(alive, have.len());
        // Torque against the same engine with nothing pulled.
        let ratio = |k: &str| -> Vec<f64> {
            have.iter()
                .filter_map(|l| Some(get_num(l, &key(k))? / get_num(l, &format!("none_{k}"))?))
                .filter(|x| x.is_finite())
                .collect()
        };
        let vals = |k: &str| -> Vec<f64> { have.iter().filter_map(|l| get_num(l, &key(k))).collect() };
        let sum = |k: &str| vals(k).iter().sum::<f64>();
        let per = |k: &str| if sum("burns") > 0.0 { 1000.0 * sum(k) / sum("burns") } else { f64::NAN };
        cases.push((
            case.into(),
            obj(&[
                ("words", esc(words)),
                ("engines", num(have.len() as f64)),
                ("still_running", num(alive as f64)),
                ("still_running_lo", num(lo)),
                ("still_running_hi", num(hi)),
                ("part_torque_ratio", q(ratio("part_torque"))),
                ("more_torque_ratio", q(ratio("more_torque"))),
                ("part_lambda", q(vals("part_lambda"))),
                ("more_lambda", q(vals("more_lambda"))),
                ("knocks_per_1000", num(per("knocks"))),
                ("heavy_knocks", num(sum("heavy"))),
                ("misfires_per_1000", num(per("misfires"))),
                ("off_ms_worst", num(vals("off_ms").into_iter().fold(f64::NAN, f64::max))),
            ]),
        ));
    }
    let pairs: Vec<(&str, String)> = cases.iter().map(|(k, v)| (k.as_str(), v.clone())).collect();
    obj(&[
        ("simulated", "true".into()),
        ("what", esc("One sensor pulled from a running engine at part throttle in gear, against the same engine at the same instant with nothing pulled. Level 2 development engines.")),
        ("command", esc(command)),
        ("engines", num(lines.len() as f64)),
        ("engines_reached", num(reached.len() as f64)),
        ("cases", obj(&pairs)),
    ])
}
