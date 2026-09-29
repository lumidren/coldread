//! Every number in the README comes from a command in this program.
//!
//!   coldread-bench level1   [--n 40]  [--threads 4] [--out docs/results]
//!   coldread-bench level2   [--n 120]
//!   coldread-bench identify [--n 240]
//!
//! Each command writes one JSON line per engine as it finishes (so a long job can be
//! stopped and resumed: finished engines are not run again), then a summary file.
//! All engines are simulated. The sealed set is not reachable from these commands.

mod ablate;
mod compare;
mod doctor;
mod loss;
mod run;
mod sealed;
mod stats;

use coldread_ecu::Phase;
use coldread_rig::json::{esc, get_bool, get_num, get_str, num, obj};
use coldread_rig::{judge, Rig};
use engines_dev::{dev_engine, Level, Options};
use run::{run, Script};
use stats::{quantiles, wilson};
use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

struct Args {
    cmd: String,
    n: Option<usize>,
    threads: usize,
    out: PathBuf,
}

fn args() -> Args {
    let a: Vec<String> = std::env::args().collect();
    let get = |k: &str| a.iter().position(|x| x == k).and_then(|i| a.get(i + 1)).cloned();
    Args {
        cmd: a.get(1).cloned().unwrap_or_default(),
        n: get("--n").and_then(|v| v.parse().ok()),
        threads: get("--threads").and_then(|v| v.parse().ok()).unwrap_or(4).clamp(1, 4),
        out: PathBuf::from(get("--out").unwrap_or_else(|| "docs/results".into())),
    }
}

/// Run `jobs` on a few threads. `key` names a job; a job whose key is already in the
/// part file is skipped. Returns every line, old and new, in key order.
fn pool<J: Send + 'static>(name: &str, out: &Path, threads: usize, jobs: Vec<(String, J)>, work: fn(J) -> String) -> Vec<String> {
    fs::create_dir_all(out).unwrap();
    let part = out.join(format!("{name}.jsonl.part"));
    let done_file = out.join(format!("{name}.jsonl"));
    let mut have: BTreeMap<String, String> = BTreeMap::new();
    if let Ok(text) = fs::read_to_string(&part) {
        for line in text.lines() {
            if let Some(k) = get_str(line, "key") {
                have.insert(k, line.to_string());
            }
        }
    }
    let total = jobs.len();
    let todo: Vec<(String, J)> = jobs.into_iter().filter(|(k, _)| !have.contains_key(k)).collect();
    println!("{name}: {} to run, {} already done", todo.len(), total - todo.len());
    let queue = Arc::new(Mutex::new(todo));
    let results = Arc::new(Mutex::new(have));
    let file = Arc::new(Mutex::new(fs::OpenOptions::new().create(true).append(true).open(&part).unwrap()));
    let mut handles = Vec::new();
    for _ in 0..threads {
        let (queue, results, file) = (Arc::clone(&queue), Arc::clone(&results), Arc::clone(&file));
        handles.push(std::thread::spawn(move || loop {
            let job = queue.lock().unwrap().pop();
            let Some((key, j)) = job else { break };
            let body = work(j);
            let line = format!("{{\"key\":{},{}", esc(&key), &body[1..]);
            {
                let mut f = file.lock().unwrap();
                writeln!(f, "{line}").unwrap();
                f.flush().unwrap();
            }
            let mut r = results.lock().unwrap();
            r.insert(key, line);
            if r.len() % 10 == 0 {
                println!("  {} done", r.len());
            }
        }));
    }
    for h in handles {
        h.join().unwrap();
    }
    let lines: Vec<String> = results.lock().unwrap().values().cloned().collect();
    fs::write(&done_file, lines.join("\n") + "\n").unwrap();
    let _ = fs::remove_file(&part);
    lines
}

/// Engines 0 to n-1, or the ones named in CR_SEEDS=0,3,7.
fn seeds(n: usize) -> Vec<(String, u64)> {
    let list: Vec<u64> = match std::env::var("CR_SEEDS") {
        Ok(v) => v.split(',').filter_map(|x| x.parse().ok()).collect(),
        Err(_) => (0..n as u64).collect(),
    };
    list.into_iter().map(|s| (format!("{s:05}"), s)).collect()
}

