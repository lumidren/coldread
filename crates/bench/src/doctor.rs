//! Wear one part of a running engine and see when the doctor notices, and what it says.
//!
//! Real wear takes months. Here each fault grows in a straight line from nothing to its full
//! size in one minute of idling, and the run stops at the first finding. Each engine is warmed
//! up and watched once, then copied for every fault, plus copies that stay healthy.

use crate::run::Load;
use crate::stats::{quantiles, wilson};
use coldread_ecu::doctor::Part;
use coldread_ecu::Phase;
use coldread_rig::json::{esc, get_bool, get_num, get_str, num, obj};
use coldread_rig::Rig;
use coldread_wire::N_AN;
use engines_dev::{dev_engine, Level, Options};
use hidden_engine::{AnSrc, EngineSpec, Load as OutLoad};
use std::collections::BTreeMap;

const RAMP_S: f64 = 60.0;
const RUN_S: f64 = 75.0;

/// Fault, what it is in words, the part it should be blamed on, and full size in words.
pub const FAULTS: [(&str, &str, Part, &str); 7] = [
    ("clogged", "clogged injector", Part::InjectorWeak, "40 % less flow"),
    ("leaking", "leaking injector", Part::InjectorLeak, "0.8 % of its open flow when shut"),
    ("compression", "falling compression", Part::Compression, "blow-by ten times normal"),
    ("ignition", "weak ignition", Part::Ignition, "60 % less spark energy"),
    ("air_leak", "air leak", Part::AirLeak, "leak twice the shut-throttle flow"),
    ("pressure", "drifting pressure sensor", Part::PressureSensor, "reads 20 % high"),
    ("throttle", "drifting throttle sensor", Part::ThrottleSensor, "one track 0.3 V high"),
];

fn wear(s: &mut EngineSpec, healthy: &EngineSpec, fault: &str, c: usize, r: f64) {
    match fault {
        "clogged" => s.inj_flow[c] = healthy.inj_flow[c] * (1.0 - 0.4 * r),
        "leaking" => s.inj_leak[c] = 0.008 * healthy.inj_nominal * r,
        "compression" => s.comp_leak[c] = 2.25e-6 * (healthy.bore / 0.086).powi(2) * r,
        "ignition" => s.ign_weak[c] = healthy.ign_weak[c] * (1.0 - 0.6 * r),
        "air_leak" => s.air_leak = 2.0 * healthy.throttle_leak * r,
        "pressure" | "throttle" => {
            let src = if fault == "pressure" { AnSrc::Map } else { AnSrc::Tps1 };
            if let Some(a) = (0..N_AN).find(|&a| healthy.an_src[a] == src) {
                s.an_drift[a] = if fault == "pressure" { (1.0 + 0.2 * r, 0.0) } else { (1.0, 0.3 * r) };
            }
        }
        _ => {}
    }
}

pub fn job(seed: u64) -> String {
    let spec = dev_engine(seed, Options { level: Level::Two, start_c: 85.0 });
    let load = Load::for_engine(&spec);
    let n = spec.n_cyl;
    let c = seed as usize % n;
    let mut out: Vec<(String, String)> = vec![("seed".into(), num(seed as f64)), ("label".into(), esc(&spec.label)), ("n_cyl".into(), num(n as f64))];
    let mut rig = Rig::new(spec, seed);
    while !rig.ecu.doctor.watching() && rig.ecu.phase != Phase::Refused && rig.time_s() < 150.0 {
        rig.tick();
        crate::run::trace(&rig);
    }
    let watching = rig.ecu.doctor.watching();
    out.push(("watching".into(), watching.to_string()));
    out.push(("watching_s".into(), num(rig.time_s())));
    out.push(("early_findings".into(), num(rig.ecu.doctor.n_findings as f64)));
    if watching && rig.ecu.doctor.n_findings == 0 {
        rig.auto_key = false;
        let healthy = rig.engine.spec().clone();
        // CR_FAULT=throttle looks at one fault only, for a trace.
        let only = std::env::var("CR_FAULT").ok();
        for fault in FAULTS.iter().map(|f| f.0).chain(["healthy", "healthy_driven"]) {
            if only.as_deref().map_or(false, |o| o != fault) {
                continue;
            }
            let mut r = rig.clone();
            let miss0 = r.engine.truth().counters.misfires;
            let (mut found, mut at) = (None, RUN_S);
            for k in 0..(RUN_S / 50.0e-6) as u64 {
                let t = k as f64 * 50.0e-6;
                if k % 2000 == 0 {
                    let sev = (t / RAMP_S).min(1.0);
                    wear(r.engine.spec_mut(), &healthy, fault, c, sev);
                    if fault == "healthy_driven" {
                        // Twenty seconds of driving out of every forty.
                        r.human.pedal = match (t % 40.0) as u32 {
                            10..=19 => 0.35,
                            20..=26 => 0.8,
                            _ => 0.0,
                        };
                    }
                    if let Some(f) = r.ecu.doctor.findings[0] {
                        found = Some(f);
                        at = t;
                        break;
                    }
                }
                let gear = fault == "healthy_driven" && (10.0..30.0).contains(&(t % 40.0));
                load.apply(&mut r, gear);
                r.tick();
                if only.is_some() {
                    crate::run::trace(&r);
                }
            }
            if fault == "compression" && found.is_none() {
                // Not noticed while running: switch off, and crank it again as any driver would.
                r.human.key_on = false;
                r.run(3.0);
                r.human.key_on = true;
                r.run(0.5);
                r.human.cranking = true;
                for _ in 0..240_000 {
                    r.tick();
                    if r.ecu.phase == Phase::FirstFire || r.ecu.phase == Phase::Refused {
                        break;
                    }
                }
                found = r.ecu.doctor.findings[0];
                out.push(("compression_at_restart".into(), found.is_some().to_string()));
            }
            let mut add = |k: &str, v: String| out.push((format!("{fault}_{k}"), v));
            add("found", found.is_some().to_string());
            add("s", num(at));
            add("gap", num(r.ecu.doctor.track_gap.change() as f64));
            add("gap_z", num(r.ecu.doctor.track_gap.sigmas() as f64));
            add("alive", (r.ecu.phase == Phase::Running).to_string());
            if let Some(f) = found {
                add("part", esc(&format!("{:?}", f.part)));
                add("severity", num((at / RAMP_S).min(1.0)));
                add("confidence", num(f.confidence as f64));
                add("change", num(f.change as f64));
                add("misfires", num((r.engine.truth().counters.misfires - miss0) as f64));
                // Was the right cylinder named? Follow the coil wire to the truth.
                let place = if f.slot == 255 {
                    true
                } else {
                    let o = r.ecu.wiring().coil[f.slot as usize] as usize;
                    healthy.out_load[o] == OutLoad::Coil(c as u8)
                };
                add("place", place.to_string());
            }
        }
    }
    let pairs: Vec<(&str, String)> = out.iter().map(|(k, v)| (k.as_str(), v.clone())).collect();
    obj(&pairs)
}

