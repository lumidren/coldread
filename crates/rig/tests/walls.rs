//! The walls, enforced.
//!
//! 1. The ECU and the safety core cannot see the hidden engine: their crates depend on
//!    nothing but the pin definitions (and `libm`). Nothing engine-side is reachable from them.
//! 2. No fuel table, spark table or engine preset exists in the ECU. Its source holds no long
//!    list of numbers, no embedded file, no layout name, and it is given exactly four numbers.
//! 3. The ECU and the safety core are `no_std` with no heap: the same source is meant for the chips.

use std::fs;
use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..")
}

/// `[dependencies]` names of a crate manifest (dev-dependencies are not allowed either).
fn deps(manifest: &Path) -> Vec<String> {
    let text = fs::read_to_string(manifest).unwrap();
    let mut out = Vec::new();
    let mut in_deps = false;
    for line in text.lines() {
        let l = line.trim();
        if l.starts_with('[') {
            in_deps = l == "[dependencies]" || l == "[dev-dependencies]" || l == "[build-dependencies]" || l.starts_with("[target.");
            continue;
        }
        if in_deps && !l.is_empty() && !l.starts_with('#') {
            out.push(l.split(|c: char| c == '=' || c.is_whitespace()).next().unwrap().to_string());
        }
    }
    out
}

fn sources(dir: &Path) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for e in fs::read_dir(dir).unwrap() {
        let p = e.unwrap().path();
        if p.extension().map_or(false, |x| x == "rs") {
            out.push((p.file_name().unwrap().to_string_lossy().to_string(), fs::read_to_string(&p).unwrap()));
        }
    }
    assert!(!out.is_empty());
    out
}

/// Source with comments and the trailing test module removed.
fn code_only(src: &str) -> String {
    let body = match src.find("#[cfg(test)]") {
        Some(i) => &src[..i],
        None => src,
    };
    let mut out = String::new();
    for line in body.lines() {
        let l = match line.find("//") {
            Some(i) => &line[..i],
            None => line,
        };
        out.push_str(l);
        out.push('\n');
    }
    out
}

#[test]
fn the_ecu_and_the_safety_core_cannot_reach_the_engine() {
    let r = root();
    let ecu = deps(&r.join("crates/ecu/Cargo.toml"));
    let mut ecu_sorted = ecu.clone();
    ecu_sorted.sort();
    assert_eq!(ecu_sorted, vec!["coldread-wire".to_string(), "libm".to_string()], "the ECU may depend on the pins and libm only");
    let safety = deps(&r.join("crates/safety/Cargo.toml"));
    assert_eq!(safety, vec!["coldread-wire".to_string()], "the safety core may depend on the pins only");
    let wire = deps(&r.join("crates/wire/Cargo.toml"));
    assert!(wire.is_empty(), "the pin definitions depend on nothing: {wire:?}");
    // And the engine does not depend on the ECU either: there is no shared model code.
    let engine = deps(&r.join("crates/hidden-engine/Cargo.toml"));
    assert_eq!(engine, vec!["coldread-wire".to_string()]);
    // No engine words in the pin definitions: if the wire types learn what a cylinder is, the wall is gone.
    let wire_src = code_only(&fs::read_to_string(r.join("crates/wire/src/lib.rs")).unwrap()).to_lowercase();
    for word in ["cylinder", "piston", "stroke", "lambda_true", "truth", "torque", "fuel_", "enginespec"] {
        assert!(!wire_src.contains(word), "the pin definitions mention '{word}'");
    }
}

#[test]
fn the_ecu_holds_no_table_and_no_preset() {
    let r = root();
    let layouts = ["inline4", "inline5", "inline6", "v6odd", "twin360", "twin180", "vtwin90", "vtwin45", "crossplane4", "\"v8\"", "\"single\"", "\"triple\""];
    let banned = ["ve_table", "fuel_table", "spark_table", "ign_table", "fuel_map", "spark_map", "ign_map", "lookup", "preset", "engine_db", "calibration_file", "include_str!", "include_bytes!", "include!(", "std::fs", "File::open", "enginespec", "hidden_engine", "hidden-engine"];
    for (name, src) in sources(&r.join("crates/ecu/src")).into_iter().chain(sources(&r.join("crates/safety/src"))) {
        let code = code_only(&src);
        let lower = code.to_lowercase();
        for b in banned.iter().chain(layouts.iter()) {
            assert!(!lower.contains(&b.to_lowercase()), "{name} contains '{b}'");
        }
        // No long list of numbers. A table needs many; the longest list the ECU has is the
        // search schedule of the top-dead-centre fit (four steps of four numbers).
        let bytes: Vec<char> = code.chars().collect();
        let mut depth = 0i32;
        let mut count = 0usize;
        let mut worst = 0usize;
        let mut i = 0;
        while i < bytes.len() {
            let c = bytes[i];
            if c == '[' {
                if depth == 0 {
                    count = 0;
                }
                depth += 1;
            } else if c == ']' {
                depth -= 1;
                if depth == 0 {
                    worst = worst.max(count);
                }
                if depth < 0 {
                    depth = 0;
                }
            } else if depth > 0 && (c.is_ascii_digit()) {
                // One numeric literal: skip to its end, and count it if it is a value (not a type like f32 or a name).
                let prev = if i > 0 { bytes[i - 1] } else { ' ' };
                let mut j = i;
                while j < bytes.len() && (bytes[j].is_ascii_alphanumeric() || bytes[j] == '.' || bytes[j] == '_') {
                    j += 1;
                }
                if !(prev.is_ascii_alphabetic() || prev == '_') {
                    count += 1;
                }
                i = j;
                continue;
            } else if depth > 0 && c == ';' {
                // `[0.0; N]` is a repeat, not a list.
                count = count.saturating_sub(1);
            }
            i += 1;
        }
        assert!(worst <= 16, "{name} holds a list of {worst} numbers: that is a table");
    }
}

