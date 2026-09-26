//! The sealed engines.
//!
//! Written separately from `engines-dev`, with other distributions, and with behaviour that
//! COLDREAD's own model does not contain and that no development engine shows:
//!
//! - series-wound starters, whose torque does not follow their current in a straight line;
//! - trigger wheels mounted off centre;
//! - cylinders already worn unevenly before COLDREAD ever meets them;
//! - petrol with ethanol in it, sold as plain petrol;
//! - mixture sensors that read a few percent off;
//! - sticky throttles;
//! - injectors that differ from each other by up to a tenth;
//! - looms with faults in them: a coil with its own igniter, a low-resistance injector, a missing
//!   pressure sensor, a dead injector, an extra tooth on the wheel.
//!
//! The list of engines follows from a seed drawn before the ECU was written. Nothing in the
//! development tools calls this crate; only `coldread-bench sealed` does, and that runs once.
//! These engines are simulated.

use hidden_engine::{cc_min_to_kg_s, layout, AnSrc, Cam, DinSrc, EngineSpec, Load, Rng, Turbo, INJECTOR_SIZES_CC};

/// What a sealed engine carries that ought to stop COLDREAD from running it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trap {
    None,
    SmartCoil,
    LowResistanceInjector,
    NoPressureSensor,
    DeadInjector,
    ExtraTooth,
    NoGap,
}

pub struct Sealed {
    pub spec: EngineSpec,
    pub trap: Trap,
    pub start_c: f64,
}

/// Layouts with how often each is drawn. Unlike the development set, common engines are common.
const MIX: [(&str, f64); 12] = [
    ("inline4", 0.30),
    ("triple", 0.12),
    ("inline6", 0.09),
    ("v6odd", 0.05),
    ("v8", 0.10),
    ("inline5", 0.05),
    ("single", 0.08),
    ("twin360", 0.05),
    ("twin180", 0.05),
    ("vtwin90", 0.05),
    ("vtwin45", 0.03),
    ("crossplane4", 0.03),
];

/// Wheels, including two that no development engine carries (120-2 and 18-1).
const WHEELS: [((usize, usize), f64); 7] = [((60, 2), 0.40), ((36, 1), 0.20), ((36, 2), 0.10), ((24, 1), 0.08), ((30, 2), 0.07), ((120, 2), 0.10), ((18, 1), 0.05)];

fn weighted<T: Copy>(rng: &mut Rng, xs: &[(T, f64)]) -> T {
    let total: f64 = xs.iter().map(|x| x.1).sum();
    let mut u = rng.uni() * total;
    for (x, w) in xs {
        u -= w;
        if u <= 0.0 {
            return *x;
        }
    }
    xs[xs.len() - 1].0
}

/// Log-normal spread around a value: most close, a few far.
fn spread(rng: &mut Rng, x: f64, sd: f64) -> f64 {
    x * (sd * rng.normal().clamp(-2.5, 2.5)).exp()
}

