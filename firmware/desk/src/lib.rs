//! What both desk programs share: the pin frames on a socket, and a running hash of them.

use std::io::{Read, Result, Write};

/// FNV-1a over every frame that crossed the wires.
#[derive(Clone, Copy)]
pub struct Hash(pub u64);

impl Default for Hash {
    fn default() -> Self {
        Hash(0xCBF2_9CE4_8422_2325)
    }
}

impl Hash {
    pub fn add(&mut self, bytes: &[u8]) {
        for b in bytes {
            self.0 = (self.0 ^ *b as u64).wrapping_mul(0x0000_0100_0000_01B3);
        }
    }
}

pub fn send(s: &mut impl Write, b: &[u8]) -> Result<()> {
    s.write_all(b)
}

pub fn receive<const N: usize>(s: &mut impl Read) -> Result<[u8; N]> {
    let mut b = [0u8; N];
    s.read_exact(&mut b)?;
    Ok(b)
}

/// The person at the desk: turn the key at 2.5 s, let go once the engine carries itself.
#[derive(Default)]
pub struct Key {
    carried: u32,
    released: bool,
}

impl Key {
    pub fn cranking(&mut self, t_us: u64, rpm: f64) -> bool {
        self.carried = if rpm > 480.0 { self.carried + 1 } else { 0 };
        self.released |= self.carried > 6000;
        t_us > 2_500_000 && !self.released
    }
}
