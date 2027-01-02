//! The fast side of the clever half packs what the chips said into a short frame. The slow side turns the frames back
//! into what the ECU expects, in the same order and with the times they had when they happened.
use crate::convert;
use crate::drive::{Event, What};
use crate::pins::{ADC_AN, ADC_ETB_I, ADC_I, ADC_KNOCK, ADC_VBATS, ADC_WBF, SCAN_DIN, SCAN_FLY, SCAN_TRIP};
use crate::queue::LONGEST;
use coldread_wire::{EcuIn, Micros, MAX_CRANK_EDGES, NEVER, N_DIN, N_OUT, TICK_US};

/// Converter inputs of the clever half.
pub const N_ADC: usize = 40;
/// The inputs that are not currents take turns: half of them in even ticks, half in odd ones.
const SLOW: [u8; 17] = {
    let mut s = [0u8; 17];
    let mut k = 0;
    while k < 12 {
        s[k] = ADC_AN[k];
        k += 1;
    }
    s[12] = ADC_KNOCK[0];
    s[13] = ADC_KNOCK[1];
    s[14] = ADC_VBATS;
    s[15] = ADC_WBF;
    s[16] = ADC_ETB_I;
    s
};
/// Most measurements that fit in one frame. Eighteen outputs can trip and fly in one tick.
const MOST_EVENTS: usize = 20;

/// The forty bits of the scan chain, first one to arrive in bit 39.
#[derive(Clone, Copy, Default)]
pub struct Scan {
    pub above: u32,
    pub high: u32,
    pub din: u8,
}

pub fn scan(bits: u64) -> Scan {
    let bit = |place: u8| (bits >> (39 - place) & 1) as u32;
    let mut s = Scan::default();
    for o in 0..N_OUT {
        s.above |= bit(SCAN_TRIP[o]) << o;
        s.high |= bit(SCAN_FLY[o]) << o;
    }
    for d in 0..N_DIN {
        s.din |= (bit(SCAN_DIN[d]) as u8) << d;
    }
    s
}

/// Everything that is gathered during one tick.
pub struct Collector {
    tick: u32,
    events: [Event; MOST_EVENTS],
    n_events: usize,
    edges: [u8; MAX_CRANK_EDGES],
    n_edges: usize,
    rises: [u8; N_DIN],
    load: Option<(u8, f32)>,
    pub din: u8,
    /// Measurements that found no room.
    pub dropped: u32,
}

impl Default for Collector {
    fn default() -> Self {
        Collector::new()
    }
}

const NONE: u8 = 0xFF;

impl Collector {
    pub const fn new() -> Collector {
        Collector { tick: 0, events: [Event { out: 0, what: What::Trip, us: 0 }; MOST_EVENTS], n_events: 0, edges: [0; MAX_CRANK_EDGES], n_edges: 0, rises: [NONE; N_DIN], load: None, din: 0, dropped: 0 }
    }

    /// The moment the running tick began.
    fn from(&self) -> Micros {
        self.tick as u64 * TICK_US
    }

    fn offset(&self, t: Micros) -> u8 {
        t.saturating_sub(self.from()).min(TICK_US) as u8
    }

    pub fn event(&mut self, e: Event) {
        if self.n_events < MOST_EVENTS {
            self.events[self.n_events] = e;
            self.n_events += 1;
        } else {
            self.dropped += 1;
        }
    }

    pub fn crank(&mut self, t: Micros) {
        if self.n_edges < MAX_CRANK_EDGES {
            self.edges[self.n_edges] = self.offset(t);
            self.n_edges += 1;
        } else {
            self.dropped += 1;
        }
    }

    pub fn digital(&mut self, t: Micros, levels: u8) {
        let rose = levels & !self.din;
        for d in 0..N_DIN {
            if rose & (1 << d) != 0 && self.rises[d] == NONE {
                self.rises[d] = self.offset(t);
            }
        }
        self.din = levels;
    }

    pub fn load(&mut self, reading: (u8, f32)) {
        self.load = Some(reading);
    }

    /// Ends the tick and writes its frame. Returns the length.
    pub fn close(&mut self, adc: &[u16; N_ADC], wideband_ready: bool, bench_link: bool, to: &mut [u8; LONGEST]) -> usize {
        let mut w = Nibbles { b: to, n: 0 };
        for k in 0..8 {
            w.nibble((self.tick >> (28 - 4 * k)) as u8);
        }
        for p in ADC_I {
            w.twelve(adc[p as usize]);
        }
        for p in SLOW.iter().skip(self.tick as usize % 2).step_by(2) {
            w.twelve(adc[*p as usize]);
        }
        let risen = self.rises.iter().filter(|r| **r != NONE).count();
        w.nibble(self.din);
        w.nibble(wideband_ready as u8 | (bench_link as u8) << 1 | (self.load.is_some() as u8) << 2);
        w.nibble(self.n_edges as u8);
        w.nibble(risen as u8);
        w.byte(self.n_events as u8);
        for e in &self.edges[..self.n_edges] {
            w.byte(*e);
        }
        for (d, r) in self.rises.iter().enumerate().filter(|(_, r)| **r != NONE) {
            w.nibble(d as u8);
            w.byte(*r);
        }
        if let Some((o, v)) = self.load {
            w.byte(o);
            w.byte(((v * 2000.0) as u32 >> 8) as u8);
            w.byte((v * 2000.0) as u32 as u8);
        }
        for e in &self.events[..self.n_events] {
            w.byte(e.out | if e.what == What::Fly { 0x80 } else { 0 });
            w.byte((e.us >> 8) as u8);
            w.byte(e.us as u8);
        }
        let n = w.n.div_ceil(2);
        self.tick = self.tick.wrapping_add(1);
        self.n_events = 0;
        self.n_edges = 0;
        self.rises = [NONE; N_DIN];
        self.load = None;
        n
    }
}

