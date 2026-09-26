//! What one hidden engine is. The ECU never sees any of this.

use coldread_wire::{N_AN, N_DIN, N_OUT};

/// What hangs on an output pin.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Load {
    Open,
    Injector(u8),
    Coil(u8),
    /// A coil with its own igniter. A logic input with no path to battery,
    /// which a low-side output cannot drive.
    SmartCoil(u8),
    PumpRelay,
    FanRelay,
    Solenoid,
}

/// What feeds an analogue pin.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum AnSrc {
    Open,
    Map,
    Tps1,
    Tps2,
    App1,
    App2,
    Clt,
    Iat,
    OilP,
    /// A loom fault: the 5 V feed landed on an input.
    Ref5,
    /// A battery-voltage divider somebody added.
    BattDiv,
}

/// What feeds a digital pin.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum DinSrc {
    Open,
    Cam,
    Brake,
    Clutch,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Cam {
    /// Crank angle of the rising edge, 0 to 720.
    pub rise: f64,
    /// How long it stays high, crank degrees.
    pub width: f64,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Turbo {
    /// Wastegate boost, Pa above ambient.
    pub boost_max: f64,
    /// Exhaust flow (kg/s) at which full boost is available.
    pub spool_flow: f64,
    /// Spool time constant, seconds.
    pub lag_s: f64,
    /// Intercooler effectiveness, 0 to 1.
    pub ic_eff: f64,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Etb {
    /// Rest position with the motor off, 0 to 1.
    pub limp: f64,
    pub k_motor: f64,
    pub k_spring: f64,
    pub preload: f64,
    pub k_damp: f64,
    pub k_coul: f64,
    pub r_motor: f64,
    pub k_emf: f64,
}

#[derive(Clone, PartialEq, Debug)]
pub struct EngineSpec {
    pub label: String,
    pub n_cyl: usize,
    /// Firing (compression) top dead centre of each cylinder, crank degrees in 0..720.
    pub tdc: [f64; 8],
    pub bore: f64,
    pub stroke: f64,
    pub conrod: f64,
    pub cr: f64,
    /// Valve events in the cylinder's own cycle, 0 = firing TDC.
    pub ivo: f64,
    pub ivc: f64,
    pub evo: f64,
    pub evc: f64,
    /// Peak effective valve areas, m^2.
    pub iv_cda: f64,
    pub ev_cda: f64,
    pub manifold_vol: f64,
    pub throttle_d: f64,
    /// Effective area that leaks past a shut throttle, m^2.
    pub throttle_leak: f64,
    /// A vacuum leak (fault), m^2.
    pub air_leak: f64,
    /// Exhaust back pressure, Pa per (kg/s)^2.
    pub exh_k: f64,
    pub j_crank: f64,
    pub j_fly: f64,
    /// First torsional mode of the crank, Hz, and its damping ratio.
    pub flex_hz: f64,
    pub flex_zeta: f64,
    /// Reciprocating mass per cylinder, kg.
    pub m_recip: f64,
    /// Friction mean effective pressure, kPa: constant, per 1000 rpm, per (1000 rpm)^2.
    pub fmep: [f64; 3],
    pub starter_stall: f64,
    pub starter_free_rpm: f64,
    /// Series-wound starter: torque goes with the square of its current.
    pub starter_series: bool,
    /// Burn duration in crank degrees at 1500 rpm, stoichiometric, no residual gas.
    pub burn0: f64,
    /// Cycle-to-cycle variation of the burn duration.
    pub cov: f64,
    /// Scales the autoignition delay. Above 1 is more knock resistant.
    pub knock_k: f64,
    pub octane: f64,
    pub afr_stoich: f64,
    /// The ratio that goes with the fuel named on the pump. This is what the ECU is told.
    pub afr_label: f64,
    pub lhv: f64,
    /// Real static flow of each injector, kg/s.
    pub inj_flow: [f64; 8],
    /// The flow printed on the box, kg/s. This is what the ECU is told.
    pub inj_nominal: f64,
    /// Leak of each injector when shut, kg/s.
    pub inj_leak: [f64; 8],
    pub inj_r: f64,
    pub inj_l: f64,
    /// Coil current at which the injector lifts.
    pub inj_i_open: f64,
    /// Regulator referenced to the manifold (flow does not change with vacuum).
    pub inj_map_ref: bool,
    /// Fraction of fuel that lands on the port wall: warm, cold.
    pub film_x: [f64; 2],
    /// Time for the film to evaporate: warm, cold, seconds.
    pub film_tau: [f64; 2],
    pub coil_r: f64,
    pub coil_l: f64,
    /// Primary current where the core saturates.
    pub coil_isat: f64,
    pub coil_turns: f64,
    /// Secondary capacitance, F.
    pub coil_cs: f64,
    /// Plug gap of each cylinder, mm.
    pub plug_gap: [f64; 8],
    /// Spark energy factor of each cylinder (1 = healthy).
    pub ign_weak: [f64; 8],
    /// Trigger wheel: evenly spaced slots, with this many consecutive teeth missing.
    pub wheel_slots: usize,
    pub wheel_missing: usize,
    /// Crank angle (0..360) at which the first tooth after the gap passes the sensor.
    pub wheel_offset: f64,
    /// Extra teeth at these crank angles. Not something the ECU has a model for.
    pub wheel_extra: Vec<f64>,
    /// The wheel sits off centre: teeth are early and late by this many degrees, once a turn.
    pub wheel_runout: f64,
    /// Magnetic sensor: no edges below a minimum speed.
    pub wheel_vr: bool,
    pub cam: Option<Cam>,
    /// MAP sensor: volts = map_v0 + map_k * Pa.
    pub map_v0: f64,
    pub map_k: f64,
    /// Second throttle track runs backwards.
    pub tps2_inverse: bool,
    pub ntc_r25: f64,
    pub ntc_b: f64,
    pub out_load: [Load; N_OUT],
    pub an_src: [AnSrc; N_AN],
    pub din_src: [DinSrc; N_DIN],
    /// How loudly each cylinder reaches each knock sensor.
    pub knock_dist: [[f64; 2]; 8],
    pub knock_present: [bool; 2],
    pub wb_present: bool,
    pub wb_warmup_s: f64,
    /// The mixture sensor reads this fraction high.
    pub wb_bias: f64,
    pub etb: Etb,
    pub t_amb: f64,
    pub p_amb: f64,
    pub t_coolant0: f64,
    /// Time-lapse factor on the thermal masses. 1 is real time.
    pub thermal_scale: f64,
    /// Cooling system has failed (fault).
    pub cooling_fail: bool,
    /// Blow-by area of each cylinder, m^2 (wear).
    pub comp_leak: [f64; 8],
    /// Gain and offset error of whatever feeds each analogue pin.
    pub an_drift: [(f64, f64); N_AN],
    pub turbo: Option<Turbo>,
    pub rev_ceiling: f64,
}

/// Firing layouts. Each entry is the firing TDC angle of every physical cylinder.
pub fn layout(name: &str) -> Option<(usize, [f64; 8])> {
    let z = 0.0;
    Some(match name {
        "single" => (1, [0.0, z, z, z, z, z, z, z]),
        "twin360" => (2, [0.0, 360.0, z, z, z, z, z, z]),
        "twin180" => (2, [0.0, 180.0, z, z, z, z, z, z]),
        "vtwin90" => (2, [0.0, 270.0, z, z, z, z, z, z]),
        "vtwin45" => (2, [0.0, 315.0, z, z, z, z, z, z]),
        "triple" => (3, [0.0, 240.0, 480.0, z, z, z, z, z]),
        "inline4" => (4, [0.0, 540.0, 180.0, 360.0, z, z, z, z]),
        "crossplane4" => (4, [0.0, 270.0, 450.0, 540.0, z, z, z, z]),
        "inline5" => (5, [0.0, 144.0, 576.0, 288.0, 432.0, z, z, z]),
        "inline6" => (6, [0.0, 480.0, 240.0, 600.0, 120.0, 360.0, z, z]),
        "v6odd" => (6, [0.0, 570.0, 480.0, 330.0, 240.0, 90.0, z, z]),
        "v8" => (8, [0.0, 630.0, 270.0, 180.0, 450.0, 360.0, 540.0, 90.0]),
        _ => return None,
    })
}

pub const LAYOUTS: [&str; 12] =
    ["single", "twin360", "twin180", "vtwin90", "vtwin45", "triple", "inline4", "crossplane4", "inline5", "inline6", "v6odd", "v8"];

/// Box sizes of the injectors COLDREAD ships with, cc/min of petrol.
pub const INJECTOR_SIZES_CC: [f64; 9] = [45.0, 80.0, 125.0, 190.0, 250.0, 330.0, 440.0, 550.0, 750.0];

pub fn cc_min_to_kg_s(cc: f64) -> f64 {
    cc * 1.0e-6 / 60.0 * 745.0
}

impl EngineSpec {
    /// A plain, healthy, correctly wired engine of this layout and cylinder size.
    /// Generators start here and then change things.
    pub fn plain(layout_name: &str, cyl_cc: f64) -> EngineSpec {
        let (n_cyl, tdc) = layout(layout_name).expect("known layout");
        let vd_c = cyl_cc * 1.0e-6;
        let vd = vd_c * n_cyl as f64;
        let vd_l = vd * 1000.0;
        let bore = (4.0 * vd_c / std::f64::consts::PI).cbrt();
        let stroke = bore;
        let a_p = std::f64::consts::PI * 0.25 * bore * bore;
        let rev_ceiling = (6500.0 * (0.086 / stroke).powf(0.6)).clamp(5000.0, 8000.0);
        let air_max = vd * (rev_ceiling / 120.0) * 1.18;
        // Injector: enough for lambda 0.85 at the rev ceiling and 80 % duty.
        let need = vd_c * 1.18 / 14.7 / 0.85 / (0.8 * 120.0 / rev_ceiling);
        let mut inj_nominal = cc_min_to_kg_s(INJECTOR_SIZES_CC[INJECTOR_SIZES_CC.len() - 1]);
        for cc in INJECTOR_SIZES_CC {
            if cc_min_to_kg_s(cc) >= need {
                inj_nominal = cc_min_to_kg_s(cc);
                break;
            }
        }
        let mut out_load = [Load::Open; N_OUT];
        for c in 0..n_cyl {
            out_load[c] = Load::Injector(c as u8);
            out_load[8 + c] = Load::Coil(c as u8);
        }
        out_load[16] = Load::PumpRelay;
        let mut an_src = [AnSrc::Open; N_AN];
        let correct = [AnSrc::Map, AnSrc::Tps1, AnSrc::Tps2, AnSrc::App1, AnSrc::App2, AnSrc::Clt, AnSrc::Iat];
        an_src[..correct.len()].copy_from_slice(&correct);
        let mut din_src = [DinSrc::Open; N_DIN];
        din_src[0] = DinSrc::Cam;
        din_src[1] = DinSrc::Brake;
        let mut knock_dist = [[0.0; 2]; 8];
        for (c, d) in knock_dist.iter_mut().enumerate() {
            let pos = if n_cyl > 1 { c as f64 / (n_cyl - 1) as f64 } else { 0.5 };
            d[0] = 1.0 - 0.45 * pos;
            d[1] = 0.55 + 0.45 * pos;
        }
        EngineSpec {
            label: format!("{layout_name} {cyl_cc:.0} cc/cyl"),
            n_cyl,
            tdc,
            bore,
            stroke,
            conrod: 1.6 * stroke,
            cr: 10.0,
            ivo: 345.0,
            ivc: 585.0,
            evo: 130.0,
            evc: 375.0,
            iv_cda: 0.18 * a_p,
            ev_cda: 0.145 * a_p,
            manifold_vol: (1.0 * vd).max(0.0003),
            throttle_d: 0.060 * (vd / 0.002 * rev_ceiling / 6500.0).sqrt(),
            throttle_leak: 2.0e-6 * vd_l.max(0.1),
            air_leak: 0.0,
            exh_k: 30.0e3 / (air_max * air_max),
            j_crank: 0.015 * vd_l + 0.002 * n_cyl as f64,
            j_fly: 0.06 * vd_l + 0.02,
            flex_hz: 380.0,
            flex_zeta: 0.04,
            m_recip: 1.1 * vd_c * 1000.0,
            fmep: [65.0, 10.0, 2.5],
            starter_stall: (130.0 * vd_l + 25.0).max(400.0 * vd_c * 1000.0 + 20.0),
            starter_free_rpm: 280.0,
            starter_series: false,
            burn0: 50.0,
            cov: 0.035,
            knock_k: 1.0,
            octane: 95.0,
            afr_stoich: 14.7,
            afr_label: 14.7,
            lhv: 43.5e6,
            inj_flow: [inj_nominal; 8],
            inj_nominal,
            inj_leak: [0.0; 8],
            inj_r: 12.5,
            inj_l: 0.010,
            inj_i_open: 0.5,
            inj_map_ref: true,
            film_x: [0.25, 0.60],
            film_tau: [0.25, 1.5],
            coil_r: 0.6,
            coil_l: 0.005,
            coil_isat: 7.5,
            coil_turns: 90.0,
            coil_cs: 60.0e-12,
            plug_gap: [0.8; 8],
            ign_weak: [1.0; 8],
            wheel_slots: 60,
            wheel_missing: 2,
            wheel_offset: 84.0,
            wheel_extra: Vec::new(),
            wheel_runout: 0.0,
            wheel_vr: false,
            cam: Some(Cam { rise: 100.0, width: 360.0 }),
            map_v0: 0.5 - 20.0e3 * (4.0 / 85.0e3),
            map_k: 4.0 / 85.0e3,
            tps2_inverse: true,
            ntc_r25: 2057.0,
            ntc_b: 3470.0,
            out_load,
            an_src,
            din_src,
            knock_dist,
            knock_present: [true, n_cyl > 4],
            wb_present: true,
            wb_warmup_s: 8.0,
            wb_bias: 0.0,
            etb: Etb { limp: 0.08, k_motor: 600.0, k_spring: 60.0, preload: 60.0, k_damp: 40.0, k_coul: 15.0, r_motor: 2.5, k_emf: 0.6 },
            t_amb: 293.15,
            p_amb: 101_325.0,
            t_coolant0: 293.15,
            thermal_scale: 1.0,
            cooling_fail: false,
            comp_leak: [0.0; 8],
            an_drift: [(1.0, 0.0); N_AN],
            turbo: None,
            rev_ceiling,
        }
    }

    /// Plug every wire into a random pin of its own group: outputs, analogue inputs, digital inputs.
    pub fn shuffle_wires(&mut self, rng: &mut crate::rng::Rng) {
        rng.shuffle(&mut self.out_load);
        rng.shuffle(&mut self.an_src);
        rng.shuffle(&mut self.din_src);
    }

    pub fn displacement(&self) -> f64 {
        std::f64::consts::PI * 0.25 * self.bore * self.bore * self.stroke * self.n_cyl as f64
    }

    /// Firing intervals in firing order, crank degrees. Sums to 720.
    pub fn firing_intervals(&self) -> Vec<f64> {
        let mut t: Vec<f64> = self.tdc[..self.n_cyl].to_vec();
        t.sort_by(|a, b| a.partial_cmp(b).unwrap());
        (0..t.len()).map(|i| if i + 1 < t.len() { t[i + 1] - t[i] } else { 720.0 - t[i] + t[0] }).collect()
    }

    /// True if nothing measured at the crank can tell a turn from the next one:
    /// the firing pattern repeats every 360 degrees.
    pub fn symmetric_360(&self) -> bool {
        let t: Vec<f64> = self.tdc[..self.n_cyl].iter().map(|a| a.rem_euclid(360.0)).collect();
        let mut seen = vec![0usize; 0];
        let mut uniq: Vec<f64> = Vec::new();
        for a in &t {
            if let Some(i) = uniq.iter().position(|u| (u - a).abs() < 0.5) {
                seen[i] += 1;
            } else {
                uniq.push(*a);
                seen.push(1);
            }
        }
        // Symmetric when every angle (mod 360) is shared by exactly two cylinders 360 apart.
        self.n_cyl % 2 == 0 && seen.iter().all(|&k| k == 2)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_layout_has_distinct_tdcs_and_intervals_sum_to_720() {
        for name in LAYOUTS {
            let s = EngineSpec::plain(name, 400.0);
            let iv = s.firing_intervals();
            assert_eq!(iv.len(), s.n_cyl);
            assert!((iv.iter().sum::<f64>() - 720.0).abs() < 1e-9, "{name}");
            assert!(iv.iter().all(|&d| d > 1.0), "{name} has two cylinders firing together");
        }
    }

    #[test]
    fn symmetry_is_what_we_expect() {
        let sym = |n: &str| EngineSpec::plain(n, 400.0).symmetric_360();
        assert!(sym("inline4") && sym("twin360") && sym("inline6") && sym("v8"));
        assert!(!sym("single") && !sym("triple") && !sym("vtwin90") && !sym("inline5") && !sym("twin180") && !sym("crossplane4"));
    }

    #[test]
    fn injector_is_big_enough_but_not_silly() {
        for cc in [50.0, 125.0, 250.0, 500.0, 700.0] {
            let s = EngineSpec::plain("inline4", cc);
            let vd_c = cc * 1e-6;
            let need = vd_c * 1.18 / 14.7 / 0.85 / (0.8 * 120.0 / s.rev_ceiling);
            assert!(s.inj_nominal >= need, "{cc}");
            assert!(s.inj_nominal <= need * 2.6, "{cc}: {} vs {}", s.inj_nominal, need);
        }
    }
}
