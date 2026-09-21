//! Wake an ECU on one engine and narrate what it does.
//!   cargo run --offline --release -p coldread-rig --example start -- inline4 500 [seconds]
use coldread_ecu::Phase;
use coldread_rig::Rig;
use hidden_engine::EngineSpec;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let layout = a.get(1).map(|s| s.as_str()).unwrap_or("inline4");
    let cc: f64 = a.get(2).and_then(|s| s.parse().ok()).unwrap_or(500.0);
    let secs: f64 = a.get(3).and_then(|s| s.parse().ok()).unwrap_or(20.0);
    let pedal_at: f64 = a.get(4).and_then(|s| s.parse().ok()).unwrap_or(1.0e9);
    let load_k: f64 = a.get(5).and_then(|s| s.parse().ok()).unwrap_or(4.0e-4);
    // "dev" as the layout picks development engine number <cc> instead: start dev 5 30 1e9 4e-4 2 85
    let spec = if layout == "dev" {
        let level = match a.get(6).map(|s| s.as_str()) {
            Some("1") => engines_dev::Level::One,
            Some("3") => engines_dev::Level::Three,
            _ => engines_dev::Level::Two,
        };
        let start_c: f64 = a.get(7).and_then(|s| s.parse().ok()).unwrap_or(20.0);
        engines_dev::dev_engine(cc as u64, engines_dev::Options { level, start_c })
    } else {
        EngineSpec::plain(layout, cc)
    };
    println!("engine: {}  wheel {}-{} cam {:?} cr {:.1} start {:.0} C", spec.label, spec.wheel_slots, spec.wheel_missing, spec.cam.is_some(), spec.cr, spec.t_coolant0 - 273.15);
    let mut rig = Rig::new(spec, 1);
    let mut last_phase = Phase::Electrical;
    let mut last_mis = 0;
    let t0 = std::time::Instant::now();
    let ticks = (secs / 50e-6) as u64;
    for k in 0..ticks {
        rig.tick();
        // A little drive after `pedal_at`: part throttle, then full, then lift, against a load that grows with speed.
        let since = rig.time_s() - pedal_at;
        if since > 0.0 {
            rig.human.pedal = if since < 15.0 { 0.25 } else if since < 30.0 { 0.6 } else if since < 45.0 { 1.0 } else { 0.0 };
            let w = rig.engine.rpm() * std::f64::consts::PI / 30.0;
            rig.human.load_torque = load_k * w * w;
            rig.human.load_inertia = 0.3;
        }
        let e = &rig.ecu;
        if e.phase != last_phase {
            println!("t={:6.2}s  {:?} -> {:?}   rpm {:.0}", rig.time_s(), last_phase, e.phase, rig.engine.rpm());
            last_phase = e.phase;
            match e.phase {
                Phase::WaitCrank => {
                    let w = e.wiring();
                    println!("    outputs: {:?}", w.out.iter().map(|o| format!("{:?}", o.class)).collect::<Vec<_>>());
                    println!("    inj {:?} coil {:?} relays {:#x}", &w.inj[..w.n_inj as usize], &w.coil[..w.n_coil as usize], w.relays);
                    println!("    analogue: {:?}", w.an.iter().map(|p| format!("{:?}/{:?}", p.class, p.role)).collect::<Vec<_>>());
                    println!("    throttle: pins {:?} limp {:.3} hold {:.3}+{:.3}u", w.etb.pins, w.etb.limp, w.etb.hold0, w.etb.hold1);
                }
                Phase::Phasing => {
                    let f = e.found.unwrap();
                    println!("    wheel {}-{}  cylinders {}  tdc {:?}  sigma {:.2}  symmetric {}  cr_eff {:.1} fit {:.3}", e.crank.slots, e.crank.missing, f.n, &f.tdc[..f.n as usize], f.sigma_deg, f.symmetric, f.cr_eff, f.fit);
                    println!("    map pin {} (conf {:.2})  late {:.1} deg", e.map_pin, e.role_conf_map, e.late_deg);
                    let (b, pins) = e.cranking_ratios();
                    println!("    battery while cranking: mean x{:.3} swing {:.3}; pins {:?}", b.0, b.1, pins.iter().map(|p| format!("{:.3}/{:.3}", p.0, p.1)).collect::<Vec<_>>());
                    println!("    roles now: {:?}", e.wiring().an.iter().map(|p| format!("{:?}/{:?}", p.class, p.role)).collect::<Vec<_>>());
                    println!("    truth an_src: {:?}", rig.engine.spec().an_src);
                }
                Phase::FirstFire => println!("    coil_of {:?} conf {:?} methods {:?}", &e.coil_of[..e.n_cyl], &e.coil_conf[..e.n_cyl], e.methods),
                Phase::Starting => println!("    inj_of {:?}  pw {:.0} us", &e.inj_of[..e.n_cyl], e.pw_us),
                Phase::Refused => println!("    REFUSED: {}", e.refusal.words()),
                _ => {}
            }
        }
        let fine = std::env::var("FINE").ok().and_then(|v| v.parse::<f64>().ok()).map_or(false, |t0| rig.time_s() > t0 && rig.time_s() < t0 + 2.5);
        // MISS=1 prints a line only when a misfire has just been counted.
        let mis = rig.engine.truth().counters.misfires;
        if std::env::var("MISS").is_ok() {
            if mis > last_mis {
                let t = rig.engine.truth();
                let worst = t.cyl[..rig.engine.spec().n_cyl].iter().fold((0.0f64, 0.0f64), |a, c| if c.residual > a.0 { (c.residual, c.lambda) } else { a });
                println!("miss t={:6.2} rpm {:5.0} map {:5.1} thr {:.3} pedal {:.2} cut {} mode {:?} conf {} residual {:.2} lam {:.2} adv {:.0} idle_target {:.0}", rig.time_s(), t.rpm, t.map_pa / 1000.0, t.throttle, rig.human.pedal, e.fuel_cut, e.mode, e.confirmed, worst.0, worst.1, e.adv_sent, e.idle_now);
                last_mis = mis;
            }
            continue;
        }
        if (k % 10_000 == 9_999 || (fine && k % 1000 == 0)) && !matches!(e.phase, Phase::Electrical | Phase::WaitCrank | Phase::Refused) {
            let t = rig.engine.truth();
            println!(
                "t={:6.2}s {:?}/{:?} rpm {:5.0} (ecu {:5.0}) map {:5.1}kPa thr {:.3}->{:.3} adv {:5.1} pw {:5.0}us lam {:.2} (true {:.2}) cool {:.0}C fut {}/{} conf {} knock {} mis {} | Tind {:5.1} trim {:.2} ped {:.2} rej {} rdy {:08b} air {} thr {}",
                rig.time_s(),
                e.phase,
                e.mode,
                t.rpm,
                e.rpm(),
                t.map_pa / 1000.0,
                e.thr_target,
                t.throttle,
                e.adv_sent,
                e.pw_us,
                e.lam_meas,
                t.lambda_exh,
                t.coolant_k - 273.15,
                e.futures.stats.decisions,
                e.futures.stats.truncated,
                e.confirmed,
                t.counters.knock_events,
                t.counters.misfires,
                t.torque_ind,
                e.trim,
                e.pedal(),
                e.model_rejects,
                e.ready_flags,
                e.model.air.updates,
                e.model.thr.updates
            );
        }
    }
    let t = rig.engine.truth();
    let m = &rig.ecu.model;
    println!("model: air {:?} ({} upd)  thr {:?} ({} upd)  kappa {:.5}", m.air.w, m.air.updates, m.thr.w, m.thr.updates, m.kappa);
    println!("       tq {:?} ({} upd) drag {:.1}  mbt {:?} ({} upd)  knock {:?} quiet {} knocks {}", m.tq.w, m.tq.updates, m.drag, m.mbt.w, m.mbt.updates, m.knock.w, m.knock.seen_quiet, m.knock.seen_knock);
    println!("       trim {:.3} fuel/volt {:.2} idle target {:.0}  mbt windows used {} dropped {}", rig.ecu.trim, rig.ecu.fuel_per_volt, rig.ecu.idle_rpm, rig.ecu.mbt_windows, rig.ecu.mbt_dropped);
    let (vv, nn) = (rig.ecu.an_f[rig.ecu.map_pin.min(11) as usize], rig.ecu.rpm() / 1000.0);
    println!("       at V={:.3} n={:.2}: model air {:.1} mg, wot {:.1} mg, v_zero {:.2}, mbt {:.1}", vv, nn, m.air_mg(vv, nn), m.air_wot(nn), m.v_zero(nn), m.mbt_adv(nn, m.air_mg(vv, nn) / m.air_wot(nn)));
    println!("truth: air/cyl {:.1} mg  torque_ind {:.1} Nm fric {:.1} Nm  residual {:.2}", t.cyl[0].air_kg * 1e6, t.torque_ind, t.torque_fric, t.cyl[0].residual);
    let v = coldread_rig::judge(&rig);
    println!("judge: {:?} tdc_err {:?} cyl_of_slot {:?} coil_ok {:?} inj_ok {:?}", v.outcome, v.tdc_err.iter().map(|e| (e * 10.0).round() / 10.0).collect::<Vec<_>>(), v.cyl_of_slot, v.coil_ok, v.inj_ok);
    println!("       wrong: {:?}", v.what_is_wrong);
    println!("       truth out_load: {:?}", rig.engine.spec().out_load);
    println!("       truth tdc: {:?}", &rig.engine.spec().tdc[..rig.engine.spec().n_cyl]);
    println!("counters: {:?}", t.counters);
    println!("inj_of {:?} coil_of {:?}", &rig.ecu.inj_of[..rig.ecu.n_cyl.max(1)], &rig.ecu.coil_of[..rig.ecu.n_cyl.max(1)]);
    println!("{secs} s of engine time in {:.2} s", t0.elapsed().as_secs_f64());
}