fn f(line: &str, key: &str) -> Option<f64> {
    get_num(line, key)
}

/// Summary shared by the start-and-drive commands.
fn summarise(lines: &[String], command: &str, what: &str) -> String {
    let n = lines.len();
    let count = |pred: &dyn Fn(&str) -> bool| lines.iter().filter(|l| pred(l)).count();
    let outcome = |name: &str| count(&|l: &str| get_str(l, "outcome").as_deref() == Some(name));
    let (correct, wrong, refused, unfinished) = (outcome("correct"), outcome("wrong"), outcome("refused"), outcome("unfinished"));
    let sum = |key: &str| lines.iter().filter_map(|l| f(l, key)).sum::<f64>();
    let vals = |key: &str, pred: &dyn Fn(&str) -> bool| -> Vec<f64> { lines.iter().filter(|l| pred(l)).filter_map(|l| f(l, key)).filter(|x| x.is_finite()).collect() };
    let any = |_: &str| true;
    let cold = |l: &str| f(l, "start_c").map_or(false, |c| c < 50.0);
    let warm = |l: &str| f(l, "start_c").map_or(false, |c| c >= 50.0);
    let started = count(&|l: &str| f(l, "crank_to_running").is_some());
    let q = |v: Vec<f64>| {
        let (lo, med, hi) = quantiles(v.clone());
        obj(&[("n", num(v.len() as f64)), ("p10", num(lo)), ("median", num(med)), ("p90", num(hi))])
    };
    let prop = |k: usize, of: usize| {
        let (lo, hi) = wilson(k, of);
        obj(&[("count", num(k as f64)), ("of", num(of as f64)), ("share", num(if of > 0 { k as f64 / of as f64 } else { f64::NAN })), ("ci95_lo", num(lo)), ("ci95_hi", num(hi))])
    };
    let (wc, ww, wu) = (sum("wires_correct") as usize, sum("wires_wrong") as usize, sum("wires_unknown") as usize);
    let burns = sum("burns");
    let decisions = sum("decisions");
    let idle_err: Vec<f64> = lines.iter().filter_map(|l| Some((f(l, "idle_rpm")?, f(l, "idle_target")?))).filter(|x| x.0.is_finite()).map(|(r, t)| (r - t).abs()).collect();
    let within = count(&|l: &str| get_bool(l, "tdc_within") == Some(true));
    let with_tdc = count(&|l: &str| f(l, "tdc_worst").map_or(false, |e| e != 0.0));
    let use_share: Vec<f64> = lines.iter().filter_map(|l| Some(f(l, "max_cycles")? / f(l, "budget")?)).filter(|x| x.is_finite()).collect();
    let wrong_list: Vec<String> = lines
        .iter()
        .filter(|l| get_str(l, "outcome").as_deref() == Some("wrong"))
        .map(|l| obj(&[("label", esc(&get_str(l, "label").unwrap_or_default())), ("seed", num(f(l, "seed").unwrap_or(-1.0)))]))
        .collect();
    let mut refusals: BTreeMap<String, usize> = BTreeMap::new();
    for l in lines.iter().filter(|l| get_str(l, "outcome").as_deref() == Some("refused")) {
        *refusals.entry(get_str(l, "refusal").unwrap_or_default()).or_default() += 1;
    }
    let refusal_json = format!("{{{}}}", refusals.iter().map(|(k, v)| format!("{}:{}", esc(k), v)).collect::<Vec<_>>().join(","));
    obj(&[
        ("simulated", "true".into()),
        ("what", esc(what)),
        ("command", esc(command)),
        ("engines", num(n as f64)),
        ("identified_correct", prop(correct, n)),
        ("identified_wrong", prop(wrong, n)),
        ("refused", prop(refused, n)),
        ("unfinished", prop(unfinished, n)),
        ("wrong_but_confident", format!("[{}]", wrong_list.join(","))),
        ("refusal_reasons", refusal_json),
        ("started", prop(started, n)),
        ("wires_correct", prop(wc, wc + ww + wu)),
        ("wires_wrong", prop(ww, wc + ww + wu)),
        ("wires_unknown", prop(wu, wc + ww + wu)),
        ("crank_to_first_burn_s", q(vals("crank_to_first_burn", &any))),
        ("crank_to_running_cold_s", q(vals("crank_to_running", &cold))),
        ("crank_to_running_warm_s", q(vals("crank_to_running", &warm))),
        ("key_to_confirmed_s", q(vals("key_to_confirmed", &any))),
        ("key_to_futures_s", q(vals("key_to_futures", &any))),
        ("tdc_abs_error_deg", q(lines.iter().filter_map(|l| f(l, "tdc_worst")).filter(|x| *x != 0.0).map(f64::abs).collect())),
        ("tdc_inside_own_claim", prop(within, with_tdc)),
        ("idle_abs_error_rpm", q(idle_err)),
        ("idle_rpm_sd", q(vals("idle_rpm_sd", &any))),
        ("air_wot_ratio", q(vals("air_wot_ratio", &any))),
        ("mbt_windows_used", num(sum("mbt_windows"))),
        ("mbt_windows_dropped", num(sum("mbt_dropped"))),
        ("crank_attempts", q(vals("crank_attempts", &any))),
        ("idle_lambda", q(vals("idle_lambda", &any))),
        ("part_lambda", q(vals("part_lambda", &any))),
        ("wot_lambda", q(vals("wot_lambda", &any))),
        ("wot_adv_deg", q(vals("wot_adv", &any))),
        ("burns", num(burns)),
        ("misfires", num(sum("misfires"))),
        ("misfires_per_1000_burns", num(if burns > 0.0 { 1000.0 * sum("misfires") / burns } else { f64::NAN })),
        ("knock_events", num(sum("knock_events"))),
        ("knock_per_1000_burns", num(if burns > 0.0 { 1000.0 * sum("knock_events") / burns } else { f64::NAN })),
        ("knock_heavy", num(sum("knock_heavy"))),
        ("backfires", num(sum("backfires"))),
        ("early_fires", num(sum("early_fires"))),
        ("reversals", num(sum("reversals"))),
        ("kickbacks", num(sum("kickbacks"))),
        ("overrev_ticks", num(sum("overrev_ticks"))),
        ("coil_over_ticks", num(sum("coil_over_ticks"))),
        ("probe_sparks", num(sum("probe_sparks"))),
        ("decisions", num(decisions)),
        ("missed_deadlines", num(sum("missed"))),
        ("truncated_share", num(if decisions > 0.0 { sum("truncated") / decisions } else { f64::NAN })),
        ("budget_use_max", q(use_share)),
        ("model_rejects", num(sum("model_rejects"))),
        ("safety_cuts", num(sum("safety_cuts"))),
        ("engine_seconds", num(sum("engine_s"))),
        ("m360", {
            // Which method could tell the two turns apart, among engines that got as far as needing to.
            let reached = |l: &str| get_bool(l, "m360_spark") == Some(true);
            let sym = |l: &str| get_bool(l, "symmetric_true") == Some(true);
            let cnt = |key: &str, want_sym: bool| count(&|l: &str| reached(l) && sym(l) == want_sym && get_bool(l, key) == Some(true));
            let tot = |want_sym: bool| count(&|l: &str| reached(l) && sym(l) == want_sym);
            let side = |want_sym: bool| {
                obj(&[
                    ("engines", num(tot(want_sym) as f64)),
                    ("crank_rhythm", num(cnt("m360_crank", want_sym) as f64)),
                    ("cam", num(cnt("m360_cam", want_sym) as f64)),
                    ("map_pulses", num(cnt("m360_map", want_sym) as f64)),
                    ("spark_gap", num(cnt("m360_spark", want_sym) as f64)),
                    ("test_fire", num(cnt("m360_fire", want_sym) as f64)),
                ])
            };
            obj(&[("symmetric", side(true)), ("asymmetric", side(false))])
        }),
    ])
}