pub fn summary(lines: &[String], command: &str) -> String {
    let seen: Vec<&String> = lines.iter().filter(|l| get_bool(l, "healthy_found").is_some()).collect();
    let share = |k: usize, n: usize| {
        let (lo, hi) = wilson(k, n);
        obj(&[("count", num(k as f64)), ("of", num(n as f64)), ("share", num(k as f64 / n.max(1) as f64)), ("ci95_lo", num(lo)), ("ci95_hi", num(hi))])
    };
    let q = |v: Vec<f64>| {
        let (lo, med, hi) = quantiles(v);
        obj(&[("p10", num(lo)), ("median", num(med)), ("p90", num(hi))])
    };
    let mut faults = Vec::new();
    for (key, words, part, full) in FAULTS {
        let k = |x: &str| format!("{key}_{x}");
        let found: Vec<&&String> = seen.iter().filter(|l| get_bool(l, &k("found")) == Some(true)).collect();
        let right: Vec<&&&String> = found.iter().filter(|l| get_str(l, &k("part")) == Some(format!("{part:?}")) && get_bool(l, &k("place")) == Some(true)).collect();
        let mut blamed: BTreeMap<String, usize> = BTreeMap::new();
        for l in &found {
            let p = get_str(l, &k("part")).unwrap_or_default();
            let p = if get_bool(l, &k("place")) == Some(false) { format!("{p}, wrong cylinder") } else { p };
            *blamed.entry(p).or_default() += 1;
        }
        faults.push((
            key,
            obj(&[
                ("words", esc(words)),
                ("full_size", esc(full)),
                ("noticed", share(found.len(), seen.len())),
                ("right", share(right.len(), seen.len())),
                ("blamed", format!("{{{}}}", blamed.iter().map(|(a, b)| format!("{}:{b}", esc(a))).collect::<Vec<_>>().join(","))),
                ("size_when_noticed", q(right.iter().filter_map(|l| get_num(l, &k("severity"))).collect())),
                ("misfires_before", q(right.iter().filter_map(|l| get_num(l, &k("misfires"))).collect())),
            ]),
        ));
    }
    let false_alarms: usize = ["healthy", "healthy_driven"].iter().map(|c| seen.iter().filter(|l| get_bool(l, &format!("{c}_found")) == Some(true)).count()).sum();
    let hours: f64 = seen.iter().map(|l| (get_num(l, "healthy_s").unwrap_or(0.0) + get_num(l, "healthy_driven_s").unwrap_or(0.0)) / 3600.0).sum();
    let early = lines.iter().filter(|l| get_num(l, "early_findings").unwrap_or(0.0) > 0.0).count();
    obj(&[
        ("simulated", "true".into()),
        ("what", esc("Doctor mode: one part worn from nothing to full size in 60 s of idling, first finding judged. Level 2 development engines, warm.")),
        ("command", esc(command)),
        ("engines", num(lines.len() as f64)),
        ("engines_watched", num(seen.len() as f64)),
        ("watching_after_s", q(seen.iter().filter_map(|l| get_num(l, "watching_s")).collect())),
        ("faults", obj(&faults)),
        ("healthy_runs", num(2.0 * seen.len() as f64)),
        ("false_alarms", num((false_alarms + early) as f64)),
        ("healthy_hours", num(hours)),
    ])
}
