//! The sealed run. Once.
//!
//! `sealed` checks the seed against the hash recorded in the repo's opening commit, refuses if the
//! run has been done before, and writes the seed next to the results so that anyone can repeat it.
//! `rehearse` runs the same code on a made-up seed and prints only that it worked, so that nothing
//! can be learned or tuned from it.

use crate::run::{run_with, Script};
use coldread_ecu::Features;
use coldread_rig::json::{esc, get_num, get_str, num, obj};
use engines_sealed::sealed_engine;
use std::fs;
use std::path::Path;
use std::sync::OnceLock;

static SEED: OnceLock<String> = OnceLock::new();

pub fn job(i: u64) -> String {
    let s = sealed_engine(SEED.get().expect("seed set"), i);
    let trap = format!("{:?}", s.trap);
    let boosted = s.spec.turbo.is_some();
    let (starter, cr) = (s.spec.starter_series, s.spec.cr);
    let r = run_with(s.spec, i, Script::default(), Features::ALL);
    format!("{{\"trap\":{},\"turbo\":{},\"series_starter\":{},\"cr\":{},{}", esc(&trap), boosted, starter, num(cr), &r.json()[1..])
}

/// Set the made-up seed for a rehearsal.
pub fn rehearse() {
    SEED.set("rehearsal, not the seed".into()).unwrap();
}

/// Open the sealed set. Explains itself and exits if it may not.
pub fn open(out: &Path) {
    let dir = out.join("sealed");
    let marker = dir.join("OPENED");
    if marker.exists() {
        // An interrupted run may be resumed; a finished one may not be repeated.
        if dir.join("sealed.json").exists() {
            eprintln!("the sealed set has been opened and run already: {}", marker.display());
            std::process::exit(1);
        }
        println!("resuming the interrupted sealed run");
    }
    let seed = fs::read_to_string(".sealed/seed.txt").unwrap_or_else(|_| {
        eprintln!("no sealed seed on this machine");
        std::process::exit(1);
    });
    let seed = seed.trim().to_string();
    fs::create_dir_all(&dir).unwrap();
    fs::write(&marker, format!("Opened for the one sealed run.\nseed {seed}\n")).unwrap();
    SEED.set(seed).unwrap();
}

/// How the traps were met, on top of the shared summary.
pub fn traps(lines: &[String]) -> String {
    let mut rows = Vec::new();
    for t in ["None", "SmartCoil", "LowResistanceInjector", "NoPressureSensor", "DeadInjector", "ExtraTooth", "NoGap"] {
        let ls: Vec<&String> = lines.iter().filter(|l| get_str(l, "trap").as_deref() == Some(t)).collect();
        let c = |v: &str| num(ls.iter().filter(|l| get_str(l, "outcome").as_deref() == Some(v)).count() as f64);
        let burned = ls.iter().filter(|l| get_num(l, "burns").unwrap_or(0.0) > 0.0).count();
        rows.push((t, obj(&[("engines", num(ls.len() as f64)), ("correct", c("correct")), ("wrong", c("wrong")), ("refused", c("refused")), ("unfinished", c("unfinished")), ("burned_fuel", num(burned as f64))])));
    }
    obj(&rows)
}