#[test]
fn the_ecu_is_told_exactly_four_things() {
    let src = fs::read_to_string(root().join("crates/ecu/src/told.rs")).unwrap();
    let start = src.find("pub struct Told {").expect("Told struct");
    let body = &src[start..start + src[start..].find('}').unwrap()];
    let fields: Vec<&str> = body.lines().map(|l| l.trim()).filter(|l| l.starts_with("pub ") && l.contains(':')).collect();
    // Fuel type is two numbers (stoichiometric ratio and heating value), then the rev ceiling and the injector flow.
    assert_eq!(fields.len(), 4, "Told must have exactly these four fields: {fields:?}");
    let ecu = fs::read_to_string(root().join("crates/ecu/src/ecu.rs")).unwrap();
    assert!(ecu.contains("pub fn new(told: Told) -> Ecu"), "the ECU must be built from Told and nothing else");
}

#[test]
fn the_ecu_and_the_safety_core_are_no_std_and_safe() {
    let r = root();
    for krate in ["ecu", "safety", "wire"] {
        let lib = fs::read_to_string(r.join(format!("crates/{krate}/src/lib.rs"))).unwrap();
        assert!(lib.contains("no_std"), "{krate} must be no_std");
        assert!(lib.contains("#![forbid(unsafe_code)]"), "{krate} must forbid unsafe code");
        for (name, src) in sources(&r.join(format!("crates/{krate}/src"))) {
            let code = code_only(&src);
            for b in ["Vec<", "String", "Box<", "HashMap", "vec![", "format!(", "println!", "std::"] {
                assert!(!code.contains(b), "{krate}/{name} uses '{b}', which needs a heap or std");
            }
        }
    }
}

#[test]
fn nothing_true_about_the_engine_reaches_the_ecu_through_the_rig() {
    // The rig is the only place both sides meet. The ECU's `step` takes one argument, a pin frame.
    let rig = fs::read_to_string(root().join("crates/rig/src/lib.rs")).unwrap();
    assert!(rig.contains("self.ecu.step(&self.last_in)"), "the ECU must be stepped with the pin frame only");
    assert_eq!(rig.matches("self.ecu.step(").count(), 1);
    let ecu = fs::read_to_string(root().join("crates/ecu/src/ecu.rs")).unwrap();
    assert!(ecu.contains("pub fn step(&mut self, inp: &EcuIn) -> EcuOut"));
    // The judge reads the truth, so the ECU crate must never be handed a Verdict or a Truth.
    for word in ["Verdict", "Truth", "judge"] {
        assert!(!code_only(&ecu).contains(word), "ecu.rs mentions '{word}'");
    }
}

#[test]
fn only_the_sealed_run_can_reach_the_sealed_engines() {
    let r = root();
    for krate in ["wire", "ecu", "safety", "hidden-engine", "engines-dev", "rig", "app", "link"] {
        assert!(!deps(&r.join(format!("crates/{krate}/Cargo.toml"))).contains(&"engines-sealed".to_string()), "{krate} can see the sealed engines");
    }
    for (name, src) in sources(&r.join("crates/bench/src")) {
        assert!(name == "sealed.rs" || !src.contains("engines_sealed"), "{name} uses the sealed generator");
    }
    // The firmware program for COLDREAD names no engine and no referee.
    let fw = code_only(&fs::read_to_string(r.join("firmware/desk/src/bin/coldread-fw.rs")).unwrap());
    for word in ["hidden_engine", "engines_dev", "coldread_rig", "judge"] {
        assert!(!fw.contains(word), "coldread-fw mentions '{word}'");
    }
}