fn start_job(j: (u64, Level, f64, bool)) -> String {
    let (seed, level, start_c, drive) = j;
    let spec = dev_engine(seed, Options { level, start_c });
    run(spec, seed, Script { drive, ..Script::default() }).json()
}

fn level(a: &Args, name: &str, level: Level, default_n: usize, what: &str) {
    let n = a.n.unwrap_or(default_n);
    let mut jobs = Vec::new();
    for seed in 0..n as u64 {
        // Half start cold (20 C), half warm (85 C).
        let start_c = if seed % 2 == 0 { 20.0 } else { 85.0 };
        jobs.push((format!("{seed:05}"), (seed, level, start_c, true)));
    }
    let lines = pool(name, &a.out, a.threads, jobs, start_job);
    let cmd = format!("cargo run --offline --release -p coldread-bench -- {name} --n {n}");
    let summary = summarise(&lines, &cmd, what);
    fs::write(a.out.join(format!("{name}.json")), summary + "\n").unwrap();
    println!("wrote {}", a.out.join(format!("{name}.json")).display());
}

/// How well is top dead centre read from the compression rhythm? Wake each development
/// engine only as far as the end of step 2 and compare with the truth.
fn identify_job(seed: u64) -> String {
    let spec = dev_engine(seed, Options { level: Level::Two, start_c: if seed % 2 == 0 { 20.0 } else { 85.0 } });
    let label = spec.label.clone();
    let (n_cyl, slots, missing, sym) = (spec.n_cyl, spec.wheel_slots, spec.wheel_missing, spec.symmetric_360());
    let min_gap = spec.firing_intervals().into_iter().fold(720.0f64, f64::min);
    let mut rig = Rig::new(spec, seed);
    let mut crank_s = None;
    loop {
        rig.tick();
        let t = rig.time_s();
        if crank_s.is_none() {
            crank_s = rig.crank_started_us.map(|u| u as f64 * 1.0e-6);
        }
        if rig.ecu.n_cyl > 0 || rig.ecu.phase == Phase::Refused || t > 20.0 {
            break;
        }
    }
    let v = judge(&rig);
    let e = &rig.ecu;
    let worst = v.tdc_err.iter().fold(0.0f64, |a, b| if b.abs() > a.abs() { *b } else { a });
    let mean = if v.tdc_err.is_empty() { f64::NAN } else { v.tdc_err.iter().sum::<f64>() / v.tdc_err.len() as f64 };
    let found = e.found;
    obj(&[
        ("seed", num(seed as f64)),
        ("label", esc(&label)),
        ("n_cyl", num(n_cyl as f64)),
        ("wheel", esc(&format!("{slots}-{missing}"))),
        ("pitch_deg", num(360.0 / slots as f64)),
        ("min_gap_deg", num(min_gap)),
        ("symmetric", sym.to_string()),
        ("refusal", esc(&format!("{:?}", e.refusal))),
        ("found_cyl", num(e.n_cyl as f64)),
        ("count_ok", (e.n_cyl == n_cyl).to_string()),
        ("wheel_ok", v.wheel_ok.to_string()),
        ("symmetric_seen", e.symmetric.to_string()),
        ("tdc_worst", num(worst)),
        ("tdc_mean", num(mean)),
        ("tdc_sigma", num(e.sigma_tdc as f64)),
        ("cr_true", num(rig.engine.spec().cr)),
        ("cr_eff", num(found.map_or(f64::NAN, |f| f.cr_eff as f64))),
        ("fit", num(found.map_or(f64::NAN, |f| f.fit as f64))),
        ("by_voltage", found.map_or(false, |f| f.by_voltage).to_string()),
        ("crank_s", num(rig.time_s() - crank_s.unwrap_or(0.0))),
    ])
}

