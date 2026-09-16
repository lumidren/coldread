//! Development engines.
//!
//! This is the population COLDREAD was built and tuned against. It is NOT the sealed
//! set: the sealed engines come from a different generator in a different crate
//! (`engines-sealed`), with different distributions and with behaviour that does not
//! appear here. Every constant in the ECU that was set "from data" was set from these.
//!
//! All engines are simulated. Nothing here is a measurement of a real engine.

use hidden_engine::{AnSrc, Cam, DinSrc, EngineSpec, Load, Rng, Turbo, LAYOUTS};

/// How wide the population is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    /// Four cylinders in line, port injection, naturally aspirated, correct wiring.
    One,
    /// 1 to 8 cylinders, odd firing, shuffled wires, extras on the loom.
    Two,
    /// Level two plus turbocharged engines.
    Three,
}

#[derive(Clone, Copy, Debug)]
pub struct Options {
    pub level: Level,
    /// Start temperature of the engine, Celsius.
    pub start_c: f64,
}

/// Trigger wheels a development engine may carry: slots, missing teeth.
pub const WHEELS: [(usize, usize); 6] = [(60, 2), (36, 1), (36, 2), (24, 1), (30, 1), (48, 2)];

fn jitter(rng: &mut Rng, x: f64, frac: f64) -> f64 {
    x * (1.0 + frac * (2.0 * rng.uni() - 1.0))
}