/// The slow side: frames in, `EcuIn` out.
pub struct Restorer {
    pins: EcuIn,
}

impl Default for Restorer {
    fn default() -> Self {
        Restorer::new()
    }
}

impl Restorer {
    pub const fn new() -> Restorer {
        Restorer { pins: EcuIn::QUIET }
    }

    /// `testing` has bit n set while the ECU has the test current on output n. Otherwise it expects to read zero there.
    pub fn open(&mut self, frame: &[u8], testing: u32) -> Option<&EcuIn> {
        let mut r = Reader { b: frame, n: 0 };
        let mut tick = 0u32;
        for _ in 0..8 {
            tick = tick << 4 | r.nibble()? as u32;
        }
        let p = &mut self.pins;
        let from = tick as u64 * TICK_US;
        p.t = from + TICK_US;
        for i in p.out_i.iter_mut() {
            *i = convert::amps(r.twelve()?);
        }
        for k in (tick as usize % 2..SLOW.len()).step_by(2) {
            let c = r.twelve()?;
            match k {
                0..=11 => p.an_v[k] = convert::volts(c),
                12 | 13 => p.knock[k - 12] = convert::knock(c),
                14 => p.vbatt = convert::battery(c),
                15 => p.wb_v = convert::wideband(c),
                _ => p.etb_i = convert::bridge(c),
            }
        }
        p.din = r.nibble()?;
        let flags = r.nibble()?;
        p.wb_ready = flags & 1 != 0;
        p.bench_link = flags & 2 != 0;
        if !p.wb_ready {
            p.wb_v = 0.0;
        }
        let (edges, risen, events) = (r.nibble()? as usize, r.nibble()?, r.byte()?);
        if edges > MAX_CRANK_EDGES {
            return None;
        }
        p.n_crank = edges as u8;
        for e in p.crank_edges.iter_mut().take(edges) {
            *e = from + r.byte()? as u64;
        }
        p.din_rise = [NEVER; N_DIN];
        for _ in 0..risen {
            let d = r.nibble()? as usize;
            *p.din_rise.get_mut(d)? = from + r.byte()? as u64;
        }
        for (o, v) in p.out_dv.iter_mut().enumerate() {
            if testing & (1 << o) == 0 {
                *v = 0.0;
            }
        }
        if flags & 4 != 0 {
            let o = r.byte()? as usize;
            let v = (r.byte()? as u32) << 8 | r.byte()? as u32;
            if testing & (1 << o) != 0 {
                *p.out_dv.get_mut(o)? = v as f32 / 2000.0;
            }
        }
        for _ in 0..events {
            let who = r.byte()?;
            let us = (r.byte()? as u16) << 8 | r.byte()? as u16;
            let o = (who & 0x7F) as usize;
            if o >= N_OUT {
                return None;
            }
            let (value, count) = if who & 0x80 != 0 { (&mut p.out_fly_us[o], &mut p.out_fly_seq[o]) } else { (&mut p.out_trip_us[o], &mut p.out_trip_seq[o]) };
            *value = us;
            *count = count.wrapping_add(1);
        }
        Some(p)
    }
}

struct Nibbles<'a> {
    b: &'a mut [u8; LONGEST],
    n: usize,
}
impl Nibbles<'_> {
    fn nibble(&mut self, v: u8) {
        let k = self.n / 2;
        self.b[k] = if self.n % 2 == 0 { v << 4 } else { self.b[k] | v & 15 };
        self.n += 1;
    }
    fn byte(&mut self, v: u8) {
        self.nibble(v >> 4);
        self.nibble(v & 15);
    }
    fn twelve(&mut self, v: u16) {
        self.nibble((v >> 8) as u8 & 15);
        self.byte(v as u8);
    }
}
struct Reader<'a> {
    b: &'a [u8],
    n: usize,
}
impl Reader<'_> {
    fn nibble(&mut self) -> Option<u8> {
        let v = *self.b.get(self.n / 2)?;
        self.n += 1;
        Some(if self.n % 2 == 1 { v >> 4 } else { v & 15 })
    }
    fn byte(&mut self) -> Option<u8> {
        Some(self.nibble()? << 4 | self.nibble()?)
    }
    fn twelve(&mut self) -> Option<u16> {
        Some((self.nibble()? as u16) << 8 | self.byte()? as u16)
    }
}
