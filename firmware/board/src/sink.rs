//! The slow lines (forty latched bits) and the walk of the one 20 mA sink round the eighteen outputs.
//!
//! The ECU asks for the test current on all outputs at once. The board has one precise sink, so it visits them in turn
//! and the last value of each is held. One round takes 4.5 ms; the ECU waits 5 ms before it believes a reading.
//!
//! The dividers are one-percent resistors, and that alone would look like several ohms. So while an output is idle its
//! reading without current is taken as its own zero.
use crate::convert::{volts, BATTERY_DIVIDER, LOAD_GAIN, OUT_DIVIDER};
use crate::pins::{MUX_V, REG_MUX_ADDRESS, REG_MUX_OFF, REG_PULLUP_OFF, REG_SINK};
use coldread_wire::{EcuOut, OutMode, N_AN, N_OUT};

/// Ticks spent on one output: switch over, wait, read.
pub const TICKS_EACH: u8 = 5;
/// Above this the amplifier is near its rail and the coarse reading is used instead.
const AMPLIFIER_TOP_V: f32 = 4.6;

pub struct Sink {
    at: u8,
    tick: u8,
    testing: u32,
    busy: u32,
    pullups: u16,
    zero: [f32; N_OUT],
    known: u32,
    flow: bool,
}

impl Default for Sink {
    fn default() -> Self {
        Sink::new()
    }
}

/// A finished reading: the output and the volts across its load.
pub type Reading = (u8, f32);

impl Sink {
    pub const fn new() -> Sink {
        Sink { at: 0, tick: 0, testing: 0, busy: 0, pullups: 0, zero: [0.0; N_OUT], known: 0, flow: false }
    }

    pub fn ask(&mut self, out: &EcuOut) {
        self.pullups = out.pullups;
        (self.testing, self.busy) = (0, 0);
        for (o, c) in out.out.iter().enumerate() {
            match c.mode {
                OutMode::Sink => self.testing |= 1 << o,
                OutMode::Drive => self.busy |= 1 << o,
                OutMode::Off => {}
            }
        }
    }

    /// The forty bits, first one to send in bit 39.
    pub fn bits(&self) -> u64 {
        let mut b = 0u64;
        let mut set = |place: u8, on: bool| b |= (on as u64) << (39 - place);
        let place = MUX_V[self.at as usize];
        for (k, p) in REG_MUX_ADDRESS.iter().enumerate() {
            set(*p, place >> k & 1 == 1);
        }
        for (k, p) in REG_MUX_OFF.iter().enumerate() {
            set(*p, place as usize / 8 != k);
        }
        for a in 0..N_AN {
            set(REG_PULLUP_OFF[a], self.pullups & (1 << a) == 0);
        }
        if self.flow {
            set(REG_SINK[self.at as usize], true);
        }
        b
    }

    /// Once a tick, after the converters were read. `difference`, `divider` and `battery` are their counts.
    pub fn step(&mut self, difference: u16, divider: u16, battery: u16) -> Option<Reading> {
        self.tick += 1;
        if self.tick < TICKS_EACH {
            return None;
        }
        self.tick = 0;
        let o = self.at as usize;
        let bit = 1 << o;
        let fine = volts(difference) / (LOAD_GAIN * OUT_DIVIDER);
        let coarse = volts(battery) / BATTERY_DIVIDER - volts(divider) / OUT_DIVIDER;
        let top = volts(difference) > AMPLIFIER_TOP_V;
        let mut found = None;
        if self.flow && self.testing & bit != 0 {
            let v = if top || self.known & bit == 0 { coarse } else { fine - self.zero[o] };
            found = Some((o as u8, v.max(0.0)));
        } else if !self.flow && self.busy & bit == 0 {
            // No current: whatever is read now is the mismatch of the dividers. A wire with nothing on it reads far off.
            if top {
                self.known &= !bit;
            } else {
                self.zero[o] = fine;
                self.known |= bit;
            }
        }
        self.at = (self.at + 1) % N_OUT as u8;
        self.flow = self.testing & (1 << self.at) != 0;
        found
    }
}
