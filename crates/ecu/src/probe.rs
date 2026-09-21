//! Wake-up step 1: feel the wires.
//!
//! Everything here is done with the engine still. No output is ever closed against
//! a load for longer than it takes the current to reach `hw::NO_SPARK_MA`, which is
//! too little energy for any ignition coil to arc. Order:
//!
//! 1. Analogue inputs: read each pin with its pull-up off, then on. The pair of
//!    voltages gives the source resistance, which sorts pins into open, thermistor,
//!    potentiometer, powered sensor, or shorted to the rail.
//! 2. Outputs, DC: a 20 mA test sink on every output gives the load resistance.
//! 3. Outputs, AC: each low-resistance load gets one current-limited pulse. Time to
//!    100 mA gives inductance. Resistance and inductance together tell a coil
//!    primary from an injector (US 11,268,471 uses the current pattern to tell
//!    injector types apart; this is the simpler cousin).
//! 4. Throttle: the motor is swept shut, open and back. Inputs that follow it are
//!    the throttle position tracks. The duty needed to hold each position is kept
//!    as a straight line for the position loop.

use coldread_wire::{hw, EcuIn, EcuOut, Micros, OutCmd, OutMode, N_AN, N_OUT};
use libm::{fabsf, logf};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AnClass {
    Unknown,
    /// Nothing connected.
    Open,
    /// A resistance to ground: a temperature sender.
    Thermistor,
    /// A few kilohms of source resistance: a potentiometer track.
    Pot,
    /// A stiff voltage: a powered sensor.
    Active,
    /// Sitting on the 5 V rail.
    Rail,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AnRole {
    Unknown,
    Unused,
    Map,
    Throttle,
    Pedal,
    Temp,
    /// Rises when the engine turns and does not pulse: oil pressure or similar.
    Rising,
    /// Follows the battery.
    Battery,
}

#[derive(Clone, Copy, Debug)]
pub struct AnPin {
    pub class: AnClass,
    pub role: AnRole,
    /// 0 to 1.
    pub conf: f32,
    pub v_off: f32,
    pub v_on: f32,
    /// Source resistance, ohms.
    pub r_src: f32,
    /// Voltage at rest after key-on, in the pull-up state the pin is left in.
    pub v_rest: f32,
    /// Throttle: volts shut and open. Pedal: volts at rest and the most seen.
    pub lo: f32,
    pub hi: f32,
}

impl AnPin {
    pub const NEW: AnPin = AnPin { class: AnClass::Unknown, role: AnRole::Unknown, conf: 0.0, v_off: 0.0, v_on: 0.0, r_src: 0.0, v_rest: 0.0, lo: 0.0, hi: 0.0 };
    /// Position along its travel, 0 to 1.
    pub fn frac(&self, v: f32) -> f32 {
        let span = self.hi - self.lo;
        if fabsf(span) < 0.05 {
            0.0
        } else {
            ((v - self.lo) / span).clamp(-0.05, 1.05)
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum OutClass {
    Unknown,
    Open,
    Coil,
    Injector,
    /// A low-resistance injector. Not the supplied part; needs a peak-and-hold driver.
    LowZ,
    Relay,
    Solenoid,
    /// Draws current but fits no class.
    Odd,
}

#[derive(Clone, Copy, Debug)]
pub struct OutPin {
    pub class: OutClass,
    pub conf: f32,
    pub r: f32,
    /// Henries. 0 if not measured.
    pub l: f32,
}

impl OutPin {
    pub const NEW: OutPin = OutPin { class: OutClass::Unknown, conf: 0.0, r: 0.0, l: 0.0 };
}

#[derive(Clone, Copy, Debug)]
pub struct EtbCal {
    pub ok: bool,
    /// Analogue pins that follow the throttle. 255 = none.
    pub pins: [u8; 2],
    /// Rest position with the motor off, 0 to 1.
    pub limp: f32,
    /// Duty that holds position u: hold0 + hold1 * u (above the rest position).
    pub hold0: f32,
    pub hold1: f32,
}

#[derive(Clone, Debug)]
pub struct Wiring {
    pub an: [AnPin; N_AN],
    pub out: [OutPin; N_OUT],
    pub etb: EtbCal,
    pub inj: [u8; 8],
    pub n_inj: u8,
    pub coil: [u8; 8],
    pub n_coil: u8,
    /// Bit n: output n looks like a relay. All of them are switched on when the engine
    /// is to run, because one of them is the fuel pump and the rest are harmless.
    pub relays: u32,
    pub n_lowz: u8,
    /// Pull-up mask to leave on.
    pub pullups: u16,
}

impl Wiring {
    pub const NEW: Wiring = Wiring {
        an: [AnPin::NEW; N_AN],
        out: [OutPin::NEW; N_OUT],
        etb: EtbCal { ok: false, pins: [255; 2], limp: 0.0, hold0: 0.0, hold1: 0.0 },
        inj: [255; 8],
        n_inj: 0,
        coil: [255; 8],
        n_coil: 0,
        relays: 0,
        n_lowz: 0,
        pullups: 0,
    };
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Stage {
    Settle,
    AnOff,
    AnOnSettle,
    AnOn,
    SinkSettle,
    Sink,
    Pulse,
    EtbRest,
    EtbShut,
    EtbUp,
    EtbHold,
    EtbDown,
    Done,
}

const RAMP_PTS: usize = 48;

#[derive(Clone, Debug)]
pub struct Probe {
    stage: Stage,
    t0: Micros,
    acc_an: [f32; N_AN],
    acc_out: [f32; N_OUT],
    n: u32,
    cur: usize,
    seq0: u8,
    pulse_on: Micros,
    v_shut: [f32; N_AN],
    v_open: [f32; N_AN],
    ramp_duty: [f32; 2 * RAMP_PTS],
    ramp_v: [[f32; N_AN]; 2 * RAMP_PTS],
    ramp_n: usize,
    pub wiring: Wiring,
}

impl Default for Probe {
    fn default() -> Self {
        Probe::new()
    }
}

fn conf_from_margin(x: f32, boundary: f32) -> f32 {
    // Distance from a class boundary on a log scale. 30 % away counts as certain.
    (fabsf(logf(x.max(1.0e-6) / boundary)) / 0.26).clamp(0.0, 1.0)
}

impl Probe {
    pub const fn new() -> Probe {
        Probe {
            stage: Stage::Settle,
            t0: 0,
            acc_an: [0.0; N_AN],
            acc_out: [0.0; N_OUT],
            n: 0,
            cur: 0,
            seq0: 0,
            pulse_on: 0,
            v_shut: [0.0; N_AN],
            v_open: [0.0; N_AN],
            ramp_duty: [0.0; 2 * RAMP_PTS],
            ramp_v: [[0.0; N_AN]; 2 * RAMP_PTS],
            ramp_n: 0,
            wiring: Wiring::NEW,
        }
    }

    pub fn done(&self) -> bool {
        self.stage == Stage::Done
    }

    /// Rough progress, 0 to 1, for the display.
    pub fn progress(&self) -> f32 {
        match self.stage {
            Stage::Settle => 0.02,
            Stage::AnOff | Stage::AnOnSettle | Stage::AnOn => 0.1,
            Stage::SinkSettle | Stage::Sink => 0.2,
            Stage::Pulse => 0.25 + 0.2 * self.cur as f32 / N_OUT as f32,
            Stage::EtbRest | Stage::EtbShut => 0.5,
            Stage::EtbUp => 0.65,
            Stage::EtbHold => 0.8,
            Stage::EtbDown => 0.9,
            Stage::Done => 1.0,
        }
    }

    fn enter(&mut self, s: Stage, now: Micros) {
        self.stage = s;
        self.t0 = now;
        self.n = 0;
        self.acc_an = [0.0; N_AN];
        self.acc_out = [0.0; N_OUT];
    }

    fn next_pulse(&mut self, from: usize, inp: &EcuIn) -> bool {
        for o in from..N_OUT {
            if self.wiring.out[o].class == OutClass::Unknown {
                self.cur = o;
                self.seq0 = inp.out_trip_seq[o];
                self.pulse_on = inp.t + 500;
                return true;
            }
        }
        false
    }

    /// One tick. Writes this step's commands into `out`.
    pub fn step(&mut self, inp: &EcuIn, out: &mut EcuOut) {
        let now = inp.t;
        let el = now.saturating_sub(self.t0);
        out.pullups = self.wiring.pullups;
        match self.stage {
            Stage::Settle => {
                out.pullups = 0;
                if el > 20_000 {
                    self.enter(Stage::AnOff, now);
                }
            }
            Stage::AnOff => {
                out.pullups = 0;
                for a in 0..N_AN {
                    self.acc_an[a] += inp.an_v[a];
                }
                self.n += 1;
                if el > 5_000 {
                    for a in 0..N_AN {
                        self.wiring.an[a].v_off = self.acc_an[a] / self.n as f32;
                    }
                    self.enter(Stage::AnOnSettle, now);
                }
            }
            Stage::AnOnSettle => {
                out.pullups = 0x0FFF;
                if el > 15_000 {
                    self.enter(Stage::AnOn, now);
                }
            }
            Stage::AnOn => {
                out.pullups = 0x0FFF;
                for a in 0..N_AN {
                    self.acc_an[a] += inp.an_v[a];
                }
                self.n += 1;
                if el > 5_000 {
                    let mut mask = 0u16;
                    for a in 0..N_AN {
                        let p = &mut self.wiring.an[a];
                        p.v_on = self.acc_an[a] / self.n as f32;
                        let (off, on) = (p.v_off, p.v_on);
                        let head = (hw::VREF - on).max(1.0e-3);
                        if off > 4.9 {
                            p.class = AnClass::Rail;
                            p.conf = 0.99;
                            p.role = AnRole::Unused;
                        } else if off < 0.06 && on > 4.9 {
                            p.class = AnClass::Open;
                            p.conf = 0.99;
                            p.role = AnRole::Unused;
                            mask |= 1 << a;
                        } else if off < 0.06 {
                            p.class = AnClass::Thermistor;
                            p.r_src = hw::PULLUP_OHM * on / head;
                            p.conf = 0.99 * conf_from_margin(on, 4.9).max(conf_from_margin(off.max(0.001), 0.06));
                            p.role = AnRole::Temp;
                            mask |= 1 << a;
                        } else {
                            p.r_src = (hw::PULLUP_OHM * (on - off) / head).max(0.0);
                            p.class = if p.r_src < 400.0 { AnClass::Active } else { AnClass::Pot };
                            p.conf = 0.99 * conf_from_margin(p.r_src.max(1.0), 400.0);
                        }
                    }
                    self.wiring.pullups = mask;
                    self.enter(Stage::SinkSettle, now);
                }
            }
            Stage::SinkSettle => {
                out.out = [OutCmd::SINK; N_OUT];
                if el > 5_000 {
                    self.enter(Stage::Sink, now);
                }
            }
            Stage::Sink => {
                out.out = [OutCmd::SINK; N_OUT];
                for o in 0..N_OUT {
                    self.acc_out[o] += inp.out_dv[o];
                }
                self.n += 1;
                if el > 5_000 {
                    for o in 0..N_OUT {
                        let dv = self.acc_out[o] / self.n as f32;
                        let r = dv / hw::SINK_A;
                        let p = &mut self.wiring.out[o];
                        p.r = r;
                        if dv > 0.85 * inp.vbatt {
                            p.class = OutClass::Open;
                            p.conf = 0.99;
                        } else if r > 45.0 {
                            p.class = OutClass::Relay;
                            p.conf = 0.99 * conf_from_margin(r, 45.0);
                        } else if r > 20.0 {
                            p.class = OutClass::Solenoid;
                            p.conf = 0.99 * conf_from_margin(r, 45.0).min(conf_from_margin(r, 20.0));
                        }
                    }
                    self.enter(Stage::Pulse, now);
                    if !self.next_pulse(0, inp) {
                        self.enter(Stage::EtbRest, now);
                    }
                }
            }
            Stage::Pulse => {
                let o = self.cur;
                let window = crate::told::pins::PROBE_WINDOW_US;
                out.out[o] = OutCmd { mode: OutMode::Drive, on_at: self.pulse_on, off_at: self.pulse_on + window, trip_ma: hw::NO_SPARK_MA, cut_on_trip: true };
                let tripped = inp.out_trip_seq[o] != self.seq0;
                if tripped || now > self.pulse_on + window + 300 {
                    let p = &mut self.wiring.out[o];
                    let i = hw::NO_SPARK_MA as f32 * 1.0e-3;
                    if tripped {
                        let v = inp.vbatt - hw::SWITCH_DROP_V - 0.5 * i * p.r;
                        p.l = v * inp.out_trip_us[o] as f32 * 1.0e-6 / i;
                        let l_mh = p.l * 1.0e3;
                        if p.r < 1.6 && (1.5..=15.0).contains(&l_mh) {
                            p.class = OutClass::Coil;
                            p.conf = 0.99 * conf_from_margin(p.r.max(0.05), 1.6).min(conf_from_margin(l_mh, 1.5)).min(conf_from_margin(l_mh, 15.0));
                        } else if (8.0..=20.0).contains(&p.r) && (3.0..=30.0).contains(&l_mh) {
                            p.class = OutClass::Injector;
                            p.conf = 0.99 * conf_from_margin(p.r, 8.0).min(conf_from_margin(p.r, 20.0)).min(conf_from_margin(l_mh, 3.0));
                        } else if (1.6..8.0).contains(&p.r) {
                            p.class = OutClass::LowZ;
                            p.conf = 0.99 * conf_from_margin(p.r, 1.6).min(conf_from_margin(p.r, 8.0));
                        } else {
                            p.class = OutClass::Odd;
                            p.conf = 0.5;
                        }
                    } else {
                        p.class = OutClass::Odd;
                        p.conf = 0.5;
                    }
                    if !self.next_pulse(o + 1, inp) {
                        // Tally.
                        let w = &mut self.wiring;
                        for o in 0..N_OUT {
                            match w.out[o].class {
                                OutClass::Injector if (w.n_inj as usize) < 8 => {
                                    w.inj[w.n_inj as usize] = o as u8;
                                    w.n_inj += 1;
                                }
                                OutClass::Coil if (w.n_coil as usize) < 8 => {
                                    w.coil[w.n_coil as usize] = o as u8;
                                    w.n_coil += 1;
                                }
                                OutClass::Relay => w.relays |= 1 << o,
                                OutClass::LowZ => w.n_lowz += 1,
                                _ => {}
                            }
                        }
                        self.enter(Stage::EtbRest, now);
                    } else {
                        // Leave a little time between pulses.
                        self.pulse_on = now + 1_500;
                    }
                }
            }
            Stage::EtbRest => {
                out.etb_duty = 0.0;
                if el > 80_000 {
                    for a in 0..N_AN {
                        self.acc_an[a] += inp.an_v[a];
                    }
                    self.n += 1;
                }
                if el > 100_000 {
                    for a in 0..N_AN {
                        self.wiring.an[a].v_rest = self.acc_an[a] / self.n as f32;
                    }
                    self.enter(Stage::EtbShut, now);
                }
            }
            Stage::EtbShut => {
                out.etb_duty = -0.4;
                if el > 230_000 {
                    for a in 0..N_AN {
                        self.acc_an[a] += inp.an_v[a];
                    }
                    self.n += 1;
                }
                if el > 250_000 {
                    for a in 0..N_AN {
                        self.v_shut[a] = self.acc_an[a] / self.n as f32;
                    }
                    self.ramp_n = 0;
                    self.enter(Stage::EtbUp, now);
                }
            }
            Stage::EtbUp | Stage::EtbDown => {
                const RAMP_US: u64 = 600_000;
                let f = (el as f32 / RAMP_US as f32).min(1.0);
                let duty = if self.stage == Stage::EtbUp { 0.9 * f } else { 0.9 * (1.0 - f) };
                out.etb_duty = duty;
                let slot = (f * RAMP_PTS as f32) as usize;
                let base = if self.stage == Stage::EtbUp { 0 } else { RAMP_PTS };
                if slot < RAMP_PTS && base + slot >= self.ramp_n {
                    self.ramp_duty[base + slot] = duty;
                    self.ramp_v[base + slot] = inp.an_v;
                    self.ramp_n = base + slot + 1;
                }
                if el >= RAMP_US {
                    if self.stage == Stage::EtbUp {
                        self.enter(Stage::EtbHold, now);
                    } else {
                        self.finish_throttle();
                        self.enter(Stage::Done, now);
                    }
                }
            }
            Stage::EtbHold => {
                out.etb_duty = 0.9;
                if el > 100_000 {
                    for a in 0..N_AN {
                        self.acc_an[a] += inp.an_v[a];
                    }
                    self.n += 1;
                }
                if el > 120_000 {
                    for a in 0..N_AN {
                        self.v_open[a] = self.acc_an[a] / self.n as f32;
                    }
                    self.ramp_n = RAMP_PTS;
                    self.enter(Stage::EtbDown, now);
                }
            }
            Stage::Done => {}
        }
    }

    fn finish_throttle(&mut self) {
        let w = &mut self.wiring;
        // Tracks that followed the motor.
        let mut found = 0usize;
        for a in 0..N_AN {
            let p = &mut w.an[a];
            if !matches!(p.class, AnClass::Pot | AnClass::Active) {
                continue;
            }
            let swing = self.v_open[a] - self.v_shut[a];
            if fabsf(swing) > 1.0 {
                p.role = AnRole::Throttle;
                p.lo = self.v_shut[a];
                p.hi = self.v_open[a];
                p.conf = 0.99 * ((fabsf(swing) - 1.0) / 0.5).clamp(0.0, 1.0).max(0.5);
                if found < 2 {
                    w.etb.pins[found] = a as u8;
                }
                found += 1;
            } else if fabsf(swing) < 0.08 {
                // Stayed put while the throttle moved: a candidate for everything else.
                p.lo = p.v_rest;
                p.hi = p.v_rest;
            }
        }
        if found == 0 {
            w.etb.ok = false;
            return;
        }
        let pin = w.an[w.etb.pins[0] as usize];
        w.etb.limp = pin.frac(pin.v_rest).clamp(0.0, 1.0);
        // Duty against position and speed, both directions pooled. The speed term soaks up the
        // drag of the moving plate, which would otherwise be mistaken for a stronger spring.
        let track = w.etb.pins[0] as usize;
        let mut m = [[0.0f32; 4]; 3];
        let mut n = 0u32;
        for k in 1..2 * RAMP_PTS - 1 {
            if k == RAMP_PTS - 1 || k == RAMP_PTS {
                continue; // the pause between the two ramps
            }
            let u = pin.frac(self.ramp_v[k][track]);
            if u > w.etb.limp + 0.04 && u < 0.95 {
                let du = 0.5 * (pin.frac(self.ramp_v[k + 1][track]) - pin.frac(self.ramp_v[k - 1][track]));
                let row = [1.0, u, du];
                for i in 0..3 {
                    for j in 0..3 {
                        m[i][j] += row[i] * row[j];
                    }
                    m[i][3] += row[i] * self.ramp_duty[k];
                }
                n += 1;
            }
        }
        let mut good = n >= 6;
        for i in 0..3 {
            m[i][i] += 1.0e-6;
        }
        for c in 0..3 {
            let mut piv = c;
            for r in c + 1..3 {
                if fabsf(m[r][c]) > fabsf(m[piv][c]) {
                    piv = r;
                }
            }
            m.swap(c, piv);
            if fabsf(m[c][c]) < 1.0e-9 {
                good = false;
                break;
            }
            for r in 0..3 {
                if r != c {
                    let f = m[r][c] / m[c][c];
                    for j in c..4 {
                        m[r][j] -= f * m[c][j];
                    }
                }
            }
        }
        if good {
            w.etb.hold0 = (m[0][3] / m[0][0]).clamp(0.0, 0.6);
            w.etb.hold1 = (m[1][3] / m[1][1]).clamp(0.0, 1.0);
        } else {
            w.etb.hold0 = 0.1;
            w.etb.hold1 = 0.1;
        }
        w.etb.ok = true;
    }
}
