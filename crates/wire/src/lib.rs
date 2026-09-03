//! The pins.
//!
//! This crate is the only thing the ECU and the engine have in common. It holds
//! voltages, currents, switch commands and edge times. It holds no engine words:
//! no cylinder, no stroke, no fuel. If a type here ever needs to know what an
//! engine is, the wall between the two sides has been broken.
//!
//! Time is the ECU's own microsecond counter. One tick is [`TICK_US`].
#![no_std]
#![forbid(unsafe_code)]

/// Protected low-side outputs. All eighteen are the same circuit (8 INJ, 8 IGN, 2 AUX by label only).
pub const N_OUT: usize = 18;
/// Analogue inputs, each with a pull-up the ECU can switch.
pub const N_AN: usize = 12;
/// Digital inputs.
pub const N_DIN: usize = 4;
/// Knock sensor inputs (keyed plugs).
pub const N_KNOCK: usize = 2;
/// Most crank edges that can arrive inside one tick.
pub const MAX_CRANK_EDGES: usize = 4;
/// One tick of the pin-level loop, in microseconds.
pub const TICK_US: u64 = 50;

pub type Micros = u64;
/// "No time set".
pub const NEVER: Micros = u64::MAX;

/// Facts about the COLDREAD board itself. The ECU is allowed to know its own pins.
pub mod hw {
    /// Switchable pull-up on every analogue input, to the 5 V sensor rail.
    pub const PULLUP_OHM: f32 = 2490.0;
    /// Fixed weak pull-down on every analogue input.
    pub const PULLDOWN_OHM: f32 = 1.0e6;
    /// Sensor supply rail.
    pub const VREF: f32 = 5.0;
    /// Test current of an output in `Sink` mode.
    pub const SINK_A: f32 = 0.020;
    /// Saturation drop of a closed output switch.
    pub const SWITCH_DROP_V: f32 = 0.25;
    /// Active clamp of an open output switch.
    pub const CLAMP_V: f32 = 60.0;
    /// A current comparator at or below this level cannot store enough energy
    /// in any ignition coil primary to break down a spark gap in open air.
    pub const NO_SPARK_MA: u16 = 100;
    /// Hard ceiling of the current sense and of the output switch.
    pub const OUT_MAX_A: f32 = 12.0;
    /// Wideband interface: volts = (lambda - WB_LAMBDA_AT_0V) * WB_V_PER_LAMBDA.
    pub const WB_LAMBDA_AT_0V: f32 = 0.5;
    pub const WB_V_PER_LAMBDA: f32 = 4.0;
    /// ADC: 12 bits over 0 to 5 V (after the input divider).
    pub const ADC_LSB_V: f32 = 5.0 / 4096.0;
    /// Timer capture resolution for edges, trip times and flyback times.
    pub const CAPTURE_US: u64 = 1;
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum OutMode {
    /// Switch open, test current off.
    Off = 0,
    /// Switch open, 20 mA test sink on. Reads the DC resistance of the load.
    Sink = 1,
    /// Switch closed between `on_at` and `off_at`.
    Drive = 2,
}

/// What the ECU asks of one output.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct OutCmd {
    pub mode: OutMode,
    /// Close the switch at this time.
    pub on_at: Micros,
    /// Open it at this time.
    pub off_at: Micros,
    /// Current comparator level in milliamps. 0 turns the comparator off.
    pub trip_ma: u16,
    /// Open the switch the moment the comparator trips.
    pub cut_on_trip: bool,
}

impl OutCmd {
    pub const OFF: OutCmd = OutCmd { mode: OutMode::Off, on_at: NEVER, off_at: NEVER, trip_ma: 0, cut_on_trip: false };
    pub const SINK: OutCmd = OutCmd { mode: OutMode::Sink, on_at: NEVER, off_at: NEVER, trip_ma: 0, cut_on_trip: false };
    pub fn drive(on_at: Micros, off_at: Micros) -> OutCmd {
        OutCmd { mode: OutMode::Drive, on_at, off_at, trip_ma: 0, cut_on_trip: false }
    }
    /// Length of the commanded on-time, zero if not a drive command.
    pub fn on_time(&self) -> Micros {
        if self.mode == OutMode::Drive && self.off_at > self.on_at && self.on_at != NEVER { self.off_at - self.on_at } else { 0 }
    }
}

/// Everything that leaves the ECU on wires.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct EcuOut {
    pub out: [OutCmd; N_OUT],
    /// Throttle motor H-bridge duty, -1 to 1.
    pub etb_duty: f32,
    /// Bit n set: pull-up on analogue input n is on.
    pub pullups: u16,
}

impl EcuOut {
    pub const SILENT: EcuOut = EcuOut { out: [OutCmd::OFF; N_OUT], etb_duty: 0.0, pullups: 0 };
}

impl Default for EcuOut {
    fn default() -> Self { EcuOut::SILENT }
}