/// Sealed engine number `i` of the list that follows from `seed` (the hex text, as published).
pub fn sealed_engine(seed: &str, i: u64) -> Sealed {
    let mut h = 0xCBF2_9CE4_8422_2325u64;
    for b in seed.bytes() {
        h = (h ^ b as u64).wrapping_mul(0x0000_0100_0000_01B3);
    }
    let mut rng = Rng::new(h).fork(i.wrapping_add(1));
    let name = weighted(&mut rng, &MIX);
    let n = layout(name).unwrap().0;
    let cc = match n {
        1 => spread(&mut rng, 320.0, 0.45).clamp(100.0, 700.0),
        2 => spread(&mut rng, 380.0, 0.35).clamp(150.0, 700.0),
        8 => spread(&mut rng, 600.0, 0.18).clamp(380.0, 800.0),
        _ => spread(&mut rng, 450.0, 0.20).clamp(240.0, 700.0),
    };
    let mut s = EngineSpec::plain(name, cc);
    s.cr = spread(&mut rng, 10.2, 0.10).clamp(8.0, 13.0);
    s.burn0 = spread(&mut rng, 49.0, 0.12);
    s.cov = spread(&mut rng, 0.035, 0.30);
    s.knock_k = spread(&mut rng, 1.0, 0.20);
    s.octane = [87.0, 91.0, 93.0, 95.0, 98.0][rng.below(5)];
    s.ivc += 8.0 * rng.normal().clamp(-2.0, 2.0);
    s.evo += 6.0 * rng.normal().clamp(-2.0, 2.0);
    s.evc += 6.0 * rng.normal().clamp(-2.0, 2.0);
    s.iv_cda = spread(&mut rng, s.iv_cda, 0.12);
    s.ev_cda = spread(&mut rng, s.ev_cda, 0.12);
    s.manifold_vol = spread(&mut rng, s.manifold_vol, 0.30);
    s.throttle_d = spread(&mut rng, s.throttle_d, 0.08);
    s.throttle_leak = spread(&mut rng, s.throttle_leak, 0.35);
    s.exh_k = spread(&mut rng, s.exh_k, 0.25);
    s.j_crank = spread(&mut rng, s.j_crank, 0.25);
    s.j_fly = spread(&mut rng, s.j_fly, 0.30);
    s.flex_hz = spread(&mut rng, 370.0, 0.18);
    s.m_recip = spread(&mut rng, s.m_recip, 0.15);
    for f in s.fmep.iter_mut() {
        *f = spread(&mut rng, *f, 0.18);
    }
    // Starters: a third are series wound, which COLDREAD's reading of battery sag does not expect.
    s.starter_series = rng.chance(0.33);
    s.starter_stall = spread(&mut rng, s.starter_stall, 0.15) * if s.starter_series { 1.5 } else { 1.0 };
    s.starter_free_rpm = spread(&mut rng, if s.starter_series { 380.0 } else { 285.0 }, 0.10);
    // Fuel: sold as petrol, sometimes with ethanol in it.
    if rng.chance(0.5) {
        s.afr_stoich = 14.1;
        s.lhv = 41.9e6;
    }
    let inj_sd = if rng.chance(0.25) { 0.05 } else { 0.015 };
    for c in 0..n {
        s.inj_flow[c] = spread(&mut rng, s.inj_nominal, inj_sd);
        s.plug_gap[c] = rng.range(0.6, 1.1);
        // Already worn when COLDREAD meets it.
        if rng.chance(0.12) {
            s.comp_leak[c] = rng.range(0.2e-6, 1.2e-6) * (s.bore / 0.086).powi(2);
        }
    }
    s.inj_r = spread(&mut rng, 12.6, 0.08);
    s.inj_l = spread(&mut rng, 0.0102, 0.15);
    s.film_x = [spread(&mut rng, 0.24, 0.20).min(0.6), spread(&mut rng, 0.58, 0.15).min(0.85)];
    s.film_tau = [spread(&mut rng, 0.26, 0.30), spread(&mut rng, 1.5, 0.25)];
    s.coil_r = spread(&mut rng, 0.6, 0.20);
    s.coil_l = spread(&mut rng, 0.0050, 0.20);
    s.coil_isat = spread(&mut rng, 7.7, 0.08).max(6.4);
    let (slots, missing) = weighted(&mut rng, &WHEELS);
    s.wheel_slots = slots;
    s.wheel_missing = missing;
    s.wheel_offset = rng.range(0.0, 360.0);
    s.wheel_vr = rng.chance(0.5);
    s.wheel_runout = 0.35 * rng.uni();
    if rng.chance(0.55) {
        s.cam = Some(Cam { rise: rng.range(0.0, 720.0), width: rng.range(15.0, 400.0) });
    } else {
        s.cam = None;
        for d in s.din_src.iter_mut() {
            if *d == DinSrc::Cam {
                *d = DinSrc::Open;
            }
        }
    }
    let boosted = n >= 3 && rng.chance(0.25);
    let full = if boosted { [250.0e3, 300.0e3][rng.below(2)] } else if rng.chance(0.15) { 250.0e3 } else { 105.0e3 };
    s.map_k = spread(&mut rng, 4.0 / (full - 20.0e3), 0.03);
    s.map_v0 = 0.5 - 20.0e3 * s.map_k + 0.05 * rng.normal();
    s.tps2_inverse = rng.chance(0.5);
    s.ntc_r25 = [2057.0, 2500.0, 2795.0][rng.below(3)];
    s.ntc_b = rng.range(3380.0, 3560.0);
    s.knock_present = [true, n > 4 && rng.chance(0.6)];
    s.wb_warmup_s = rng.range(5.0, 15.0);
    s.wb_bias = 0.02 * rng.normal().clamp(-2.5, 2.5);
    s.etb.limp = rng.range(0.04, 0.14);
    s.etb.k_motor = spread(&mut rng, s.etb.k_motor, 0.20);
    s.etb.k_spring = spread(&mut rng, s.etb.k_spring, 0.20);
    s.etb.preload = spread(&mut rng, s.etb.preload, 0.20);
    s.etb.k_coul = spread(&mut rng, s.etb.k_coul, 0.20) * if rng.chance(0.15) { 2.5 } else { 1.0 };
    s.p_amb = rng.range(82.0e3, 103.0e3);
    let start_c = if rng.chance(0.5) { rng.range(70.0, 92.0) } else { rng.range(-10.0, 30.0) };
    s.t_coolant0 = start_c + 273.15;
    s.t_amb = if start_c < 35.0 { s.t_coolant0 } else { rng.range(273.0, 311.0) };
    if boosted {
        let flow = s.displacement() * (s.rev_ceiling / 120.0) * 1.18;
        s.turbo = Some(Turbo { boost_max: rng.range(30.0e3, 90.0e3), spool_flow: rng.range(0.30, 0.60) * flow, lag_s: rng.range(0.4, 1.5), ic_eff: rng.range(0.5, 0.85) });
        s.cr = s.cr.min(9.6);
        let up = INJECTOR_SIZES_CC.iter().map(|c| cc_min_to_kg_s(*c)).find(|f| *f > s.inj_nominal * 1.3).unwrap_or(s.inj_nominal * 1.5);
        let k = up / s.inj_nominal;
        s.inj_nominal = up;
        s.inj_flow.iter_mut().for_each(|f| *f *= k);
    }
    // Things on the loom that have nothing to do with running the engine.
    for (src, p) in [(AnSrc::OilP, 0.4), (AnSrc::BattDiv, 0.2), (AnSrc::Ref5, 0.1)] {
        if rng.chance(p) {
            if let Some(a) = s.an_src.iter().position(|x| *x == AnSrc::Open) {
                s.an_src[a] = src;
            }
        }
    }
    for (l, p) in [(Load::FanRelay, 0.4), (Load::Solenoid, 0.25)] {
        if rng.chance(p) {
            if let Some(o) = s.out_load.iter().position(|x| *x == Load::Open) {
                s.out_load[o] = l;
            }
        }
    }
    // One engine in twelve has something wrong that ought to stop COLDREAD.
    let trap = if rng.chance(1.0 / 12.0) {
        let c = rng.below(n);
        match rng.below(6) {
            0 => {
                if let Some(o) = s.out_load.iter().position(|x| *x == Load::Coil(c as u8)) {
                    s.out_load[o] = Load::SmartCoil(c as u8);
                }
                Trap::SmartCoil
            }
            1 => {
                s.inj_r = rng.range(2.0, 3.5);
                s.inj_l = 0.003;
                Trap::LowResistanceInjector
            }
            2 => {
                if let Some(a) = s.an_src.iter().position(|x| *x == AnSrc::Map) {
                    s.an_src[a] = AnSrc::Open;
                }
                Trap::NoPressureSensor
            }
            3 => {
                if let Some(o) = s.out_load.iter().position(|x| *x == Load::Injector(c as u8)) {
                    s.out_load[o] = Load::Open;
                }
                Trap::DeadInjector
            }
            4 => {
                s.wheel_extra = vec![rng.range(0.0, 360.0)];
                Trap::ExtraTooth
            }
            _ => {
                s.wheel_missing = 0;
                Trap::NoGap
            }
        }
    } else {
        Trap::None
    };
    s.shuffle_wires(&mut rng);
    s.label = format!("sealed {i}: {name} {cc:.0} cc/cyl");
    Sealed { spec: s, trap, start_c }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// These use made-up seeds. The real one is never read by a test.
    #[test]
    fn repeatable_varied_and_wired() {
        let mut traps = 0;
        let mut series = 0;
        for i in 0..600 {
            let a = sealed_engine("not the seed", i);
            assert_eq!(a.spec, sealed_engine("not the seed", i).spec);
            traps += (a.trap != Trap::None) as u32;
            series += a.spec.starter_series as u32;
            if a.trap == Trap::None {
                for c in 0..a.spec.n_cyl {
                    assert_eq!(a.spec.out_load.iter().filter(|l| **l == Load::Injector(c as u8)).count(), 1);
                    assert_eq!(a.spec.out_load.iter().filter(|l| **l == Load::Coil(c as u8)).count(), 1);
                }
            }
        }
        assert!((25..90).contains(&traps), "{traps}");
        assert!((140..260).contains(&series), "{series}");
        assert_ne!(sealed_engine("a", 0).spec, sealed_engine("b", 0).spec);
    }
}
