//! CAN: questions in, answers out, nothing else.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Frame {
    pub id: u32,
    pub extended: bool,
    pub len: u8,
    pub data: [u8; 8],
}

/// Everything the bus may ask for. No variant changes anything.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Ask {
    /// Speed, mixture, temperature, state.
    Status,
    /// How many black-box records there are, and the newest.
    BlackBox,
    /// What the doctor has found.
    Doctor,
    /// Version and identity.
    Identify,
}

/// Questions arrive on this identifier, answers leave on the next one.
pub const ASK_ID: u32 = 0x6C0;
pub const ANSWER_ID: u32 = 0x6C1;
/// Every question carries these bytes, so that stray traffic is not mistaken for one.
const MARK: [u8; 2] = [0xC0, 0x1D];
/// Answers per second, at most. A flood of questions costs nothing but unanswered questions.
pub const MAX_PER_SECOND: u32 = 50;

/// What a frame asks, if it asks anything.
pub fn parse(f: &Frame) -> Option<Ask> {
    if f.extended || f.id != ASK_ID || f.len != 3 || f.data[0..2] != MARK || f.data[3..] != [0; 5] {
        return None;
    }
    match f.data[2] {
        1 => Some(Ask::Status),
        2 => Some(Ask::BlackBox),
        3 => Some(Ask::Doctor),
        4 => Some(Ask::Identify),
        _ => None,
    }
}

/// A read-only snapshot. The bus side is handed a copy of this and never the ECU itself.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Snapshot {
    pub rpm: u16,
    pub lambda_milli: u16,
    pub coolant_c: i8,
    pub state: u8,
    pub records: u32,
    pub findings: u8,
    pub first_finding: u8,
    pub version: u32,
}

pub struct Bus {
    window_start_us: u64,
    sent: u32,
    pub dropped: u32,
}

impl Default for Bus {
    fn default() -> Self {
        Bus::new()
    }
}

impl Bus {
    pub const fn new() -> Bus {
        Bus { window_start_us: 0, sent: 0, dropped: 0 }
    }

    /// Answer one frame, or stay silent.
    pub fn serve(&mut self, f: &Frame, s: &Snapshot, now_us: u64) -> Option<Frame> {
        let ask = parse(f)?;
        if now_us.saturating_sub(self.window_start_us) >= 1_000_000 {
            self.window_start_us = now_us;
            self.sent = 0;
        }
        if self.sent >= MAX_PER_SECOND {
            self.dropped = self.dropped.saturating_add(1);
            return None;
        }
        self.sent += 1;
        let mut d = [0u8; 8];
        d[0] = ask as u8 + 1;
        match ask {
            Ask::Status => {
                d[1..3].copy_from_slice(&s.rpm.to_le_bytes());
                d[3..5].copy_from_slice(&s.lambda_milli.to_le_bytes());
                d[5] = s.coolant_c as u8;
                d[6] = s.state;
            }
            Ask::BlackBox => d[1..5].copy_from_slice(&s.records.to_le_bytes()),
            Ask::Doctor => {
                d[1] = s.findings;
                d[2] = s.first_finding;
            }
            Ask::Identify => d[1..5].copy_from_slice(&s.version.to_le_bytes()),
        }
        Some(Frame { id: ANSWER_ID, extended: false, len: 8, data: d })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn of_every_frame_shape_only_four_ask_anything() {
        // Every standard identifier, every length, and for the one identifier that is listened to,
        // every value of the command byte with right and wrong marks.
        let mut asked = 0;
        for id in 0..2048u32 {
            for len in 0..=8u8 {
                for extended in [false, true] {
                    for cmd in 0..=255u8 {
                        if id != ASK_ID && cmd > 5 {
                            break;
                        }
                        for mark in [[0xC0, 0x1D], [0x1D, 0xC0], [0, 0]] {
                            let f = Frame { id, extended, len, data: [mark[0], mark[1], cmd, 0, 0, 0, 0, 0] };
                            if parse(&f).is_some() {
                                asked += 1;
                                assert!(id == ASK_ID && !extended && len == 3 && (1..=4).contains(&cmd) && mark == [0xC0, 0x1D]);
                            }
                        }
                    }
                }
            }
        }
        assert_eq!(asked, 4);
    }

    #[test]
    fn asking_changes_nothing_and_a_flood_is_dropped() {
        let s = Snapshot { rpm: 900, ..Snapshot::default() };
        let before = s;
        let mut bus = Bus::new();
        let ask = Frame { id: ASK_ID, extended: false, len: 3, data: [0xC0, 0x1D, 1, 0, 0, 0, 0, 0] };
        let answered = (0..10_000u64).filter(|k| bus.serve(&ask, &s, k * 10).is_some()).count();
        assert_eq!(answered as u32, MAX_PER_SECOND);
        assert_eq!(bus.dropped, 10_000 - MAX_PER_SECOND);
        assert_eq!(s, before);
        assert!(bus.serve(&ask, &s, 1_500_000).is_some(), "a flood must not silence it for good");
    }
}
