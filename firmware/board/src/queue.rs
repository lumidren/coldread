//! The frames that wait while the ECU is thinking. A ring of bytes: one length byte, then the frame.
//!
//! Working out the engine's layout takes the ECU up to 110 million instructions in one step (docs/results/arm.json).
//! The pins go on being read meanwhile, twenty thousand times a second, and the ECU catches up afterwards.

/// The longest frame, in bytes.
pub const LONGEST: usize = 128;

pub struct Queue<const N: usize> {
    b: [u8; N],
    head: usize,
    used: usize,
    pub frames: usize,
    /// Frames thrown away because the ring was full. The ECU then sees a hole in time and loses the crank, which stops
    /// the engine. That is the safe end.
    pub lost: u32,
}

impl<const N: usize> Default for Queue<N> {
    fn default() -> Self {
        Queue::new()
    }
}

impl<const N: usize> Queue<N> {
    pub const fn new() -> Queue<N> {
        Queue { b: [0; N], head: 0, used: 0, frames: 0, lost: 0 }
    }

    pub fn push(&mut self, frame: &[u8]) -> bool {
        if frame.is_empty() || frame.len() > LONGEST || self.used + frame.len() + 1 > N {
            self.lost = self.lost.saturating_add(1);
            return false;
        }
        let mut at = (self.head + self.used) % N;
        for b in core::iter::once(frame.len() as u8).chain(frame.iter().copied()) {
            self.b[at] = b;
            at = if at + 1 == N { 0 } else { at + 1 };
        }
        self.used += frame.len() + 1;
        self.frames += 1;
        true
    }

    /// Copies the oldest frame out and returns its length.
    pub fn pop(&mut self, to: &mut [u8; LONGEST]) -> Option<usize> {
        if self.used == 0 {
            return None;
        }
        let n = self.b[self.head] as usize;
        let mut at = if self.head + 1 == N { 0 } else { self.head + 1 };
        for b in to.iter_mut().take(n) {
            *b = self.b[at];
            at = if at + 1 == N { 0 } else { at + 1 };
        }
        self.head = at;
        self.used -= n + 1;
        self.frames -= 1;
        Some(n)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_come_out_as_they_went_in() {
        let mut q = Queue::<1000>::new();
        let mut buf = [0u8; LONGEST];
        let (mut i, mut o) = (0u32, 0u32);
        let frame = |k: u32| -> std::vec::Vec<u8> { (0..1 + k % 97).map(|j| (k * 31 + j) as u8).collect() };
        for round in 0..5000 {
            for _ in 0..1 + round % 7 {
                if q.push(&frame(i)) {
                    i += 1;
                }
            }
            for _ in 0..1 + round % 5 {
                if let Some(n) = q.pop(&mut buf) {
                    assert_eq!(&buf[..n], &frame(o)[..]);
                    o += 1;
                }
            }
        }
        assert!(o > 5000 && q.lost > 0);
        assert_eq!(q.frames as u32, i - o);
    }
}
