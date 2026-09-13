//! The judge: compares what the ECU believes with what the engine really is.
//!
//! Only benches and the app's REVEAL call this. It reads the hidden truth, so it
//! lives on the rig side and its results never flow back to the ECU.

use crate::Rig;
use coldread_ecu::probe::{AnRole, OutClass};
use coldread_ecu::Phase;
use coldread_wire::{N_AN, N_DIN, N_OUT};
use hidden_engine::{AnSrc, DinSrc, Load};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wire {
    Correct,
    Wrong,
    /// The ECU did not commit to anything for this wire.
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// Trigger wheel, cylinder count, firing angles and every coil and injector are right.
    Correct,
    /// It committed to something that is not true.
    Wrong,
    /// It stopped and said why.
    Refused,
    /// Still working it out.
    Unfinished,
}

#[derive(Clone, Debug)]
pub struct Verdict {
    pub outcome: Outcome,
    pub wheel_ok: bool,
    pub count_ok: bool,
    /// Signed error of each believed firing TDC, degrees (believed minus true).
    pub tdc_err: Vec<f64>,
    /// The ECU's own one-sigma claim.
    pub tdc_sigma: f64,
    /// Every TDC error is inside three of the ECU's own sigmas.
    pub tdc_within_claim: bool,
    /// True cylinder (0-based) behind each believed firing slot. None if no cylinder is near it.
    pub cyl_of_slot: Vec<Option<usize>>,
    pub coil_ok: Vec<bool>,
    pub inj_ok: Vec<bool>,
    pub out: [Wire; N_OUT],
    pub an: [Wire; N_AN],
    pub din: [Wire; N_DIN],
    pub what_is_wrong: Vec<String>,
}

fn wrap_signed(x: f64, m: f64) -> f64 {
    let r = x.rem_euclid(m);
    if r > 0.5 * m {
        r - m
    } else {
        r
    }
}

