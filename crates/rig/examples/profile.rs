//! Print the averaged cranking energy profile of one engine, with the truth marked.
use coldread_ecu::crank::Crank;
use coldread_ecu::rhythm::Rhythm;
use coldread_rig::harness::{Harness, Noise};
use coldread_wire::EcuOut;
use hidden_engine::{Engine, EngineSpec, Human};

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let layout = a.get(1).map(|s| s.as_str()).unwrap_or("single");
    let cc: f64 = a.get(2).and_then(|s| s.parse().ok()).unwrap_or(450.0);
    let spec = EngineSpec::plain(layout, cc);
    let tdc: Vec<f64> = spec.tdc[..spec.n_cyl].to_vec();
    let mut e = Engine::new(spec, 1);
    let mut h = Harness::new(1, Noise::default());
    let mut crank = Crank::new();
    let mut rh = Rhythm::new();
    let human = Human { cranking: true, ..Human::default() };
    let (mut ready, mut vs, mut vn, mut f0) = (false, 0.0f32, 0.0f32, None);
    for _ in 0..(6.0 / 50e-6) as u64 {
        let raw = e.step(&h.to_engine(&EcuOut::SILENT), &human);
        let inp = h.to_ecu(&raw);
        crank.tick(inp.t);
        vs += inp.vbatt;
        vn += 1.0;
        for k in 0..inp.n_crank as usize {
            if let Some(t) = crank.on_edge(inp.crank_edges[k]) {
                if !ready {
                    rh.reset(crank.slots);
                    ready = true;
                }
                rh.on_tooth(crank.abs_slot, t.span, t.omega, vs / vn);
                vs = 0.0;
                vn = 0.0;
                if f0.is_none() {
                    let ecu_deg = (crank.abs_slot % (2 * crank.slots as u64)) as f64 * crank.pitch() as f64;
                    f0 = Some((e.truth().theta - ecu_deg).rem_euclid(720.0));
                }
            }
        }
    }
    let mut p = [0.0f32; 240];
    let m = rh.profile(&mut p);
    let f0 = f0.unwrap();
    println!("cycles {} frame0 {:.1} true tdc (ecu frame): {:?}", rh.cycles, f0, tdc.iter().map(|t| ((t - f0).rem_euclid(720.0) * 10.0).round() / 10.0).collect::<Vec<_>>());
    println!("{:?}", rh.solve_opts(3, 0.0));
    for b in 0..m {
        println!("{:6.1} {:+.4}", (b as f32 + 0.5) * 720.0 / m as f32, p[b]);
    }
}
