//! Breaking engines on purpose, a little at a time.

use coldread_ecu::doctor::Part;
use coldread_wire::N_AN;
use hidden_engine::{AnSrc, EngineSpec};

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

/// Set one fault on a running engine. `r` goes from 0 (as `healthy`) to 1 (full size); `c` is the cylinder.
pub fn wear(s: &mut EngineSpec, healthy: &EngineSpec, fault: &str, c: usize, r: f64) {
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