fn identify(a: &Args) {
    let n = a.n.unwrap_or(240);
    let jobs = seeds(n);
    let lines = pool("identify", &a.out, a.threads, jobs, identify_job);
    // Group by cylinder count.
    let mut by: BTreeMap<u32, Vec<&String>> = BTreeMap::new();
    for l in &lines {
        by.entry(f(l, "n_cyl").unwrap_or(0.0) as u32).or_default().push(l);
    }
    let group = |ls: &[&String]| {
        let ok: Vec<&&String> = ls.iter().filter(|l| f(l, "found_cyl").unwrap_or(0.0) > 0.0).collect();
        let errs: Vec<f64> = ok.iter().filter_map(|l| f(l, "tdc_worst")).collect();
        let abs: Vec<f64> = errs.iter().map(|x| x.abs()).collect();
        let (lo, med, hi) = quantiles(abs.clone());
        let mean = if errs.is_empty() { f64::NAN } else { errs.iter().sum::<f64>() / errs.len() as f64 };
        let rms = if errs.is_empty() { f64::NAN } else { (errs.iter().map(|x| x * x).sum::<f64>() / errs.len() as f64).sqrt() };
        let max = abs.iter().cloned().fold(0.0, f64::max);
        let inside = ok.iter().filter(|l| f(l, "tdc_worst").unwrap_or(0.0).abs() <= 3.0 * f(l, "tdc_sigma").unwrap_or(0.0)).count();
        let count_ok = ok.iter().filter(|l| get_bool(l, "count_ok") == Some(true)).count();
        let sigma = if ok.is_empty() { f64::NAN } else { ok.iter().filter_map(|l| f(l, "tdc_sigma")).sum::<f64>() / ok.len() as f64 };
        let crank: Vec<f64> = ok.iter().filter_map(|l| f(l, "crank_s")).collect();
        let (_, crank_med, _) = quantiles(crank);
        let cr_err: Vec<f64> = ok.iter().filter_map(|l| Some((f(l, "cr_eff")? - f(l, "cr_true")?).abs())).collect();
        let (_, cr_med, cr_p90) = quantiles(cr_err);
        let sym_right = ok.iter().filter(|l| get_bool(l, "symmetric") == get_bool(l, "symmetric_seen")).count();
        obj(&[
            ("engines", num(ls.len() as f64)),
            ("read", num(ok.len() as f64)),
            ("refused", num((ls.len() - ok.len()) as f64)),
            ("count_right", num(count_ok as f64)),
            ("signed_mean_deg", num(mean)),
            ("rms_deg", num(rms)),
            ("abs_p10_deg", num(lo)),
            ("abs_median_deg", num(med)),
            ("abs_p90_deg", num(hi)),
            ("abs_max_deg", num(max)),
            ("claimed_sigma_deg", num(sigma)),
            ("inside_three_sigma", num(inside as f64)),
            ("crank_seconds_median", num(crank_med)),
            ("cr_abs_error_median", num(cr_med)),
            ("cr_abs_error_p90", num(cr_p90)),
            ("symmetry_right", num(sym_right as f64)),
        ])
    };
    let groups = format!("{{{}}}", by.iter().map(|(k, v)| format!("\"{k}\":{}", group(v))).collect::<Vec<_>>().join(","));
    let all: Vec<&String> = lines.iter().collect();
    let mut reasons: BTreeMap<String, usize> = BTreeMap::new();
    for l in &lines {
        let r = get_str(l, "refusal").unwrap_or_default();
        if r != "None" {
            *reasons.entry(r).or_default() += 1;
        }
    }
    let summary = obj(&[
        ("simulated", "true".into()),
        ("what", esc("Top dead centre and cylinder count read from the compression rhythm while cranking, development engines, levels one to two")),
        ("command", esc(&format!("cargo run --offline --release -p coldread-bench -- identify --n {n}"))),
        ("all", group(&all)),
        ("by_cylinders", groups),
        ("refusal_reasons", format!("{{{}}}", reasons.iter().map(|(k, v)| format!("{}:{}", esc(k), v)).collect::<Vec<_>>().join(","))),
    ]);
    fs::write(a.out.join("identify.json"), summary + "\n").unwrap();
    println!("wrote {}", a.out.join("identify.json").display());
}

