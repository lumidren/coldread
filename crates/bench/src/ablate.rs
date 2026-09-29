//! What is each ability worth? The same engines, with one ability switched off at a time.

use crate::run::{run_with, Script};
use crate::stats::quantiles;
use coldread_ecu::Features;
use coldread_rig::json::{esc, get_num, get_str, num, obj};
use engines_dev::{dev_engine, Level, Options};

pub const VARIANTS: [(&str, &str); 7] = [
    ("all", "everything on"),
    ("futures", "no futures engine: plain feedback loops"),
    ("battery_sag", "starter not read from battery sag"),
    ("wall_film", "no account of fuel on the port wall"),
    ("spark_search", "no search for best-torque spark"),
    ("knock_belief", "no belief about knock, only reaction"),
    ("stand_in", "no stand-in for a lost pressure sensor"),
];

fn features(v: &str) -> Features {
    let mut f = Features::ALL;
    match v {
        "futures" => f.futures = false,
        "battery_sag" => f.battery_sag = false,
        "wall_film" => f.wall_film = false,
        "spark_search" => f.spark_search = false,
        "knock_belief" => f.knock_belief = false,
        "stand_in" => f.stand_in = false,
        _ => {}
    }
    f
}

pub fn jobs(engines: usize) -> Vec<(String, (u64, &'static str))> {
    let mut v = Vec::new();
    for s in 0..engines as u64 {
        // CR_VARIANTS=all,futures runs only those.
        let only = std::env::var("CR_VARIANTS").ok();
        for (key, _) in VARIANTS.iter().filter(|x| only.as_ref().map_or(true, |o| o.split(',').any(|y| y == x.0))) {
            v.push((format!("{s:05}-{key}"), (s, *key)));
        }
    }
    v
}

pub fn job((seed, variant): (u64, &'static str)) -> String {
    let spec = dev_engine(seed, Options { level: Level::Two, start_c: if seed % 2 == 0 { 20.0 } else { 85.0 } });
    // The stand-in only matters once the sensor is gone, so in that pair it is pulled after the drive.
    let r = run_with(spec, seed, Script { lose_pressure: true, ..Script::default() }, features(variant));
    let j = r.json();
    format!("{{\"variant\":{},{}", esc(variant), &j[1..])
}

pub fn summary(lines: &[String], command: &str) -> String {
    let mut out = Vec::new();
    for (key, words) in VARIANTS {
        let ls: Vec<&String> = lines.iter().filter(|l| get_str(l, "variant").as_deref() == Some(key)).collect();
        let med = |k: &str| quantiles(ls.iter().filter_map(|l| get_num(l, k)).collect()).1;
        let sum = |k: &str| ls.iter().filter_map(|l| get_num(l, k)).sum::<f64>();
        let count = |v: &str| ls.iter().filter(|l| get_str(l, "outcome").as_deref() == Some(v)).count() as f64;
        // Torque against the same engine with everything on.
        let ratio = |what: &str| -> Vec<f64> { ls
            .iter()
            .filter_map(|l| {
                let seed = get_num(l, "seed")?;
                let full = lines.iter().find(|m| get_str(m, "variant").as_deref() == Some("all") && get_num(m, "seed") == Some(seed))?;
                Some(get_num(l, what)? / get_num(full, what)?)
            })
            .filter(|x| x.is_finite() && *x > 0.0)
            .collect() };
        let tdc: Vec<f64> = ls.iter().filter_map(|l| get_num(l, "tdc_worst")).filter(|x| *x != 0.0).map(f64::abs).collect();
        let lost = ls.iter().filter(|l| get_num(l, "survived_loss").is_some()).count() as f64;
        out.push((
            key,
            obj(&[
                ("words", esc(words)),
                ("engines", num(ls.len() as f64)),
                ("correct", num(count("correct"))),
                ("wrong", num(count("wrong"))),
                ("refused", num(count("refused"))),
                ("unfinished", num(count("unfinished"))),
                ("extra_key_turns", num(ls.iter().filter_map(|l| get_num(l, "crank_attempts")).map(|x| (x - 1.0).max(0.0)).sum())),
                ("tdc_abs_p90", num(quantiles(tdc).2)),
                ("idle_rpm_sd", num(med("idle_rpm_sd"))),
                ("part_lambda_sd", num(med("part_lambda_sd"))),
                ("part_torque_ratio", num(quantiles(ratio("part_torque")).1)),
                ("full_torque_ratio", num(quantiles(ratio("wot_torque")).1)),
                ("knocks_per_1000", num(1000.0 * sum("knock_events") / sum("burns").max(1.0))),
                ("misfires_per_1000", num(1000.0 * sum("misfires") / sum("burns").max(1.0))),
                ("pressure_pulled", num(lost)),
                ("survived_pressure_loss", num(sum("survived_loss"))),
            ]),
        ));
    }
    obj(&[("simulated", "true".into()), ("what", esc("One ability switched off at a time, same Level 2 development engines")), ("command", esc(command)), ("variants", obj(&out))])
}