/// Everything that reaches the ECU on wires, for one tick.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct EcuIn {
    /// Time at the end of this tick.
    pub t: Micros,
    pub vbatt: f32,
    /// Volts at each analogue pin.
    pub an_v: [f32; N_AN],
    /// Bit n: level of digital input n.
    pub din: u8,
    /// Capture time of a rising edge on each digital input inside this tick, or NEVER.
    pub din_rise: [Micros; N_DIN],
    /// Crank sensor edges inside this tick (one per tooth).
    pub n_crank: u8,
    pub crank_edges: [Micros; MAX_CRANK_EDGES],
    /// Sensed current of each output, amps.
    pub out_i: [f32; N_OUT],
    /// Battery minus pin voltage while an output is in `Sink` mode, volts.
    pub out_dv: [f32; N_OUT],
    /// Time from switch-on to the comparator trip, and a counter that steps when a new one lands.
    pub out_trip_us: [u16; N_OUT],
    pub out_trip_seq: [u8; N_OUT],
    /// Time the pin stayed above battery after the switch opened, and its counter.
    pub out_fly_us: [u16; N_OUT],
    pub out_fly_seq: [u8; N_OUT],
    /// Knock front-end: band-passed, rectified envelope, volts.
    pub knock: [f32; N_KNOCK],
    /// Wideband interface output, volts, and its "sensor is hot" line.
    pub wb_v: f32,
    pub wb_ready: bool,
    /// Throttle motor current, amps.
    pub etb_i: f32,
    /// The bench-enable link is fitted.
    pub bench_link: bool,
}

impl EcuIn {
    pub const QUIET: EcuIn = EcuIn {
        t: 0,
        vbatt: 0.0,
        an_v: [0.0; N_AN],
        din: 0,
        din_rise: [NEVER; N_DIN],
        n_crank: 0,
        crank_edges: [0; MAX_CRANK_EDGES],
        out_i: [0.0; N_OUT],
        out_dv: [0.0; N_OUT],
        out_trip_us: [0; N_OUT],
        out_trip_seq: [0; N_OUT],
        out_fly_us: [0; N_OUT],
        out_fly_seq: [0; N_OUT],
        knock: [0.0; N_KNOCK],
        wb_v: 0.0,
        wb_ready: false,
        etb_i: 0.0,
        bench_link: false,
    };
}

impl Default for EcuIn {
    fn default() -> Self { EcuIn::QUIET }
}

// ---------------------------------------------------------------------------
// Fixed little-endian frames, so the two sides can be two processes.
// ---------------------------------------------------------------------------

pub const ECU_OUT_BYTES: usize = N_OUT * 20 + 4 + 2;
pub const ECU_IN_BYTES: usize = 8 + 4 + N_AN * 4 + 1 + N_DIN * 8 + 1 + MAX_CRANK_EDGES * 8 + N_OUT * (4 + 4 + 2 + 1 + 2 + 1) + N_KNOCK * 4 + 4 + 1 + 4 + 1;

struct W<'a> { b: &'a mut [u8], n: usize }
impl<'a> W<'a> {
    fn put(&mut self, s: &[u8]) { self.b[self.n..self.n + s.len()].copy_from_slice(s); self.n += s.len(); }
    fn u8(&mut self, v: u8) { self.put(&[v]); }
    fn u16(&mut self, v: u16) { self.put(&v.to_le_bytes()); }
    fn u64(&mut self, v: u64) { self.put(&v.to_le_bytes()); }
    fn f32(&mut self, v: f32) { self.put(&v.to_le_bytes()); }
}
struct R<'a> { b: &'a [u8], n: usize }
impl<'a> R<'a> {
    fn take<const K: usize>(&mut self) -> [u8; K] { let mut o = [0u8; K]; o.copy_from_slice(&self.b[self.n..self.n + K]); self.n += K; o }
    fn u8(&mut self) -> u8 { self.take::<1>()[0] }
    fn u16(&mut self) -> u16 { u16::from_le_bytes(self.take()) }
    fn u64(&mut self) -> u64 { u64::from_le_bytes(self.take()) }
    fn f32(&mut self) -> f32 { f32::from_le_bytes(self.take()) }
}

impl EcuOut {
    /// Writes the frame. `buf` must hold [`ECU_OUT_BYTES`].
    pub fn encode(&self, buf: &mut [u8]) -> usize {
        let mut w = W { b: buf, n: 0 };
        for o in &self.out {
            w.u8(o.mode as u8);
            w.u64(o.on_at);
            w.u64(o.off_at);
            w.u16(o.trip_ma);
            w.u8(o.cut_on_trip as u8);
        }
        w.f32(self.etb_duty);
        w.u16(self.pullups);
        w.n
    }
    /// Reads a frame. A frame that is the wrong length or carries an unknown mode is refused.
    pub fn decode(buf: &[u8]) -> Option<EcuOut> {
        if buf.len() != ECU_OUT_BYTES { return None; }
        let mut r = R { b: buf, n: 0 };
        let mut e = EcuOut::SILENT;
        for o in e.out.iter_mut() {
            o.mode = match r.u8() { 0 => OutMode::Off, 1 => OutMode::Sink, 2 => OutMode::Drive, _ => return None };
            o.on_at = r.u64();
            o.off_at = r.u64();
            o.trip_ma = r.u16();
            o.cut_on_trip = r.u8() != 0;
        }
        e.etb_duty = r.f32();
        e.pullups = r.u16();
        Some(e)
    }
}

