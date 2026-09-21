//! The black box.
//!
//! One record per spark decision: what COLDREAD believed, the futures it tried, the
//! one it chose, and (filled in one firing later) what actually happened. A fixed
//! ring, so it fits in the processor's RAM and never allocates.

use crate::futures::Decision;

pub const RECORDS: usize = 256;

#[derive(Clone, Copy, Debug)]
pub struct Belief {
    pub rpm: f32,
    /// Manifold pressure, sensor volts.
    pub map_v: f32,
    /// Air the model expects in the cylinder, mg.
    pub air_mg: f32,
    pub load: f32,
    /// Best-torque advance the model believes in, degrees.
    pub mbt_adv: f32,
    /// Most advance the knock belief allows, degrees.
    pub knock_cap: f32,
    /// How much the air model is guessing here (variance of its prediction, mg^2).
    pub air_var: f32,
    pub lambda_meas: f32,
    pub throttle: f32,
    pub pedal: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Outcome {
    pub known: bool,
    /// Net work of the firing this decision controlled (half speed squared units).
    pub work: f32,
    /// What the model had predicted for it.
    pub work_pred: f32,
    pub knocked: bool,
    pub lambda: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Record {
    /// Counts every decision since power-up.
    pub seq: u64,
    pub t_us: u64,
    /// Which cylinder (in firing order) this spark belongs to.
    pub slot: u8,
    pub belief: Belief,
    pub decision: Decision,
    /// Spark advance and pulse width actually sent.
    pub adv_sent: f32,
    pub pw_us: f32,
    pub outcome: Outcome,
}

#[derive(Clone)]
pub struct BlackBox {
    recs: [Option<Record>; RECORDS],
    head: usize,
    pub total: u64,
}

impl Default for BlackBox {
    fn default() -> Self {
        BlackBox::new()
    }
}

impl BlackBox {
    pub const fn new() -> BlackBox {
        BlackBox { recs: [None; RECORDS], head: 0, total: 0 }
    }

    pub fn push(&mut self, mut r: Record) -> u64 {
        r.seq = self.total;
        self.recs[self.head] = Some(r);
        self.head = (self.head + 1) % RECORDS;
        self.total += 1;
        r.seq
    }

    /// The record with this sequence number, if it is still in the ring.
    pub fn get(&self, seq: u64) -> Option<&Record> {
        if seq >= self.total || self.total - seq > RECORDS as u64 {
            return None;
        }
        let back = (self.total - seq) as usize;
        let i = (self.head + RECORDS - back) % RECORDS;
        self.recs[i].as_ref()
    }

    pub fn get_mut(&mut self, seq: u64) -> Option<&mut Record> {
        if seq >= self.total || self.total - seq > RECORDS as u64 {
            return None;
        }
        let back = (self.total - seq) as usize;
        let i = (self.head + RECORDS - back) % RECORDS;
        self.recs[i].as_mut()
    }

    pub fn latest(&self) -> Option<&Record> {
        if self.total == 0 {
            None
        } else {
            self.get(self.total - 1)
        }
    }

    /// Oldest sequence number still held.
    pub fn oldest(&self) -> u64 {
        self.total.saturating_sub(RECORDS as u64)
    }
}