pub fn judge(rig: &Rig) -> Verdict {
    let ecu = &rig.ecu;
    let spec = rig.engine.spec();
    let w = ecu.wiring();
    let mut wrong: Vec<String> = Vec::new();

    // Output wires: what kind of load is on each pin.
    let mut out = [Wire::Unknown; N_OUT];
    for o in 0..N_OUT {
        let pulled = rig.human.pulled_out & (1 << o) != 0;
        let truth = if pulled { Load::Open } else { spec.out_load[o] };
        let want = match truth {
            Load::Open | Load::SmartCoil(_) => OutClass::Open,
            Load::Injector(_) => {
                if spec.inj_r < 8.0 {
                    OutClass::LowZ
                } else {
                    OutClass::Injector
                }
            }
            Load::Coil(_) => OutClass::Coil,
            Load::PumpRelay | Load::FanRelay => OutClass::Relay,
            Load::Solenoid => OutClass::Solenoid,
        };
        out[o] = match w.out[o].class {
            OutClass::Unknown => Wire::Unknown,
            c if c == want => Wire::Correct,
            _ => {
                wrong.push(format!("output {} believed {:?}, is {:?}", o + 1, w.out[o].class, truth));
                Wire::Wrong
            }
        };
    }

    // Analogue wires: what each pin is for.
    let mut an = [Wire::Unknown; N_AN];
    for a in 0..N_AN {
        let truth = spec.an_src[a];
        let role = w.an[a].role;
        let ok = match (role, truth) {
            (AnRole::Unknown, _) => None,
            (AnRole::Unused, AnSrc::Open) | (AnRole::Unused, AnSrc::Ref5) => Some(true),
            (AnRole::Map, AnSrc::Map) => Some(true),
            (AnRole::Throttle, AnSrc::Tps1) | (AnRole::Throttle, AnSrc::Tps2) => Some(true),
            (AnRole::Pedal, AnSrc::App1) | (AnRole::Pedal, AnSrc::App2) => Some(true),
            (AnRole::Temp, AnSrc::Clt) | (AnRole::Temp, AnSrc::Iat) => Some(true),
            (AnRole::Rising, AnSrc::OilP) => Some(true),
            (AnRole::Battery, AnSrc::BattDiv) => Some(true),
            _ => Some(false),
        };
        an[a] = match ok {
            None => Wire::Unknown,
            Some(true) => Wire::Correct,
            Some(false) => {
                wrong.push(format!("analogue {} believed {:?}, is {:?}", a + 1, role, truth));
                Wire::Wrong
            }
        };
    }

    // Digital wires: only a cam sensor is ever claimed.
    let mut din = [Wire::Unknown; N_DIN];
    for d in 0..N_DIN {
        let is_cam = spec.din_src[d] == DinSrc::Cam && spec.cam.is_some();
        if ecu.cam_din == d as u8 {
            din[d] = if is_cam { Wire::Correct } else { Wire::Wrong };
            if !is_cam {
                wrong.push(format!("digital {} believed cam, is {:?}", d + 1, spec.din_src[d]));
            }
        } else if ecu.n_cyl > 0 && !is_cam && ecu.methods.spark_gap {
            // Having watched it through the whole wake-up and not called it a cam is a correct "nothing".
            din[d] = Wire::Correct;
        }
    }

    let mut v = Verdict {
        outcome: Outcome::Unfinished,
        wheel_ok: false,
        count_ok: false,
        tdc_err: Vec::new(),
        tdc_sigma: ecu.sigma_tdc as f64,
        tdc_within_claim: false,
        cyl_of_slot: Vec::new(),
        coil_ok: Vec::new(),
        inj_ok: Vec::new(),
        out,
        an,
        din,
        what_is_wrong: Vec::new(),
    };

    if ecu.phase == Phase::Refused {
        v.outcome = Outcome::Refused;
        v.what_is_wrong = wrong;
        return v;
    }
    if ecu.n_cyl == 0 || !ecu.crank.learned() {
        v.what_is_wrong = wrong;
        return v;
    }

    v.wheel_ok = ecu.crank.slots as usize == spec.wheel_slots && ecu.crank.missing as usize == spec.wheel_missing && spec.wheel_extra.is_empty();
    if !v.wheel_ok {
        wrong.push(format!("wheel believed {}-{}, is {}-{}", ecu.crank.slots, ecu.crank.missing, spec.wheel_slots, spec.wheel_missing));
    }
    v.count_ok = ecu.n_cyl == spec.n_cyl;
    if !v.count_ok {
        wrong.push(format!("believed {} cylinders, has {}", ecu.n_cyl, spec.n_cyl));
    }

    // Line the ECU's own 720-degree frame up with the real crank.
    let pitch = ecu.crank.pitch() as f64;
    let ecu_deg = (ecu.crank.pos_at(rig.last_in.t) * pitch).rem_euclid(720.0);
    let frame0 = (rig.engine.truth().theta - ecu_deg).rem_euclid(720.0);
    let mut structure_ok = v.wheel_ok && v.count_ok;
    let mut within = true;
    for s in 0..ecu.n_cyl {
        let believed = (ecu.slot_x[s] * pitch + frame0).rem_euclid(720.0);
        let mut best: Option<(f64, usize)> = None;
        for c in 0..spec.n_cyl {
            let e = wrap_signed(believed - spec.tdc[c], 720.0);
            if best.map_or(true, |b| e.abs() < b.0.abs()) {
                best = Some((e, c));
            }
        }
        let (err, cyl) = best.unwrap();
        v.tdc_err.push(err);
        let near = err.abs() < 30.0;
        v.cyl_of_slot.push(if near { Some(cyl) } else { None });
        if !near {
            structure_ok = false;
            wrong.push(format!("slot {} is {:.0} degrees from any real firing TDC", s + 1, err));
        }
        if err.abs() > 3.0 * v.tdc_sigma {
            within = false;
        }
        let coil_pin = ecu.coil_of[s] as usize;
        let inj_pin = ecu.inj_of[s] as usize;
        let coil_ok = near && coil_pin < N_OUT && spec.out_load[coil_pin] == Load::Coil(cyl as u8);
        let inj_ok = near && inj_pin < N_OUT && spec.out_load[inj_pin] == Load::Injector(cyl as u8);
        if coil_pin < N_OUT && !coil_ok {
            wrong.push(format!("coil on output {} believed to fire slot {}, which is cylinder {:?}; it is {:?}", coil_pin + 1, s + 1, if near { Some(cyl + 1) } else { None }, spec.out_load[coil_pin]));
        }
        if inj_pin < N_OUT && !inj_ok {
            wrong.push(format!("injector on output {} believed to feed slot {}, which is cylinder {:?}; it is {:?}", inj_pin + 1, s + 1, if near { Some(cyl + 1) } else { None }, spec.out_load[inj_pin]));
        }
        v.coil_ok.push(coil_ok);
        v.inj_ok.push(inj_ok);
    }
    v.tdc_within_claim = within;
    let coils_known = ecu.coil_of[..ecu.n_cyl].iter().all(|&o| (o as usize) < N_OUT);
    let inj_known = ecu.inj_of[..ecu.n_cyl].iter().all(|&o| (o as usize) < N_OUT);
    let maps_ok = v.coil_ok.iter().all(|&b| b) && v.inj_ok.iter().all(|&b| b);
    v.outcome = if !structure_ok || (coils_known && inj_known && !maps_ok) || (coils_known && !v.coil_ok.iter().all(|&b| b)) {
        Outcome::Wrong
    } else if coils_known && inj_known && ecu.confirmed {
        Outcome::Correct
    } else {
        Outcome::Unfinished
    };
    v.what_is_wrong = wrong;
    v
}