/// Development engine number `seed`.
pub fn dev_engine(seed: u64, opt: Options) -> EngineSpec {
    let mut rng = Rng::new(seed.wrapping_mul(0x9E37_79B9).wrapping_add(0xDE5_0001));
    let layout = match opt.level {
        Level::One => "inline4",
        _ => LAYOUTS[rng.below(LAYOUTS.len())],
    };
    let n_guess = match layout {
        "single" => 1,
        "twin360" | "twin180" | "vtwin90" | "vtwin45" => 2,
        "triple" => 3,
        "inline5" => 5,
        "inline6" | "v6odd" => 6,
        "v8" => 8,
        _ => 4,
    };
    // Cylinder size: small engines have big cylinders, big engines have ordinary ones.
    let (lo, hi) = match n_guess {
        1 => (125.0, 650.0),
        2 => (200.0, 620.0),
        3 => (250.0, 500.0),
        4 => (250.0, 650.0),
        5 | 6 => (330.0, 600.0),
        _ => (400.0, 750.0),
    };
    let cc = rng.range(lo, hi);
    let mut s = EngineSpec::plain(layout, cc);
    let n = s.n_cyl;

    s.cr = rng.range(9.0, 11.5);
    s.burn0 = rng.range(44.0, 58.0);
    s.cov = rng.range(0.025, 0.05);
    s.knock_k = rng.range(0.8, 1.4);
    s.octane = rng.range(91.0, 98.0);
    s.ivo += rng.range(-8.0, 8.0);
    s.ivc += rng.range(-10.0, 12.0);
    s.evo += rng.range(-8.0, 8.0);
    s.evc += rng.range(-8.0, 8.0);
    s.iv_cda = jitter(&mut rng, s.iv_cda, 0.15);
    s.ev_cda = jitter(&mut rng, s.ev_cda, 0.15);
    s.manifold_vol = s.manifold_vol * rng.range(0.7, 1.4);
    s.throttle_d = jitter(&mut rng, s.throttle_d, 0.10);
    s.throttle_leak = jitter(&mut rng, s.throttle_leak, 0.4);
    s.exh_k = jitter(&mut rng, s.exh_k, 0.3);
    s.j_crank = jitter(&mut rng, s.j_crank, 0.3);
    s.j_fly = jitter(&mut rng, s.j_fly, 0.3);
    s.flex_hz = rng.range(300.0, 480.0);
    s.m_recip = jitter(&mut rng, s.m_recip, 0.2);
    for f in s.fmep.iter_mut() {
        *f = jitter(&mut rng, *f, 0.2);
    }
    s.starter_stall = jitter(&mut rng, s.starter_stall, 0.2);
    s.starter_free_rpm = rng.range(240.0, 330.0);
    for c in 0..n {
        s.inj_flow[c] = jitter(&mut rng, s.inj_nominal, 0.03);
        s.plug_gap[c] = rng.range(0.7, 1.0);
    }
    s.inj_r = rng.range(11.5, 14.5);
    s.inj_l = rng.range(0.008, 0.013);
    s.film_x = [jitter(&mut rng, 0.25, 0.2), jitter(&mut rng, 0.60, 0.15)];
    s.film_tau = [jitter(&mut rng, 0.25, 0.25), jitter(&mut rng, 1.5, 0.25)];
    s.coil_r = rng.range(0.4, 0.9);
    s.coil_l = rng.range(0.0035, 0.007);
    s.coil_isat = rng.range(6.8, 9.0);
    s.coil_turns = rng.range(75.0, 105.0);
    let (slots, missing) = WHEELS[rng.below(WHEELS.len())];
    s.wheel_slots = slots;
    s.wheel_missing = missing;
    s.wheel_offset = rng.range(0.0, 360.0);
    s.wheel_vr = rng.chance(0.4);
    if rng.chance(0.7) {
        s.cam = Some(Cam { rise: rng.range(0.0, 720.0), width: if rng.chance(0.5) { 360.0 } else { rng.range(20.0, 60.0) } });
    } else {
        s.cam = None;
        for d in s.din_src.iter_mut() {
            if *d == DinSrc::Cam {
                *d = DinSrc::Open;
            }
        }
    }
    let boosted = opt.level == Level::Three && rng.chance(0.4);
    let full_scale = if boosted || rng.chance(0.2) { 250.0e3 } else { 105.0e3 };
    s.map_k = 4.0 / (full_scale - 20.0e3);
    s.map_v0 = 0.5 - 20.0e3 * s.map_k;
    s.tps2_inverse = rng.chance(0.6);
    s.ntc_r25 = jitter(&mut rng, s.ntc_r25, 0.10);
    s.knock_present = [true, n > 4 && rng.chance(0.7)];
    s.wb_warmup_s = rng.range(6.0, 12.0);
    s.etb.limp = rng.range(0.05, 0.12);
    s.etb.k_motor = jitter(&mut rng, s.etb.k_motor, 0.25);
    s.etb.k_spring = jitter(&mut rng, s.etb.k_spring, 0.25);
    s.etb.preload = jitter(&mut rng, s.etb.preload, 0.25);
    s.etb.k_damp = jitter(&mut rng, s.etb.k_damp, 0.2);
    s.etb.k_coul = jitter(&mut rng, s.etb.k_coul, 0.3);
    s.p_amb = rng.range(95.0e3, 102.0e3);
    s.t_amb = (opt.start_c + 273.15).min(rng.range(283.0, 308.0));
    s.t_coolant0 = opt.start_c + 273.15;
    if boosted {
        let flow = s.displacement() * (s.rev_ceiling / 120.0) * 1.18;
        s.turbo = Some(Turbo { boost_max: rng.range(40.0e3, 80.0e3), spool_flow: rng.range(0.35, 0.55) * flow, lag_s: rng.range(0.5, 1.2), ic_eff: rng.range(0.6, 0.8) });
        s.cr = s.cr.min(rng.range(8.5, 9.5));
        // A boosted engine ships with bigger injectors: one size up.
        let up = hidden_engine::INJECTOR_SIZES_CC.iter().map(|c| hidden_engine::cc_min_to_kg_s(*c)).find(|f| *f > s.inj_nominal * 1.3).unwrap_or(s.inj_nominal * 1.5);
        let scale = up / s.inj_nominal;
        s.inj_nominal = up;
        for c in 0..n {
            s.inj_flow[c] *= scale;
        }
    }
    if opt.level != Level::One {
        if rng.chance(0.5) {
            // Extras on the loom that have nothing to do with running the engine.
            if let Some(a) = s.an_src.iter().position(|x| *x == AnSrc::Open) {
                s.an_src[a] = AnSrc::OilP;
            }
            if rng.chance(0.5) {
                if let Some(a) = s.an_src.iter().position(|x| *x == AnSrc::Open) {
                    s.an_src[a] = AnSrc::BattDiv;
                }
            }
            if let Some(o) = s.out_load.iter().position(|x| *x == Load::Open) {
                s.out_load[o] = Load::FanRelay;
            }
            if let Some(d) = s.din_src.iter().position(|x| *x == DinSrc::Open) {
                s.din_src[d] = DinSrc::Clutch;
            }
        }
        s.shuffle_wires(&mut rng);
    }
    s.label = format!("dev {seed}: {layout} {cc:.0} cc/cyl");
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repeatable_and_level_one_is_what_it_says() {
        let o = Options { level: Level::One, start_c: 20.0 };
        for seed in 0..40 {
            let a = dev_engine(seed, o);
            let b = dev_engine(seed, o);
            assert_eq!(a, b);
            assert_eq!(a.n_cyl, 4);
            assert!(a.turbo.is_none());
            // Correct wiring: injectors on the first outputs in cylinder order, coils from output 9.
            for c in 0..4 {
                assert_eq!(a.out_load[c], Load::Injector(c as u8));
                assert_eq!(a.out_load[8 + c], Load::Coil(c as u8));
            }
        }
    }

    #[test]
    fn level_two_covers_every_layout_and_shuffles() {
        let o = Options { level: Level::Two, start_c: 20.0 };
        let mut seen = std::collections::BTreeSet::new();
        let mut shuffled = 0;
        for seed in 0..400 {
            let s = dev_engine(seed, o);
            seen.insert(s.n_cyl);
            if s.out_load[0] != Load::Injector(0) {
                shuffled += 1;
            }
            // Every cylinder still has exactly one injector and one coil somewhere.
            for c in 0..s.n_cyl {
                assert_eq!(s.out_load.iter().filter(|l| **l == Load::Injector(c as u8)).count(), 1);
                assert_eq!(s.out_load.iter().filter(|l| **l == Load::Coil(c as u8)).count(), 1);
            }
            assert_eq!(s.out_load.iter().filter(|l| **l == Load::PumpRelay).count(), 1);
        }
        assert_eq!(seen.into_iter().collect::<Vec<_>>(), vec![1, 2, 3, 4, 5, 6, 8]);
        assert!(shuffled > 300);
    }
}
