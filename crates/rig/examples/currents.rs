//! What the eighteen outputs really carry, for the heat calculation of the board (hardware/tools/heat.py).
//!   cargo run --offline --release -p coldread-rig --example currents -- 40 > docs/results/currents.json
//! Development engines, simulated. Each one starts, then pulls at full throttle, then runs light against its rev ceiling.
//! For every output: the mean current, the mean of its square, how often it opens and the energy left in the load each
//! time. The worst second of each engine is kept.
use coldread_ecu::Phase;
use coldread_rig::Rig;
use engines_dev::{dev_engine, Level, Options};
use hidden_engine::Load;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

const N: usize = coldread_wire::N_OUT;

#[derive(Clone, Copy, Default)]
struct Out {
    sum: f64,
    sq: f64,
    opens: f64,
    joule: f64,
    peak: f64,
    /// The most energy left in the load by one opening, joules.
    pulse: f64,
}

struct Second {
    score: f64,
    rpm: f64,
    vbatt: f64,
    etb: [f64; 2],
    out: [Out; N],
}

/// Energy in a winding. Above `sat` the simulated core has a fifth of its inductance, as in hidden-engine.
fn stored(l: f64, sat: f64, i: f64) -> f64 {
    let k = i.min(sat);
    0.5 * l * k * k + 0.5 * 0.2 * l * (i * i - k * k)
}

/// Volts lost in the switch, near enough to rank seconds by heat.
fn watts(o: &Out) -> f64 {
    1.1 * o.sum + 0.063 * o.sq
}

fn measure(seed: u64) -> Option<String> {
    let spec = dev_engine(seed, Options { level: Level::Three, start_c: 20.0 });
    let henry: Vec<f64> = spec.out_load.iter().map(|l| match l {
        Load::Coil(_) => spec.coil_l,
        Load::Injector(_) => spec.inj_l,
        _ => 0.0,
    }).collect();
    let sat: Vec<f64> = spec.out_load.iter().map(|l| if matches!(l, Load::Coil(_)) { spec.coil_isat } else { 1.0e9 }).collect();
    let kind: Vec<&str> = spec.out_load.iter().map(|l| match l {
        Load::Coil(_) => "coil",
        Load::Injector(_) => "injector",
        Load::Open => "open",
        _ => "other",
    }).collect();
    let (label, cyl, ceiling) = (spec.label.clone(), spec.n_cyl, spec.rev_ceiling);
    let w = 0.7 * ceiling * std::f64::consts::PI / 30.0;
    let drag = 85.0 * spec.displacement() * 1000.0 / (w * w);
    let inertia = 0.3 * spec.displacement() / 0.002;
    let mut rig = Rig::new(spec, seed);
    let mut running = 0;
    while rig.time_s() < 60.0 && running < 60_000 {
        rig.tick();
        running = if rig.ecu.phase == Phase::Running { running + 1 } else { 0 };
        if rig.ecu.phase == Phase::Refused {
            return None;
        }
    }
    if running == 0 {
        return None;
    }
    let mut worst: Option<Second> = None;
    let mut last = [0.0f64; N];
    rig.human.pedal = 1.0;
    rig.human.load_inertia = inertia;
    for second in 0..14 {
        let k = if second < 7 { drag } else { 0.3 * drag };
        let mut s = Second { score: 0.0, rpm: 0.0, vbatt: 0.0, etb: [0.0; 2], out: [Out::default(); N] };
        for _ in 0..20_000 {
            let w = rig.engine.rpm() * std::f64::consts::PI / 30.0;
            rig.human.load_torque = k * w * w;
            rig.tick();
            s.rpm += rig.engine.rpm() / 20_000.0;
            s.vbatt += rig.last_in.vbatt as f64 / 20_000.0;
            let e = rig.last_in.etb_i as f64;
            s.etb[0] += e.abs() / 20_000.0;
            s.etb[1] += e * e / 20_000.0;
            for o in 0..N {
                let i = rig.last_in.out_i[o] as f64;
                let i = if i < 0.03 { 0.0 } else { i };
                let q = &mut s.out[o];
                q.sum += i / 20_000.0;
                q.sq += i * i / 20_000.0;
                q.peak = q.peak.max(i);
                if i == 0.0 && last[o] > 0.0 {
                    q.opens += 1.0;
                    let e = stored(henry[o], sat[o], last[o]);
                    q.joule += e;
                    q.pulse = q.pulse.max(e);
                }
                last[o] = i;
            }
        }
        if rig.ecu.phase != Phase::Running {
            break;
        }
        s.score = s.out.iter().map(watts).sum();
        if worst.as_ref().map_or(true, |w| s.score > w.score) {
            worst = Some(s);
        }
    }
    let s = worst?;
    let outs: Vec<String> = (0..N).map(|o| {
        let q = &s.out[o];
        format!("{{\"load\":\"{}\",\"mean_a\":{:.4},\"mean_sq\":{:.4},\"peak_a\":{:.3},\"opens\":{:.0},\"joule_s\":{:.4},\"pulse_j\":{:.4}}}", kind[o], q.sum, q.sq, q.peak, q.opens, q.joule, q.pulse)
    }).collect();
    Some(format!("{{\"seed\":{seed},\"label\":\"{label}\",\"cylinders\":{cyl},\"ceiling\":{ceiling:.0},\"rpm\":{:.0},\"vbatt\":{:.2},\"throttle_mean_a\":{:.3},\"throttle_mean_sq\":{:.3},\"outputs\":[{}]}}",
        s.rpm, s.vbatt, s.etb[0], s.etb[1], outs.join(",")))
}

fn main() {
    let n: u64 = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(40);
    let (next, done) = (AtomicU64::new(0), Mutex::new(Vec::new()));
    std::thread::scope(|s| {
        for _ in 0..4 {
            s.spawn(|| loop {
                let seed = next.fetch_add(1, Ordering::Relaxed);
                if seed >= n {
                    break;
                }
                let r = measure(seed);
                eprintln!("{seed} {}", if r.is_some() { "measured" } else { "did not run" });
                done.lock().unwrap().push((seed, r));
            });
        }
    });
    let mut all = done.into_inner().unwrap();
    all.sort_by_key(|x| x.0);
    let ran: Vec<String> = all.into_iter().filter_map(|x| x.1).collect();
    println!("{{\"command\":\"cargo run --offline --release -p coldread-rig --example currents -- {n}\",\"simulated\":true,\"engines\":{n},\"ran\":{},\"worst_second\":[\n{}\n]}}", ran.len(), ran.join(",\n"));
}
