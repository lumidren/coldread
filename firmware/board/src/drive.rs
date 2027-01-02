//! Opens and closes the eighteen switches at the times the ECU asked for, and watches what each switch then does.
//!
//! It also holds the two guards that the heat calculation asked for (hardware/HEAT.md). The ECU is frozen and does not
//! know them. They only ever open a switch:
//!
//! - a coil that passes 7 A is opened at once: its core has saturated and the current runs away;
//! - a coil that was fully charged and then showed almost no flyback, six times running, had no spark to put its energy
//!   in. The energy went into the switch. That output rests for three seconds.
use coldread_wire::{EcuOut, Micros, OutCmd, OutMode, NEVER, N_OUT};

pub const MOST_A: f32 = 7.0;
/// A winding emptied into the clamp is done within this. A spark that burns lasts several times longer.
pub const NO_SPARK_US: Micros = 180;
pub const NO_SPARK_TIMES: u8 = 6;
pub const NO_SPARK_REST_US: Micros = 3_000_000;
/// Only a charge aimed at this or more can hurt a switch.
const FULL_CHARGE_MA: u16 = 4000;
/// A flyback that has not begun after this is not coming.
const FLY_WAIT_US: Micros = 20;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum What {
    Trip,
    Fly,
}

/// A measurement that came out of a switch: the output, what it was, microseconds.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Event {
    pub out: u8,
    pub what: What,
    pub us: u16,
}

#[derive(Clone, Copy)]
struct Switch {
    cmd: OutCmd,
    closed: bool,
    since: Micros,
    tripped: bool,
    /// Opened early; stays open until the ECU names another window.
    spent: bool,
    /// When it opened, while the flyback is being timed.
    opened: Micros,
    last_high: Micros,
    no_spark: u8,
    rest_until: Micros,
}

const IDLE: Switch = Switch { cmd: OutCmd::OFF, closed: false, since: 0, tripped: false, spent: false, opened: NEVER, last_high: NEVER, no_spark: 0, rest_until: 0 };

pub struct Drive {
    s: [Switch; N_OUT],
    pub runaways: u32,
    pub rests: u32,
}

impl Default for Drive {
    fn default() -> Self {
        Drive::new()
    }
}

impl Drive {
    pub const fn new() -> Drive {
        Drive { s: [IDLE; N_OUT], runaways: 0, rests: 0 }
    }

    /// Takes the newest wishes of the ECU.
    pub fn ask(&mut self, out: &EcuOut) {
        for (s, c) in self.s.iter_mut().zip(&out.out) {
            if c.on_at != s.cmd.on_at || c.mode != s.cmd.mode {
                s.spent = false;
                s.tripped = false;
            }
            s.cmd = *c;
        }
    }

    fn wants(s: &Switch, now: Micros) -> bool {
        s.cmd.mode == OutMode::Drive && s.cmd.on_at <= now && now < s.cmd.off_at && !s.spent && now >= s.rest_until
    }

    /// The next moment at which a switch has to move.
    pub fn next(&self, now: Micros) -> Micros {
        let mut t = NEVER;
        for s in &self.s {
            if s.cmd.mode == OutMode::Drive && !s.spent {
                for at in [s.cmd.on_at, s.cmd.off_at] {
                    if at > now && at < t {
                        t = at;
                    }
                }
            }
        }
        t
    }

    /// Bit n: output n should be closed now. Call at every moment named by `next`, after `ask` and after `seen`.
    pub fn run(&mut self, now: Micros) -> u32 {
        let mut mask = 0;
        for (o, s) in self.s.iter_mut().enumerate() {
            let want = Drive::wants(s, now);
            if want && !s.closed {
                s.since = now;
                s.tripped = false;
                s.opened = NEVER;
            } else if !want && s.closed {
                s.opened = now;
                s.last_high = NEVER;
            }
            s.closed = want;
            mask |= (want as u32) << o;
        }
        mask
    }

    /// One look at the comparators: bit n of `above` says that the current of output n is above its threshold, bit n of
    /// `high` that its wire is above the battery. Returns true if a switch must open, so that `run` follows at once.
    pub fn seen(&mut self, t: Micros, above: u32, high: u32, mut tell: impl FnMut(Event)) -> bool {
        let mut open = false;
        for (o, s) in self.s.iter_mut().enumerate() {
            if s.closed {
                if !s.tripped && s.cmd.trip_ma > 0 && above & (1 << o) != 0 && t >= s.since {
                    s.tripped = true;
                    tell(Event { out: o as u8, what: What::Trip, us: (t - s.since).min(65_535) as u16 });
                    if s.cmd.cut_on_trip {
                        s.spent = true;
                        open = true;
                    }
                }
            } else if s.opened != NEVER && t >= s.opened {
                if high & (1 << o) != 0 {
                    s.last_high = t;
                } else if s.last_high != NEVER || t - s.opened > FLY_WAIT_US {
                    let us = if s.last_high == NEVER { 0 } else { s.last_high - s.opened };
                    tell(Event { out: o as u8, what: What::Fly, us: us.min(65_535) as u16 });
                    let charged = s.tripped && s.cmd.trip_ma >= FULL_CHARGE_MA;
                    if charged && us < NO_SPARK_US {
                        s.no_spark += 1;
                        if s.no_spark >= NO_SPARK_TIMES {
                            s.no_spark = 0;
                            s.rest_until = t + NO_SPARK_REST_US;
                            self.rests += 1;
                        }
                    } else if charged {
                        s.no_spark = 0;
                    }
                    s.opened = NEVER;
                }
            }
        }
        open
    }

    /// True while any pulse is running that must be cut the moment its comparator trips.
    pub fn watching(&self) -> bool {
        self.s.iter().any(|s| s.closed && s.cmd.cut_on_trip && !s.tripped)
    }

    /// The measured current of every output, once a tick. True if a switch must open.
    pub fn currents(&mut self, amps: &[f32; N_OUT]) -> bool {
        let mut open = false;
        for (s, i) in self.s.iter_mut().zip(amps) {
            if s.closed && *i > MOST_A {
                s.spent = true;
                self.runaways += 1;
                open = true;
            }
        }
        open
    }
}
