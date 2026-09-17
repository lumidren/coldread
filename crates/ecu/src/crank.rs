//! The crank sensor: learning an unknown trigger wheel, then tracking it.
//!
//! Nothing here knows what pattern to expect. It watches tooth periods, finds the
//! reference gap by comparing each period with the mean of its two neighbours
//! (which cancels the steady speed change of a compression stroke), counts teeth
//! between gaps, and accepts a wheel only when three turns in a row agree.

use coldread_wire::Micros;

/// Most slots per turn this decoder will accept.
pub const MAX_SLOTS: usize = 120;
const RING: usize = 96;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CrankState {
    /// No edges, or too few to say anything.
    Still,
    /// Edges are arriving and the wheel is being worked out.
    Learning,
    /// Pattern known, position known.
    Synced,
    /// Pattern known, position lost. Waiting for the next gap.
    Lost,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CrankFault {
    None,
    /// Hundreds of teeth and never a gap: nothing marks a position on this wheel.
    NoReference,
    /// Gaps appear, but the count between them keeps changing.
    Inconsistent,
    /// More slots than the decoder holds.
    TooFine,
}

#[derive(Clone, Copy, Debug)]
pub struct Tooth {
    /// Slots covered by the period that just ended (more than 1 across the gap).
    pub span: u16,
    /// Mean speed over that period, rad/s.
    pub omega: f32,
}

#[derive(Clone, Debug)]
pub struct Crank {
    pub state: CrankState,
    pub fault: CrankFault,
    /// Slots per turn, counting the missing ones.
    pub slots: u16,
    pub missing: u8,
    /// Real teeth per turn.
    pub teeth: u16,
    /// Index of the last tooth seen. 0 is the first tooth after the gap.
    pub tooth: u16,
    /// Unwrapped slot number of the last tooth. `abs_slot % slots == tooth`.
    pub abs_slot: u64,
    pub t_tooth: Micros,
    pub us_per_slot: f32,
    pub n_edges: u32,
    /// Counts every time position was lost after it had been known.
    pub resyncs: u16,
    last_edge: Micros,
    p: [u32; 3],
    ps: [f32; 3],
    spans: [u16; 3],
    r_hist: [f32; 5],
    n_r: u8,
    span_prev: u16,
    edge_no: u32,
    tooth0_edge: u32,
    hist: [(u16, u8); 3],
    n_hist: u8,
    gaps_seen: u16,
    sync_err: u8,
    ring_mid: [f64; RING],
    ring_w: [f32; RING],
    ring_span: [u16; RING],
    ring_head: usize,
    ring_len: usize,
}

impl Default for Crank {
    fn default() -> Self {
        Crank::new()
    }
}

impl Crank {
    pub const fn new() -> Crank {
        Crank {
            state: CrankState::Still,
            fault: CrankFault::None,
            slots: 0,
            missing: 0,
            teeth: 0,
            tooth: 0,
            abs_slot: 0,
            t_tooth: 0,
            us_per_slot: 0.0,
            n_edges: 0,
            resyncs: 0,
            last_edge: 0,
            p: [0; 3],
            ps: [0.0; 3],
            spans: [1; 3],
            r_hist: [0.0; 5],
            n_r: 0,
            span_prev: 1,
            edge_no: 0,
            tooth0_edge: 0,
            hist: [(0, 0); 3],
            n_hist: 0,
            gaps_seen: 0,
            sync_err: 0,
            ring_mid: [0.0; RING],
            ring_w: [0.0; RING],
            ring_span: [1; RING],
            ring_head: 0,
            ring_len: 0,
        }
    }

    pub fn learned(&self) -> bool {
        self.slots > 0
    }
    pub fn synced(&self) -> bool {
        self.state == CrankState::Synced
    }
    /// Degrees per slot.
    pub fn pitch(&self) -> f32 {
        if self.slots > 0 {
            360.0 / self.slots as f32
        } else {
            0.0
        }
    }
    pub fn rpm(&self) -> f32 {
        if self.us_per_slot > 0.0 && self.slots > 0 {
            60.0e6 / (self.us_per_slot * self.slots as f32)
        } else if self.p[0] > 0 && self.state == CrankState::Learning {
            // Before the wheel is known there is only an edge rate.
            0.0
        } else {
            0.0
        }
    }
    /// Edge rate, Hz. Known before the wheel is.
    pub fn edge_hz(&self) -> f32 {
        if self.p[0] > 0 {
            1.0e6 / self.p[0] as f32
        } else {
            0.0
        }
    }

    /// Call every tick. Notices that the crank has stopped.
    pub fn tick(&mut self, now: Micros) {
        if self.state != CrankState::Still && now.saturating_sub(self.last_edge) > 300_000 {
            self.state = CrankState::Still;
            self.us_per_slot = 0.0;
            self.p = [0; 3];
            self.n_hist = 0;
            self.gaps_seen = 0;
            self.ring_len = 0;
            if self.learned() {
                self.resyncs = self.resyncs.saturating_add(1);
            }
        }
    }

    /// Unwrapped position at time `t`, in slots, extrapolated from the last tooth.
    pub fn pos_at(&self, t: Micros) -> f64 {
        if self.us_per_slot <= 0.0 {
            return self.abs_slot as f64;
        }
        let dt = t as f64 - self.t_tooth as f64;
        self.abs_slot as f64 + (dt / self.us_per_slot as f64).clamp(-4.0, (self.missing as f64) + 2.5)
    }

    /// Time at which the crank will reach unwrapped position `x` (slots), as seen from the last tooth.
    pub fn time_of(&self, x: f64) -> f64 {
        self.t_tooth as f64 + (x - self.abs_slot as f64) * self.us_per_slot as f64
    }

    /// One crank edge. Returns the tooth that just completed, once the wheel is known.
    pub fn on_edge(&mut self, t: Micros) -> Option<Tooth> {
        self.n_edges = self.n_edges.wrapping_add(1);
        self.edge_no = self.edge_no.wrapping_add(1);
        if self.state == CrankState::Still {
            self.last_edge = t;
            self.state = if self.learned() { CrankState::Lost } else { CrankState::Learning };
            return None;
        }
        let p = (t.saturating_sub(self.last_edge)).min(u32::MAX as u64) as u32;
        self.last_edge = t;
        if p == 0 {
            return None;
        }
        self.p = [p, self.p[0], self.p[1]];

        match self.state {
            CrankState::Synced => {
                let next = self.tooth + 1;
                let span = if next >= self.teeth { self.missing as u16 + 1 } else { 1 };
                self.tooth = if next >= self.teeth { 0 } else { next };
                self.abs_slot += span as u64;
                self.t_tooth = t;
                let per_slot = p as f32 / span as f32;
                // Compare the period before this one with the mean of its two neighbours, slot for
                // slot. A steady speed change cancels; a lost or extra tooth does not.
                self.ps = [per_slot, self.ps[0], self.ps[1]];
                self.spans = [span, self.spans[0], self.spans[1]];
                // Only plain teeth are judged: across the gap the speed can bend too much.
                if self.ps[2] > 0.0 && self.spans == [1, 1, 1] {
                    let r = self.ps[1] / (0.5 * (self.ps[0] + self.ps[2]));
                    // Loose: a small engine catching on one cylinder really does change speed this fast.
                    if !(0.45..=2.2).contains(&r) {
                        self.sync_err += 2;
                    } else if self.sync_err > 0 {
                        self.sync_err -= 1;
                    }
                }
                // Once a turn: is the gap where it should be? If a tooth was dropped or added, the
                // period expected to be the long one is an ordinary one, and this catches it.
                if span > 1 && self.ps[1] > 0.0 {
                    let q = per_slot / self.ps[1];
                    if !(0.5..=2.0).contains(&q) {
                        self.sync_err += 2;
                    }
                }
                self.us_per_slot = per_slot;
                self.span_prev = span;
                if self.sync_err >= 2 {
                    self.state = CrankState::Lost;
                    self.resyncs = self.resyncs.saturating_add(1);
                    self.sync_err = 0;
                    self.ring_len = 0;
                    return None;
                }
                let omega = span as f32 * (core::f32::consts::TAU / self.slots as f32) / (p as f32 * 1.0e-6);
                self.push(self.abs_slot as f64 - span as f64 * 0.5, omega, span);
                Some(Tooth { span, omega })
            }
            CrankState::Learning | CrankState::Lost => {
                if let Some(r) = self.gap_ratio() {
                    // The gap period ended at the previous edge. That edge was tooth 0; this one is tooth 1.
                    let t0_edge = self.edge_no.wrapping_sub(1);
                    let count = t0_edge.wrapping_sub(self.tooth0_edge);
                    self.tooth0_edge = t0_edge;
                    self.gaps_seen = self.gaps_seen.saturating_add(1);
                    if self.state == CrankState::Lost {
                        self.lock(t, p);
                        return None;
                    }
                    if self.gaps_seen >= 2 && count >= 2 && count < 2 * MAX_SLOTS as u32 {
                        self.hist = [(count as u16, 0), self.hist[0], self.hist[1]];
                        self.n_hist = (self.n_hist + 1).min(3);
                        self.r_hist = [r, self.r_hist[0], self.r_hist[1], self.r_hist[2], self.r_hist[3]];
                        self.n_r = (self.n_r + 1).min(5);
                        if self.n_hist == 3 && self.hist[0] == self.hist[1] && self.hist[1] == self.hist[2] {
                            match self.pick_missing(count as u16) {
                                Some(missing) if count as usize + missing as usize <= MAX_SLOTS => {
                                    self.teeth = count as u16;
                                    self.missing = missing;
                                    self.slots = count as u16 + missing as u16;
                                    self.fault = CrankFault::None;
                                    self.lock(t, p);
                                }
                                Some(_) => self.fault = CrankFault::TooFine,
                                None => self.fault = CrankFault::Inconsistent,
                            }
                        } else if self.gaps_seen > 14 {
                            self.fault = CrankFault::Inconsistent;
                        }
                    }
                } else if self.state == CrankState::Learning && self.gaps_seen == 0 && self.edge_no > 300 {
                    self.fault = CrankFault::NoReference;
                }
                None
            }
            CrankState::Still => None,
        }
    }

    fn lock(&mut self, t: Micros, p: u32) {
        self.state = CrankState::Synced;
        self.tooth = 1;
        // Keep the 720-degree parity of any earlier lock out of it: the caller decides what phase means.
        let turns = self.abs_slot / self.slots as u64 + 2;
        self.abs_slot = turns * self.slots as u64 + 1;
        self.t_tooth = t;
        self.us_per_slot = p as f32;
        self.span_prev = 1;
        self.ps = [0.0; 3];
        self.spans = [1; 3];
        self.sync_err = 0;
        self.ring_len = 0;
    }

    /// Was the period before the newest one a reference gap? Returns how many times longer it
    /// was than the mean of its neighbours.
    fn gap_ratio(&self) -> Option<f32> {
        let [p0, p1, p2] = self.p;
        if p0 == 0 || p1 == 0 || p2 == 0 {
            return None;
        }
        let r = p1 as f32 / (0.5 * (p0 as f32 + p2 as f32));
        let flank = p0 as f32 / p2 as f32;
        if r > 1.5 && r < 5.5 && flank > 0.3 && flank < 3.3 {
            Some(r)
        } else {
            None
        }
    }

    /// How many teeth are missing, from the gap ratios seen so far. A gap that sits where the
    /// crank slows for a compression looks longer than it is, so the ratio alone can be one
    /// off. Wheels are cut on indexing heads: the slot count divides by 4 or by 6. That breaks ties.
    fn pick_missing(&self, count: u16) -> Option<u8> {
        let n = self.n_r as usize;
        if n == 0 {
            return None;
        }
        let mut v = [0.0f32; 5];
        v[..n].copy_from_slice(&self.r_hist[..n]);
        for i in 1..n {
            let mut j = i;
            while j > 0 && v[j - 1] > v[j] {
                v.swap(j - 1, j);
                j -= 1;
            }
        }
        let med = v[n / 2];
        let mut best = (f32::MAX, 0u8);
        for m in 1..=3u8 {
            let slots = count + m as u16;
            let round = slots % 4 == 0 || slots % 6 == 0;
            let cost = libm::fabsf(med - (m as f32 + 1.0)) + if round { 0.0 } else { 0.8 };
            if cost < best.0 {
                best = (cost, m);
            }
        }
        if best.0 < 1.3 {
            Some(best.1)
        } else {
            None
        }
    }

    fn push(&mut self, mid: f64, w: f32, span: u16) {
        self.ring_mid[self.ring_head] = mid;
        self.ring_w[self.ring_head] = w;
        self.ring_span[self.ring_head] = span;
        self.ring_head = (self.ring_head + 1) % RING;
        self.ring_len = (self.ring_len + 1).min(RING);
    }

    /// Speed (rad/s) at unwrapped position `x`, by straight-line interpolation between
    /// the mid-points of the tooth periods on either side. None until both sides exist.
    pub fn omega_at(&self, x: f64) -> Option<f32> {
        let mut hi: Option<(f64, f32)> = None;
        for k in 0..self.ring_len {
            let i = (self.ring_head + RING - 1 - k) % RING;
            let (m, w) = (self.ring_mid[i], self.ring_w[i]);
            if m >= x {
                hi = Some((m, w));
            } else {
                let (mh, wh) = hi?;
                let f = ((x - m) / (mh - m)) as f32;
                return Some(w + (wh - w) * f);
            }
        }
        None
    }

    /// Half the speed squared at `x`: kinetic energy per unit inertia.
    pub fn energy_at(&self, x: f64) -> Option<f32> {
        self.omega_at(x).map(|w| 0.5 * w * w)
    }

    /// Mean speed over `x - half .. x + half` slots, from the time the crank took to cross it.
    /// At speed, one tooth period is so short that timer jitter swamps it; a span of several
    /// teeth is timed by its two end edges only, so the error shrinks with the span.
    /// Falls back to interpolation when the window holds fewer than two periods.
    pub fn omega_mean(&self, x: f64, half: f64) -> Option<f32> {
        if half < 1.0 {
            return self.omega_at(x);
        }
        let mut newest: Option<f64> = None;
        let (mut slots, mut time) = (0.0f64, 0.0f64);
        let mut k_used = 0;
        for k in 0..self.ring_len {
            let i = (self.ring_head + RING - 1 - k) % RING;
            let m = self.ring_mid[i];
            if newest.is_none() {
                newest = Some(m);
            }
            if m > x + half {
                continue;
            }
            if m < x - half {
                break;
            }
            let span = self.ring_span[i] as f64;
            slots += span;
            time += span / self.ring_w[i] as f64;
            k_used += 1;
        }
        // The window must be complete on the new side before it is used.
        if newest? < x + half {
            return None;
        }
        if k_used < 2 || time <= 0.0 {
            return self.omega_at(x);
        }
        Some((slots / time) as f32)
    }
}

#[cfg(test)]
mod tests {
    extern crate std;
    use super::*;
    use std::vec::Vec;

    /// Edge times for a wheel turning with a speed that wobbles like a cranking engine.
    fn edges(slots: usize, missing: usize, turns: usize, rpm: f64, wobble: f64, events_per_turn: f64) -> Vec<u64> {
        let mut out = Vec::new();
        let mut t = 0.0f64;
        let mut ang = 0.0f64;
        let step = 0.01f64;
        let mut next_tooth = 0usize;
        let total = turns * slots;
        while next_tooth < total {
            let w = rpm * 6.0 * (1.0 + wobble * (ang.to_radians() * events_per_turn).cos());
            ang += step;
            t += step / w * 1.0e6;
            let slot_ang = next_tooth as f64 * 360.0 / slots as f64 + 13.0;
            if ang >= slot_ang {
                if next_tooth % slots < slots - missing {
                    out.push(t as u64);
                }
                next_tooth += 1;
            }
        }
        out
    }

    fn learn(slots: usize, missing: usize, wobble: f64, ev: f64) -> Crank {
        let mut c = Crank::new();
        for t in edges(slots, missing, 8, 220.0, wobble, ev) {
            c.on_edge(t);
        }
        c
    }

    #[test]
    fn learns_common_wheels_while_speed_wobbles() {
        for &(s, m) in &[(60usize, 2usize), (36, 1), (36, 2), (24, 1), (30, 1), (12, 1), (60, 1), (48, 2)] {
            for &(wob, ev) in &[(0.0, 2.0), (0.18, 2.0), (0.25, 1.0), (0.08, 4.0)] {
                let c = learn(s, m, wob, ev);
                assert_eq!(c.fault, CrankFault::None, "{s}-{m} wobble {wob}");
                assert_eq!((c.slots as usize, c.missing as usize), (s, m), "{s}-{m} wobble {wob} ev {ev}");
                assert!(c.synced());
            }
        }
    }

    #[test]
    fn a_wheel_with_no_gap_is_refused() {
        let mut c = Crank::new();
        for t in edges(24, 0, 16, 220.0, 0.15, 2.0) {
            c.on_edge(t);
        }
        assert_eq!(c.fault, CrankFault::NoReference);
        assert!(!c.learned());
    }

    #[test]
    fn position_and_speed_follow_the_wheel() {
        let es = edges(60, 2, 10, 300.0, 0.0, 2.0);
        let mut c = Crank::new();
        let mut last = None;
        for &t in &es {
            if let Some(tooth) = c.on_edge(t) {
                last = Some(tooth);
            }
        }
        assert!(c.synced());
        assert_eq!(c.abs_slot % 60, c.tooth as u64);
        assert!((c.rpm() - 300.0).abs() < 2.0, "{}", c.rpm());
        let w = last.unwrap().omega;
        assert!((w - 300.0 * core::f32::consts::TAU / 60.0).abs() < 0.3);
        // Interpolated speed exists a little behind the newest tooth.
        assert!(c.omega_at(c.abs_slot as f64 - 3.0).is_some());
        assert!(c.omega_at(c.abs_slot as f64 + 3.0).is_none());
    }

    #[test]
    fn a_dropped_tooth_is_noticed_and_recovered() {
        let mut es = edges(36, 1, 14, 400.0, 0.05, 2.0);
        let mut c = Crank::new();
        let cut = 35 * 6 + 9;
        es.remove(cut);
        es.remove(cut + 40);
        for &t in &es {
            c.on_edge(t);
        }
        assert!(c.resyncs >= 1);
        assert!(c.synced(), "should find the gap again");
        assert_eq!((c.slots, c.missing), (36, 1));
    }
}