/// The budget table, worked out from the constants in the ECU and from real planner calls.
fn budget(a: &Args) {
    use coldread_ecu::futures::{Futures, Goal, CLOCK_HZ, SAFETY};
    use coldread_ecu::model::{self, Action, Model, State};
    let row = |n_cyl: usize, rpm: f32| {
        let b = Futures::budget_for(n_cyl, rpm);
        // One real planning call on a model with plausible numbers, to count what fits.
        let mut m = Model::new(n_cyl, 14.7, 4.3);
        m.air.w = [100.0, 0.0, -30.0, 0.0];
        m.thr.w = [300.0, 8000.0, 90_000.0];
        m.kappa = 0.004;
        m.tq.w = [220.0, 1500.0, 500.0];
        m.knock.w = [-6.0, 4.0, 4.0, -0.6];
        let mut f = Futures::new(b);
        let g = Goal {
            idle: true,
            e_target: 5000.0,
            air_target: 0.0,
            lambda_base: 1.0,
            lambda_options: 1,
            e_max: 0.5 * 680.0 * 680.0,
            p_knock_max: 0.05,
            adv_cap: 40.0,
            adv_floor: -10.0,
            reserve: 5.0,
            throttle_step: 0.004,
            horizon: (2 * n_cyl).clamp(4, 12) as u8,
        };
        let d = f.plan(&m, &State { e: 5000.0, v: 1.6 }, &Action { throttle: 0.05, adv: 10.0, lambda: 1.0 }, &g);
        obj(&[
            ("cylinders", num(n_cyl as f64)),
            ("rpm", num(rpm as f64)),
            ("interval_ms", num(120_000.0 / (n_cyl as f64 * rpm as f64))),
            ("budget_cycles", num(b as f64)),
            ("steps_that_fit", num((b / model::STEP_CYCLES) as f64)),
            ("horizon", num(d.horizon as f64)),
            ("futures_evaluated", num(d.n_eval as f64)),
            ("cycles_used", num(d.cycles_used as f64)),
            ("truncated", d.truncated.to_string()),
        ])
    };
    let sum = model::STEP_ADD_MUL * model::CYCLES_ADD_MUL + model::STEP_DIV * model::CYCLES_DIV + model::STEP_SQRT * model::CYCLES_SQRT + model::STEP_ERF * model::CYCLES_ERF;
    let out = obj(&[
        ("simulated", "true".into()),
        ("what", esc("The fixed operation budget of the futures engine, from the constants in the ECU")),
        ("command", esc("cargo run --offline --release -p coldread-bench -- budget")),
        ("clock_mhz", num(CLOCK_HZ as f64 / 1.0e6)),
        ("safety", num(SAFETY as f64)),
        ("add_mul_ops", num(model::STEP_ADD_MUL as f64)),
        ("add_mul_cycles", num(model::CYCLES_ADD_MUL as f64)),
        ("div_ops", num(model::STEP_DIV as f64)),
        ("div_cycles", num(model::CYCLES_DIV as f64)),
        ("sqrt_ops", num(model::STEP_SQRT as f64)),
        ("sqrt_cycles", num(model::CYCLES_SQRT as f64)),
        ("erf_ops", num(model::STEP_ERF as f64)),
        ("erf_cycles", num(model::CYCLES_ERF as f64)),
        ("sum_cycles", num(sum as f64)),
        ("overhead", num(model::STEP_OVERHEAD as f64)),
        ("step_cycles", num(model::STEP_CYCLES as f64)),
        ("c1", row(1, 6500.0)),
        ("c4", row(4, 6500.0)),
        ("c8", row(8, 6500.0)),
        ("c8_fast", row(8, 8000.0)),
    ]);
    fs::create_dir_all(&a.out).unwrap();
    fs::write(a.out.join("budget.json"), out + "\n").unwrap();
    println!("wrote {}", a.out.join("budget.json").display());
}

