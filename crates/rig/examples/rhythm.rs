//! How well can top dead centre be read from cranking speed alone?
//!   cargo run --offline --release -p coldread-rig --example rhythm
//! Development tool for the identifiability study. Prints one line per engine.
use coldread_ecu::crank::Crank;
use coldread_ecu::rhythm::Rhythm;
use coldread_rig::harness::{Harness, Noise};
use coldread_wire::EcuOut;
use hidden_engine::{Engine, EngineSpec, Human, LAYOUTS};

fn main() {
    let wheels = [(60usize, 2usize), (36, 1), (24, 1), (12, 1)];
    println!("layout       wheel  cyl found sym  worst_err  mean_err  sigma   cr   fit  cycles");
    for layout in LAYOUTS {
        for (slots, missing) in wheels {
            for seed in 0..3u64 {
                let mut spec = EngineSpec::plain(layout, 450.0);
                spec.wheel_slots = slots;
                spec.wheel_missing = missing;
                spec.wheel_offset = 17.0 + 97.0 * seed as f64;
                let n_cyl = spec.n_cyl;
                let tdc: Vec<f64> = spec.tdc[..n_cyl].to_vec();
                let sym = spec.symmetric_360();
                let mut e = Engine::new(spec, seed);
                let mut h = Harness::new(seed, Noise::default());
                let mut crank = Crank::new();
                let mut rh = Rhythm::new();
                let human = Human { cranking: true, ..Human::default() };
                let mut ready = false;
                let (mut v_sum, mut v_n) = (0.0f32, 0.0f32);
                // ECU frame angle 0 = tooth 0 of an even turn. Remember which true turn that was.
                let mut frame0_true = None;
                for _ in 0..(5.0 / 50e-6) as u64 {
                    let raw = e.step(&h.to_engine(&EcuOut::SILENT), &human);
                    let inp = h.to_ecu(&raw);
                    crank.tick(inp.t);
                    v_sum += inp.vbatt;
                    v_n += 1.0;
                    for k in 0..inp.n_crank as usize {
                        if let Some(t) = crank.on_edge(inp.crank_edges[k]) {
                            if !ready {
                                rh.reset(crank.slots);
                                ready = true;
                            }
                            rh.on_tooth(crank.abs_slot, t.span, t.omega, v_sum / v_n);
                            v_sum = 0.0;
                            v_n = 0.0;
                            if frame0_true.is_none() {
                                // True crank angle now, minus the ECU's own angle now.
                                let ecu_deg = (crank.abs_slot % (2 * crank.slots as u64)) as f64 * crank.pitch() as f64;
                                frame0_true = Some((e.truth().theta - ecu_deg).rem_euclid(720.0));
                            }
                        }
                    }
                }
                let tag = format!("{slots}-{missing}");
                match rh.solve(3) {
                    Ok(f) => {
                        let f0 = frame0_true.unwrap();
                        let mut worst = 0.0f64;
                        let mut mean = 0.0f64;
                        for i in 0..f.n as usize {
                            let true_ang = (f.tdc[i] as f64 + f0).rem_euclid(720.0);
                            // Signed distance to the nearest real firing TDC.
                            let mut best = 1e9f64;
                            for t in &tdc {
                                let mut d = (true_ang - t).rem_euclid(720.0);
                                if d > 360.0 {
                                    d -= 720.0;
                                }
                                if sym {
                                    // The crank cannot know which turn: compare modulo 360.
                                    let mut d2 = (true_ang - t).rem_euclid(360.0);
                                    if d2 > 180.0 {
                                        d2 -= 360.0;
                                    }
                                    d = d2;
                                }
                                if d.abs() < best.abs() {
                                    best = d;
                                }
                            }
                            worst = if best.abs() > worst.abs() { best } else { worst };
                            mean += best / f.n as f64;
                        }
                        println!(
                            "{layout:12} {tag:6} {n_cyl:3} {:5} {:3}  {worst:+8.2}  {mean:+8.2}  {:5.2}  {:4.1} {:5.3}  {}",
                            f.n,
                            if f.symmetric { "yes" } else { "no" },
                            f.sigma_deg,
                            f.cr_eff,
                            f.fit,
                            rh.cycles
                        );
                    }
                    Err(err) => println!("{layout:12} {tag:6} {n_cyl:3}  refused: {err:?} (wheel {:?}/{:?}, cycles {})", crank.state, crank.fault, rh.cycles),
                }
            }
        }
    }
}
