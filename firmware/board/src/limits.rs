//! Keeps the eighteen current thresholds on their converters. The bus is slow, so only what changed is sent.
use crate::convert::trip_code;
use crate::pins::{DAC_ADDRESS, DAC_TRIP};
use coldread_wire::{EcuOut, N_OUT};

/// One message on the bus: the address, then three bytes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Message {
    pub address: u8,
    pub bytes: [u8; 3],
    out: u8,
    code: u16,
}

pub struct Limits {
    want: [u16; N_OUT],
    /// What the converter is known to hold. 0xFFFF: not known.
    sent: [u16; N_OUT],
}

impl Default for Limits {
    fn default() -> Self {
        Limits::new()
    }
}

impl Limits {
    pub const fn new() -> Limits {
        Limits { want: [4095; N_OUT], sent: [0xFFFF; N_OUT] }
    }

    /// A threshold that is not in use keeps its last value, so that a coil does not cost two messages a spark.
    pub fn ask(&mut self, out: &EcuOut) {
        for (w, c) in self.want.iter_mut().zip(&out.out) {
            if c.trip_ma > 0 {
                *w = trip_code(c.trip_ma);
            }
        }
    }

    /// What to send next. Nothing is taken for sent until `done` says so.
    pub fn next(&self) -> Option<Message> {
        let o = (0..N_OUT).find(|&o| self.want[o] != self.sent[o])?;
        let (place, code) = (DAC_TRIP[o], self.want[o]);
        // Command 3: write one channel and let it through at once (TI SBAS496B, table 6). Twelve bits, left-aligned.
        Some(Message { address: DAC_ADDRESS[place as usize / 8], bytes: [0x30 | place % 8, (code >> 4) as u8, (code << 4) as u8], out: o as u8, code })
    }

    /// The bus reports back. After a failure the message is sent again.
    pub fn done(&mut self, m: &Message, acknowledged: bool) {
        self.sent[m.out as usize] = if acknowledged { m.code } else { 0xFFFF };
    }

    /// Every output's threshold is where the ECU wants it.
    pub fn settled(&self) -> bool {
        self.want == self.sent
    }
}