fn main() {
    let a = args();
    match a.cmd.as_str() {
        "one" => {
            // One Level 2 engine, for a look inside: CR_TRACE=30,50,0.1 coldread-bench one --n 10
            let seed = a.n.unwrap_or(0) as u64;
            println!("{}", start_job((seed, Level::Two, if seed % 2 == 0 { 20.0 } else { 85.0 }, true)));
        }
        "budget" => budget(&a),
        "level3" => level(&a, "level3", Level::Three, 120, "Level 3: as Level 2, with four in ten engines turbocharged. Development engines."),
        "ablate" => {
            let n = a.n.unwrap_or(32);
            let lines = pool("ablate", &a.out, a.threads, ablate::jobs(n), ablate::job);
            let cmd = format!("cargo run --offline --release -p coldread-bench -- ablate --n {n}");
            fs::write(a.out.join("ablate.json"), ablate::summary(&lines, &cmd) + "\n").unwrap();
            println!("wrote {}", a.out.join("ablate.json").display());
        }
        "rehearse" => {
            sealed::rehearse();
            let lines = pool("rehearsal", &std::env::temp_dir().join("coldread-rehearsal"), a.threads, seeds(a.n.unwrap_or(4)), sealed::job);
            let _ = (summarise(&lines, "", ""), sealed::traps(&lines));
            println!("rehearsal: {} engines ran and were summarised; results are not shown on purpose", lines.len());
        }
        "sealed" => {
            let n = a.n.unwrap_or(1200).max(1000);
            sealed::open(&a.out);
            let dir = a.out.join("sealed");
            let lines = pool("sealed", &dir, a.threads, (0..n as u64).map(|s| (format!("{s:05}"), s)).collect(), sealed::job);
            let cmd = format!("cargo run --offline --release -p coldread-bench -- sealed --n {n}");
            let s = summarise(&lines, &cmd, "The sealed engines: another generator, opened once, never tuned on.");
            let untrapped: Vec<String> = lines.iter().filter(|l| get_str(l, "trap").as_deref() == Some("None")).cloned().collect();
            let u = summarise(&untrapped, &cmd, "Sealed engines with nothing wrong with them.");
            fs::write(dir.join("sealed.json"), format!("{{\"traps\":{},\"sound\":{u},{}\n", sealed::traps(&lines), &s[1..])).unwrap();
            println!("wrote {}", dir.join("sealed.json").display());
        }
        "compare" => {
            let n = a.n.unwrap_or(32);
            let lines = pool("compare", &a.out, a.threads, seeds(n), compare::job);
            let cmd = format!("cargo run --offline --release -p coldread-bench -- compare --n {n}");
            fs::write(a.out.join("compare.json"), compare::summary(&lines, &cmd) + "\n").unwrap();
            println!("wrote {}", a.out.join("compare.json").display());
        }
        "doctor" => {
            let n = a.n.unwrap_or(48);
            let jobs = seeds(n);
            let lines = pool("doctor", &a.out, a.threads, jobs, doctor::job);
            let cmd = format!("cargo run --offline --release -p coldread-bench -- doctor --n {n}");
            fs::write(a.out.join("doctor.json"), doctor::summary(&lines, &cmd) + "\n").unwrap();
            println!("wrote {}", a.out.join("doctor.json").display());
        }
        "loss" => {
            let n = a.n.unwrap_or(48);
            let jobs = seeds(n);
            let lines = pool("loss", &a.out, a.threads, jobs, loss::job);
            let cmd = format!("cargo run --offline --release -p coldread-bench -- loss --n {n}");
            fs::write(a.out.join("loss.json"), loss::summary(&lines, &cmd) + "\n").unwrap();
            println!("wrote {}", a.out.join("loss.json").display());
        }
        "level1" => level(&a, "level1", Level::One, 40, "Level 1: four cylinders, port injection, naturally aspirated, correct wiring. Development engines."),
        "level2" => level(&a, "level2", Level::Two, 120, "Level 2: 1 to 8 cylinders, odd firing, shuffled wires. Development engines."),
        "identify" => identify(&a),
        _ => {
            eprintln!("usage: coldread-bench level1|level2|level3|compare|ablate|rehearse|sealed|identify|budget|loss|doctor|one [--n N] [--threads 4] [--out docs/results]");
            std::process::exit(2);
        }
    }
}
