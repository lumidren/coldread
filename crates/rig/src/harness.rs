//! Simulated wires. Every signal between the two sides goes through here and picks
//! up what real wires and front-ends add: a tick of delay, filter lag, noise, and
//! the steps of a 12-bit converter and a 1 us timer.

use coldread_wire::{hw, EcuIn, EcuOut, N_AN, N_OUT, TICK_US};
use hidden_engine::Rng;

#[derive(Clone, Debug)]
pub struct Noise {
    /// Analogue input noise, volts RMS.
    pub an_v: f64,
    /// Analogue anti-alias filter time constant, seconds.
    pub an_tau: f64,
    /// Edge capture jitter, microseconds RMS.
    pub edge_us: f64,
    /// Current sense noise, amps RMS.
    pub out_i: f64,
    /// Probe voltage noise, volts RMS.
    pub out_dv: f64,
    /// Flyback and trip timing error, as a fraction.
    pub timing: f64,
    pub wb_v: f64,
    pub vbatt: f64,
}

impl Default for Noise {
    fn default() -> Self {
        Noise { an_v: 0.003, an_tau: 0.00025, edge_us: 0.6, out_i: 0.006, out_dv: 0.0004, timing: 0.01, wb_v: 0.005, vbatt: 0.01 }
    }
}

impl Noise {
    /// Perfect wires, for tests that isolate an algorithm.
    pub fn none() -> Noise {
        Noise { an_v: 0.0, an_tau: 0.0, edge_us: 0.0, out_i: 0.0, out_dv: 0.0, timing: 0.0, wb_v: 0.0, vbatt: 0.0 }
    }
}

#[derive(Clone)]
pub struct Harness {
    pub noise: Noise,
    rng: Rng,
    an_state: [f64; N_AN],
    held: EcuOut,
    trip_seen: [u8; N_OUT],
    trip_val: [u16; N_OUT],
    fly_seen: [u8; N_OUT],
    fly_val: [u16; N_OUT],
    primed: bool,
}

impl Harness {
    pub fn new(seed: u64, noise: Noise) -> Harness {
        Harness {
            noise,
            rng: Rng::new(seed ^ 0x57A2_11E5),
            an_state: [0.0; N_AN],
            held: EcuOut::SILENT,
            trip_seen: [0; N_OUT],
            trip_val: [0; N_OUT],
            fly_seen: [0; N_OUT],
            fly_val: [0; N_OUT],
            primed: false,
        }
    }

    /// ECU to engine: one tick of delay.
    pub fn to_engine(&mut self, cmd: &EcuOut) -> EcuOut {
        let out = self.held;
        self.held = *cmd;
        out
    }

    /// Engine to ECU: filter, noise, quantise.
    pub fn to_ecu(&mut self, raw: &EcuIn) -> EcuIn {
        let mut i = *raw;
        let n = &self.noise;
        let dt = TICK_US as f64 * 1.0e-6;
        let k = if n.an_tau > 0.0 { (dt / n.an_tau).min(1.0) } else { 1.0 };
        let lsb = hw::ADC_LSB_V as f64;
        let q = |v: f64| ((v / lsb).round() * lsb).clamp(0.0, 5.0);
        for a in 0..N_AN {
            if !self.primed {
                self.an_state[a] = raw.an_v[a] as f64;
            }
            self.an_state[a] += (raw.an_v[a] as f64 - self.an_state[a]) * k;
            i.an_v[a] = q(self.an_state[a] + n.an_v * self.rng.normal()) as f32;
        }
        self.primed = true;
        i.vbatt = (raw.vbatt as f64 + n.vbatt * self.rng.normal()) as f32;
        for e in 0..raw.n_crank as usize {
            let j = (n.edge_us * self.rng.normal()).round() as i64;
            i.crank_edges[e] = (raw.crank_edges[e] as i64 + j).max(0) as u64;
        }
        // Keep edges in order after jitter.
        for e in 1..raw.n_crank as usize {
            if i.crank_edges[e] <= i.crank_edges[e - 1] {
                i.crank_edges[e] = i.crank_edges[e - 1] + 1;
            }
        }
        for o in 0..N_OUT {
            i.out_i[o] = ((raw.out_i[o] as f64 + n.out_i * self.rng.normal()).max(0.0) / 0.003).round() as f32 * 0.003;
            if raw.out_dv[o] != 0.0 {
                i.out_dv[o] = (raw.out_dv[o] as f64 + n.out_dv * self.rng.normal()).max(0.0) as f32;
            }
            // Timer captures: the error is drawn once per capture, not once per tick.
            if raw.out_trip_seq[o] != self.trip_seen[o] {
                self.trip_seen[o] = raw.out_trip_seq[o];
                self.trip_val[o] = (raw.out_trip_us[o] as f64 * (1.0 + n.timing * self.rng.normal())).round().clamp(0.0, 65_535.0) as u16;
            }
            if raw.out_fly_seq[o] != self.fly_seen[o] {
                self.fly_seen[o] = raw.out_fly_seq[o];
                self.fly_val[o] = (raw.out_fly_us[o] as f64 * (1.0 + n.timing * self.rng.normal())).round().clamp(0.0, 65_535.0) as u16;
            }
            i.out_trip_us[o] = self.trip_val[o];
            i.out_fly_us[o] = self.fly_val[o];
        }
        if raw.wb_ready {
            i.wb_v = q(raw.wb_v as f64 + n.wb_v * self.rng.normal()) as f32;
        }
        i
    }
}
