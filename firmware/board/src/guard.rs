//! The safety core's side of the board. Wraps `coldread_safety::Safety`, which is frozen, and gives it what it needs
//! from its own converters, its own view of the crank and its own look at every command.
//!
//! The core does not wait for a command and then judge it. It keeps nineteen standing permissions: what it would allow
//! if everything were asked for at once. An output closes only while its command and its permission are both there.
//!
//! One rule is added here, because only the board can break this way: a switch that carries current although nobody
//! commands it is broken, and no gate can open it. Then the main relay falls.
use crate::convert;
use crate::pins::{SADC_AN, SADC_I, SADC_KNOCK, SAFE, SAFE_E, SEE_CMD};
use coldread_safety::{Hold, Safety};
use coldread_wire::{EcuIn, EcuOut, Micros, OutCmd, OutMode, MAX_CRANK_EDGES, NEVER, N_OUT, TICK_US};

pub const N_ADC: usize = 32;
/// Current without a command for this long means a broken switch. A flyback is over within a fraction of it.
pub const STUCK_TICKS: u16 = 10_000 / TICK_US as u16;
const STUCK_A: f32 = 0.5;

/// What the core sees in one tick.
pub struct Look<'a> {
    pub t: Micros,
    pub adc: &'a [u16; N_ADC],
    /// The commands read back, first bit to arrive in bit 23.
    pub commands: u32,
    pub crank: &'a [Micros],
    /// The heartbeat line changed since the last look.
    pub beat: bool,
    pub bench_link: bool,
    /// Which inputs have their pull-up on, as the clever half last said.
    pub pullups: u16,
}

/// What the core sets.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Hands {
    /// The permissions, first bit to send in bit 23.
    pub permissions: u32,
    pub gate_supply: bool,
    pub relay: bool,
}

pub struct Guard {
    pub core: Safety,
    token: u32,
    astray: [u16; N_OUT],
    /// The output that was found conducting on its own. Only a power cycle clears it.
    pub stuck: Option<u8>,
}

impl Guard {
    pub const fn new(rev_ceiling: f32) -> Guard {
        Guard { core: Safety::new(rev_ceiling), token: 0, astray: [0; N_OUT], stuck: None }
    }

    pub fn step(&mut self, l: &Look) -> Hands {
        let mut pins = EcuIn::QUIET;
        pins.t = l.t;
        pins.bench_link = l.bench_link;
        for (o, p) in SADC_I.iter().enumerate() {
            pins.out_i[o] = convert::amps(l.adc[*p as usize]);
        }
        for (a, p) in SADC_AN.iter().enumerate() {
            pins.an_v[a] = convert::volts(l.adc[*p as usize]);
        }
        for (k, p) in SADC_KNOCK.iter().enumerate() {
            pins.knock[k] = convert::knock(l.adc[*p as usize]);
        }
        let n = l.crank.len().min(MAX_CRANK_EDGES);
        pins.n_crank = n as u8;
        pins.crank_edges[..n].copy_from_slice(&l.crank[..n]);
        if l.beat {
            self.token = self.token.wrapping_add(1);
            self.core.kick(self.token);
        }
        for o in 0..N_OUT {
            let commanded = l.commands >> (23 - SEE_CMD[o]) & 1 == 1;
            self.astray[o] = if !commanded && pins.out_i[o] > STUCK_A { self.astray[o].saturating_add(1) } else { 0 };
            if self.astray[o] > STUCK_TICKS && self.stuck.is_none() {
                self.stuck = Some(o as u8);
            }
        }
        let everything = EcuOut { out: [OutCmd::drive(0, NEVER); N_OUT], etb_duty: 1.0, pullups: l.pullups };
        let allowed = self.core.gate(&pins, &everything);
        let alive = self.core.hold(l.bench_link) != Hold::Dead && self.stuck.is_none();
        let mut permissions = 0u32;
        if alive {
            for (o, c) in allowed.out.iter().enumerate() {
                permissions |= ((c.mode == OutMode::Drive) as u32) << (23 - SAFE[o]);
            }
            permissions |= ((allowed.etb_duty != 0.0) as u32) << (23 - SAFE_E);
        }
        Hands { permissions, gate_supply: alive, relay: l.bench_link && self.stuck.is_none() }
    }
}