impl EcuIn {
    /// Writes the frame. `buf` must hold [`ECU_IN_BYTES`].
    pub fn encode(&self, buf: &mut [u8]) -> usize {
        let mut w = W { b: buf, n: 0 };
        w.u64(self.t);
        w.f32(self.vbatt);
        for v in &self.an_v { w.f32(*v); }
        w.u8(self.din);
        for v in &self.din_rise { w.u64(*v); }
        w.u8(self.n_crank);
        for v in &self.crank_edges { w.u64(*v); }
        for i in 0..N_OUT {
            w.f32(self.out_i[i]);
            w.f32(self.out_dv[i]);
            w.u16(self.out_trip_us[i]);
            w.u8(self.out_trip_seq[i]);
            w.u16(self.out_fly_us[i]);
            w.u8(self.out_fly_seq[i]);
        }
        for v in &self.knock { w.f32(*v); }
        w.f32(self.wb_v);
        w.u8(self.wb_ready as u8);
        w.f32(self.etb_i);
        w.u8(self.bench_link as u8);
        w.n
    }
    pub fn decode(buf: &[u8]) -> Option<EcuIn> {
        if buf.len() != ECU_IN_BYTES { return None; }
        let mut r = R { b: buf, n: 0 };
        let mut e = EcuIn::QUIET;
        e.t = r.u64();
        e.vbatt = r.f32();
        for v in e.an_v.iter_mut() { *v = r.f32(); }
        e.din = r.u8();
        for v in e.din_rise.iter_mut() { *v = r.u64(); }
        e.n_crank = r.u8();
        if e.n_crank as usize > MAX_CRANK_EDGES { return None; }
        for v in e.crank_edges.iter_mut() { *v = r.u64(); }
        for i in 0..N_OUT {
            e.out_i[i] = r.f32();
            e.out_dv[i] = r.f32();
            e.out_trip_us[i] = r.u16();
            e.out_trip_seq[i] = r.u8();
            e.out_fly_us[i] = r.u16();
            e.out_fly_seq[i] = r.u8();
        }
        for v in e.knock.iter_mut() { *v = r.f32(); }
        e.wb_v = r.f32();
        e.wb_ready = r.u8() != 0;
        e.etb_i = r.f32();
        e.bench_link = r.u8() != 0;
        Some(e)
    }
}

#[cfg(test)]
mod tests {
    extern crate std;
    use super::*;

    #[test]
    fn frames_round_trip() {
        let mut o = EcuOut::SILENT;
        o.out[3] = OutCmd { mode: OutMode::Drive, on_at: 123_456, off_at: 125_000, trip_ma: 100, cut_on_trip: true };
        o.out[15] = OutCmd::SINK;
        o.etb_duty = -0.25;
        o.pullups = 0b1010_0000_0101;
        let mut b = [0u8; ECU_OUT_BYTES];
        assert_eq!(o.encode(&mut b), ECU_OUT_BYTES);
        assert_eq!(EcuOut::decode(&b), Some(o));

        let mut i = EcuIn::QUIET;
        i.t = 99;
        i.an_v[11] = 4.25;
        i.n_crank = 2;
        i.crank_edges[1] = 77;
        i.out_fly_us[7] = 1234;
        i.out_fly_seq[7] = 9;
        i.wb_ready = true;
        i.bench_link = true;
        let mut b = [0u8; ECU_IN_BYTES];
        assert_eq!(i.encode(&mut b), ECU_IN_BYTES);
        assert_eq!(EcuIn::decode(&b), Some(i));
    }

    #[test]
    fn bad_frames_are_refused() {
        assert_eq!(EcuOut::decode(&[0u8; 5]), None);
        let mut b = [0u8; ECU_OUT_BYTES];
        b[0] = 9; // unknown mode
        assert_eq!(EcuOut::decode(&b), None);
        let mut b = [0u8; ECU_IN_BYTES];
        b[8 + 4 + N_AN * 4 + 1 + N_DIN * 8] = 200; // more edges than fit
        assert_eq!(EcuIn::decode(&b), None);
    }

    #[test]
    fn on_time_is_zero_unless_driving() {
        assert_eq!(OutCmd::OFF.on_time(), 0);
        assert_eq!(OutCmd::SINK.on_time(), 0);
        assert_eq!(OutCmd::drive(10, 30).on_time(), 20);
        assert_eq!(OutCmd::drive(30, 10).on_time(), 0);
    }
}
