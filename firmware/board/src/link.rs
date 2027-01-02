//! The serial pair between the two processors. Four bytes each way, every millisecond.
//!
//! The safety core uses one thing from it: which sensor inputs have their pull-up on, so that it knows which of them
//! can be a thermistor. It takes no limit, no time and no order from the clever half.

/// What the safety core reports.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Report {
    pub bench_link: bool,
    pub armed: bool,
    pub relay: bool,
    pub stuck: bool,
    pub overheated: bool,
}

const FROM_CLEVER: u8 = 0xA5;
const FROM_SAFETY: u8 = 0x5A;

fn check(b: &[u8]) -> u8 {
    b.iter().fold(0xFF, |c, x| {
        let mut c = c ^ x;
        for _ in 0..8 {
            c = if c & 0x80 != 0 { c << 1 ^ 0x31 } else { c << 1 };
        }
        c
    })
}

fn seal(head: u8, a: u8, b: u8) -> [u8; 4] {
    [head, a, b, check(&[head, a, b])]
}

pub fn pullups(mask: u16) -> [u8; 4] {
    seal(FROM_CLEVER, mask as u8, (mask >> 8) as u8 & 15)
}

pub fn report(r: Report) -> [u8; 4] {
    seal(FROM_SAFETY, r.bench_link as u8 | (r.armed as u8) << 1 | (r.relay as u8) << 2 | (r.stuck as u8) << 3 | (r.overheated as u8) << 4, 0)
}

/// Finds whole messages in a stream of bytes.
#[derive(Default)]
pub struct Ear {
    last: [u8; 4],
}

impl Ear {
    pub const fn new() -> Ear {
        Ear { last: [0; 4] }
    }
    fn hear(&mut self, head: u8, byte: u8) -> Option<(u8, u8)> {
        let [_, a, b, c] = self.last;
        self.last = [a, b, c, byte];
        (a == head && check(&[a, b, c]) == byte).then_some((b, c))
    }
    pub fn pullups(&mut self, byte: u8) -> Option<u16> {
        self.hear(FROM_CLEVER, byte).map(|(a, b)| a as u16 | (b as u16 & 15) << 8)
    }
    pub fn report(&mut self, byte: u8) -> Option<Report> {
        self.hear(FROM_SAFETY, byte).map(|(a, _)| Report { bench_link: a & 1 != 0, armed: a & 2 != 0, relay: a & 4 != 0, stuck: a & 8 != 0, overheated: a & 16 != 0 })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_single_bit_error_is_noticed() {
        let good = pullups(0x5A5);
        for bit in 0..32 {
            let mut m = good;
            m[bit / 8] ^= 1 << (bit % 8);
            let mut e = Ear::new();
            assert!(m.iter().all(|b| e.pullups(*b).is_none()), "bit {bit}");
        }
        let mut e = Ear::new();
        let heard: std::vec::Vec<_> = [7, 0xA5, 9].iter().chain(&good).filter_map(|b| e.pullups(*b)).collect();
        assert_eq!(heard, [0x5A5]);
    }
}
