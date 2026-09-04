//! Crank an engine with nothing connected and print what the starter sees.
//!   cargo run --offline --release -p hidden-engine --example motor -- inline4 500
use coldread_wire::EcuOut;
use hidden_engine::{Engine, EngineSpec, Human};

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let layout = a.get(1).map(|s| s.as_str()).unwrap_or("inline4");
    let cc: f64 = a.get(2).and_then(|s| s.parse().ok()).unwrap_or(500.0);
    let spec = EngineSpec::plain(layout, cc);
    let mut e = Engine::new(spec, 1);
    let human = Human { cranking: true, ..Human::default() };
    let cmd = EcuOut::SILENT;
    let mut edges = 0u64;
    let t0 = std::time::Instant::now();
    for k in 0..(3.0 / 50e-6) as u64 {
        let i = e.step(&cmd, &human);
        edges += i.n_crank as u64;
        if k % 4000 == 3999 {
            let t = e.truth();
            println!(
                "t={:.2}s rpm={:6.1} map={:5.1}kPa vbatt={:.2} pmax={:?} bar edges={}",
                t.t_us as f64 * 1e-6,
                t.rpm,
                t.map_pa / 1000.0,
                t.vbatt,
                t.cyl[..e.spec().n_cyl].iter().map(|c| (c.pmax / 1e4).round() / 10.0).collect::<Vec<_>>(),
                edges
            );
        }
    }
    println!("3 s of engine time in {:.2} s", t0.elapsed().as_secs_f64());
}
