//! Top dead centre from the compression rhythm.
//!
//! While the starter turns an engine with no fuel and no spark, every compression
//! stroke takes kinetic energy out of the crank and gives it back after top dead
//! centre. Averaged over a few cycles, the number of dips in 720 degrees is the
//! cylinder count.
//!
//! The bottom of a dip is NOT top dead centre. The starter pushes hardest when the
//! crank is slowest, so the bottom sits 7 to 21 degrees early (measured: see
//! docs/identifiability.md). So the profile is fitted with a small physical model:
//!
//!   energy(angle) = k0 + v * I(battery sag) - sum_i A_i * bump(angle - c_i; CR) - e * sum_i lost(angle - c_i)
//!
//! `I(x)` is the running integral of x minus its mean. The second term is the
//! starter: its torque follows its current, and its current shows as battery sag
//! at the ECU's own supply pin (the idea behind cranking-current compression
//! testers). If the supply does not sag, a torque that falls with speed is assumed
//! instead. `bump` is the work
//! stored in gas compressed adiabatically by a slider-crank, symmetric about TDC.
//! `lost` is the part of that work that does not come back (heat, blow-by).
//! `k0`, `v`, `e` and every `A_i` are solved by linear least squares; every
//! centre `c_i` and the compression ratio `CR` by coordinate search. The centres
//! are the firing TDCs, the amplitudes are relative compression, and the curvature
//! of the misfit gives an honest uncertainty.
//!
//! What this cannot tell: for an engine whose firing pattern repeats every 360
//! degrees, which of the two turns is the compression one. That is the 360-degree
//! problem and it is solved elsewhere (`phase.rs`).

use crate::crank::MAX_SLOTS;
use crate::math::{wrap, wrap_signed};
use libm::{cosf, fabsf, powf, roundf, sqrtf};

pub const MAX_BINS: usize = 2 * MAX_SLOTS;
pub const MAX_CYL: usize = 8;

/// What is left after the fit, degrees. Kept at zero: the leftover error changes sign with
/// cylinder count (docs/identifiability.md), so no single correction is honest.
pub const TDC_BIAS_DEG: f32 = 0.0;
/// Uncertainty that averaging cannot remove, degrees, one standard deviation. Set from the
/// development engines: a floor, more when compressions overlap, and a share of the tooth pitch.
pub const SIGMA_FLOOR_DEG: f32 = 2.0;
pub const SIGMA_OVERLAP_DEG: f32 = 2.5;
pub const SIGMA_PER_PITCH: f32 = 0.03;
/// Fewest teeth between two compressions for the fit to be trusted.
pub const MIN_BINS_PER_EVENT: f32 = 8.0;

const GAMMA_M1: f32 = 0.32;
const ROD: f32 = 0.30;
/// The bump is taken as zero outside this many degrees from TDC (valves are open by then).
const BUMP_HALF_DEG: usize = 135;
const MAX_LIN: usize = MAX_CYL + 3;
const FIXED: usize = 3;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Found {
    pub n: u8,
    /// Firing TDC angles in the ECU's own 720-degree frame, ascending.
    pub tdc: [f32; MAX_CYL],
    /// Fitted compression amplitude of each cylinder, as a fraction of mean kinetic energy.
    pub depth: [f32; MAX_CYL],
    /// One standard deviation of the TDC estimate, degrees (worst cylinder).
    pub sigma_deg: f32,
    /// The pattern repeats every 360 degrees, so the crank alone cannot tell the turns apart.
    pub symmetric: bool,
    /// Dip size over noise.
    pub snr: f32,
    /// Effective compression ratio that best explains the width of the dips.
    pub cr_eff: f32,
    /// Share of the profile's variance the model explains, 0 to 1.
    pub fit: f32,
    /// Fitted starter gain.
    pub starter_b: f32,
    /// The starter's torque was read from battery sag (true) or assumed to fall with speed (false).
    pub by_voltage: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RhythmError {
    /// Not enough steady cycles yet.
    NotReady,
    /// Nothing rises above the noise.
    NoRhythm,
    /// More dips than cylinders this ECU can drive.
    TooMany,
    /// The profile does not look like any number of compressions.
    PoorFit,
    /// Too few teeth between compressions to place top dead centre.
    TooCoarse,
}

#[derive(Clone, Debug)]
pub struct Rhythm {
    bins: usize,
    cur: [f32; MAX_BINS],
    filled: u16,
    cur_cycle: u64,
    prev_mean: f32,
    acc: [f32; MAX_BINS],
    acc2: [f32; MAX_BINS],
    cur_v: [f32; MAX_BINS],
    acc_v: [f32; MAX_BINS],
    /// Bins that only ever held interpolated values (the reference gap).
    gap: [bool; MAX_BINS],
    pub cycles: u16,
    /// Read the starter's torque from battery sag. Off only to measure what that is worth.
    pub use_sag: bool,
}

impl Default for Rhythm {
    fn default() -> Self {
        Rhythm::new()
    }
}

struct Model<'a> {
    m: usize,
    pitch: f32,
    d: &'a [f32; MAX_BINS],
    wgt: &'a [f32; MAX_BINS],
    /// Running integral of the starter's drive, minus its mean.
    drive: &'a [f32; MAX_BINS],
    n: usize,
    tab: [f32; BUMP_HALF_DEG + 2],
}

impl<'a> Model<'a> {
    fn set_cr(&mut self, cr: f32) {
        let vc = 1.0 / (cr - 1.0);
        let pot = |deg: f32| {
            let a = deg.to_radians();
            let x = 0.5 * (1.0 - cosf(a)) + 0.125 * ROD * (1.0 - cosf(2.0 * a));
            powf((vc + x) / (vc + 1.0), -GAMMA_M1)
        };
        let edge = pot(BUMP_HALF_DEG as f32);
        let top = pot(0.0) - edge;
        for k in 0..=BUMP_HALF_DEG {
            self.tab[k] = (pot(k as f32) - edge) / top;
        }
        self.tab[BUMP_HALF_DEG + 1] = 0.0;
    }

    fn bump(&self, phi: f32) -> f32 {
        let a = fabsf(wrap_signed(phi, 720.0));
        if a >= BUMP_HALF_DEG as f32 {
            return 0.0;
        }
        let k = a as usize;
        let f = a - k as f32;
        self.tab[k] + (self.tab[k + 1] - self.tab[k]) * f
    }

    /// Energy that has not come back yet, as a fraction of the bump: 0 before TDC, rising to 1
    /// as the gas expands, then paid back evenly over the cycle so that the term is periodic.
    fn lost(&self, phi: f32) -> f32 {
        let a = wrap(phi, 720.0);
        let gone = if a >= BUMP_HALF_DEG as f32 {
            1.0
        } else {
            let k = a as usize;
            1.0 - (self.tab[k] + (self.tab[k + 1] - self.tab[k]) * (a - k as f32))
        };
        gone - a / 720.0
    }

    fn row(&self, b: usize, c: &[f32; MAX_CYL], row: &mut [f32; MAX_LIN]) {
        let ang = (b as f32 + 0.5) * self.pitch;
        row[0] = 1.0;
        row[1] = self.drive[b];
        let mut l = 0.0;
        for i in 0..self.n {
            row[FIXED + i] = -self.bump(ang - c[i]);
            l += self.lost(ang - c[i]);
        }
        row[2] = -l;
    }

    /// Solve the linear part for the given centres. Returns the weighted misfit and fills `lin`
    /// with [k0, v, e, A_0..A_n).
    fn solve(&self, c: &[f32; MAX_CYL], lin: &mut [f32; MAX_LIN]) -> f32 {
        // A starter cannot pull backwards and gas cannot return more work than it took.
        // If the free fit says otherwise, pin that term at zero and fit again.
        let mut off = [false; FIXED];
        for _ in 0..FIXED {
            let v = self.solve_masked(c, lin, &off);
            if lin[1] < 0.0 && !off[1] {
                off[1] = true;
            } else if lin[2] < 0.0 && !off[2] {
                off[2] = true;
            } else {
                return v;
            }
        }
        self.solve_masked(c, lin, &off)
    }

    fn solve_masked(&self, c: &[f32; MAX_CYL], lin: &mut [f32; MAX_LIN], off: &[bool; FIXED]) -> f32 {
        let k = self.n + FIXED;
        let mut ata = [[0.0f32; MAX_LIN + 1]; MAX_LIN];
        let mut row = [0.0f32; MAX_LIN];
        for b in 0..self.m {
            let w = self.wgt[b];
            if w == 0.0 {
                continue;
            }
            self.row(b, c, &mut row);
            for (i, o) in off.iter().enumerate() {
                if *o {
                    row[i] = 0.0;
                }
            }
            for i in 0..k {
                for j in i..k {
                    ata[i][j] += w * row[i] * row[j];
                }
                ata[i][MAX_LIN] += w * row[i] * self.d[b];
            }
        }
        for i in 0..k {
            for j in 0..i {
                ata[i][j] = ata[j][i];
            }
            ata[i][i] += 1.0e-6 * (1.0 + ata[i][i]);
        }
        // Gaussian elimination with partial pivoting.
        for col in 0..k {
            let mut piv = col;
            for r in col + 1..k {
                if fabsf(ata[r][col]) > fabsf(ata[piv][col]) {
                    piv = r;
                }
            }
            ata.swap(col, piv);
            let p = ata[col][col];
            if fabsf(p) < 1.0e-12 {
                return f32::MAX;
            }
            for r in col + 1..k {
                let f = ata[r][col] / p;
                if f != 0.0 {
                    for j in col..k {
                        ata[r][j] -= f * ata[col][j];
                    }
                    ata[r][MAX_LIN] -= f * ata[col][MAX_LIN];
                }
            }
        }
        for i in (0..k).rev() {
            let mut s = ata[i][MAX_LIN];
            for j in i + 1..k {
                s -= ata[i][j] * lin[j];
            }
            lin[i] = s / ata[i][i];
        }
        for (i, o) in off.iter().enumerate() {
            if *o {
                lin[i] = 0.0;
            }
        }
        self.misfit(c, lin)
    }

    fn misfit(&self, c: &[f32; MAX_CYL], lin: &[f32; MAX_LIN]) -> f32 {
        let k = self.n + FIXED;
        let mut row = [0.0f32; MAX_LIN];
        let mut s = 0.0f32;
        for b in 0..self.m {
            let w = self.wgt[b];
            if w == 0.0 {
                continue;
            }
            self.row(b, c, &mut row);
            let mut y = 0.0;
            for i in 0..k {
                y += lin[i] * row[i];
            }
            let e = self.d[b] - y;
            s += w * e * e;
        }
        s
    }
}

impl Rhythm {
    pub const fn new() -> Rhythm {
        Rhythm {
            bins: 0,
            cur: [f32::NAN; MAX_BINS],
            filled: 0,
            cur_cycle: 0,
            prev_mean: 0.0,
            acc: [0.0; MAX_BINS],
            acc2: [0.0; MAX_BINS],
            cur_v: [0.0; MAX_BINS],
            acc_v: [0.0; MAX_BINS],
            gap: [false; MAX_BINS],
            cycles: 0,
            use_sag: true,
        }
    }

    pub fn reset(&mut self, slots: u16) {
        let use_sag = self.use_sag;
        *self = Rhythm::new();
        self.use_sag = use_sag;
        self.bins = 2 * slots as usize;
    }

    /// Feed one completed tooth period: it ended at `abs_slot`, covered `span` slots, at mean
    /// speed `omega`, with mean battery voltage `vbatt`.
    pub fn on_tooth(&mut self, abs_slot: u64, span: u16, omega: f32, vbatt: f32) {
        if self.bins == 0 {
            return;
        }
        let m = self.bins as u64;
        let first = abs_slot - span as u64;
        for s in first..abs_slot {
            let cyc = s / m;
            if cyc != self.cur_cycle {
                self.finish_cycle();
                self.cur_cycle = cyc;
            }
            let b = (s % m) as usize;
            // A gap period only gives a mean over several slots; leave those for interpolation.
            self.cur[b] = if span > 1 { f32::NAN } else { omega * omega };
            self.gap[b] = span > 1;
            self.cur_v[b] = vbatt;
            self.filled += 1;
        }
    }

    fn finish_cycle(&mut self) {
        let m = self.bins;
        let complete = self.filled as usize == m;
        self.filled = 0;
        if !complete {
            self.cur[..m].fill(f32::NAN);
            return;
        }
        // Fill each run of gap slots with a straight line between its neighbours (around the circle).
        let Some(start) = (0..m).find(|&b| !self.cur[b].is_nan()) else {
            return;
        };
        let mut k = 1;
        while k < m {
            let b = (start + k) % m;
            if !self.cur[b].is_nan() {
                k += 1;
                continue;
            }
            let mut len = 1;
            while len < m && self.cur[(b + len) % m].is_nan() {
                len += 1;
            }
            let a = self.cur[(b + m - 1) % m];
            let c = self.cur[(b + len) % m];
            for j in 0..len {
                self.cur[(b + j) % m] = a + (c - a) * (j + 1) as f32 / (len + 1) as f32;
            }
            k += len;
        }
        let mean = self.cur[..m].iter().sum::<f32>() / m as f32;
        let prev = self.prev_mean;
        self.prev_mean = mean;
        if prev <= 0.0 || mean <= 0.0 || fabsf(mean / prev - 1.0) > 0.25 {
            // Spinning up or slowing down: not a fair sample.
            self.cur[..m].fill(f32::NAN);
            return;
        }
        let slope = (mean - prev) / m as f32;
        for b in 0..m {
            let d = (self.cur[b] - slope * (b as f32 - 0.5 * m as f32)) / mean - 1.0;
            self.acc[b] += d;
            self.acc2[b] += d * d;
            self.acc_v[b] += self.cur_v[b];
        }
        self.cycles += 1;
        self.cur[..m].fill(f32::NAN);
    }

    /// The averaged profile, for display: relative energy per bin.
    pub fn profile(&self, out: &mut [f32]) -> usize {
        let m = self.bins.min(out.len());
        let k = self.cycles.max(1) as f32;
        for b in 0..m {
            out[b] = self.acc[b] / k;
        }
        m
    }

    /// Work out cylinder count and firing angles. Needs at least `min_cycles` steady cycles.
    pub fn solve(&self, min_cycles: u16) -> Result<Found, RhythmError> {
        self.solve_opts(min_cycles, 0.90)
    }

    /// As `solve`, with the smallest share of variance the model must explain.
    pub fn solve_opts(&self, min_cycles: u16, min_fit: f32) -> Result<Found, RhythmError> {
        let m = self.bins;
        if m == 0 || self.cycles < min_cycles.max(2) {
            return Err(RhythmError::NotReady);
        }
        let k = self.cycles as f32;
        let pitch = 720.0 / m as f32;
        let mut d = [0.0f32; MAX_BINS];
        let mut wgt = [0.0f32; MAX_BINS];
        let mut var = 0.0f32;
        let (mut lo, mut hi) = (f32::MAX, f32::MIN);
        let mut mean_d = 0.0f32;
        for b in 0..m {
            d[b] = self.acc[b] / k;
            var += ((self.acc2[b] / k - d[b] * d[b]).max(0.0)) / (k - 1.0);
            lo = lo.min(d[b]);
            hi = hi.max(d[b]);
            mean_d += d[b] / m as f32;
            wgt[b] = if self.gap[b] { 0.0 } else { 1.0 };
        }
        let mut amp = 0.0f32;
        for b in 0..m {
            amp += (d[b] - mean_d) * (d[b] - mean_d);
        }
        let sigma = sqrtf(var / m as f32).max(1.0e-6);
        let rms = sqrtf(amp / m as f32);
        let snr = rms / sigma;
        if snr < 4.0 || hi - lo < 0.01 {
            return Err(RhythmError::NoRhythm);
        }
        let need = (6.0 * sigma).max(0.12 * (hi - lo));

        // Count the dips: local minima with enough prominence.
        let mut idx = [0usize; MAX_CYL + 1];
        let mut n = 0usize;
        for b in 0..m {
            let y = d[b];
            if !(y < d[(b + m - 1) % m] && y <= d[(b + 1) % m]) {
                continue;
            }
            let mut ml = y;
            let mut j = 1;
            while j < m {
                let v = d[(b + m - j) % m];
                if v < y {
                    break;
                }
                ml = ml.max(v);
                j += 1;
            }
            let mut mr = y;
            j = 1;
            while j < m {
                let v = d[(b + j) % m];
                if v <= y {
                    break;
                }
                mr = mr.max(v);
                j += 1;
            }
            if ml.min(mr) - y > need {
                if n >= MAX_CYL {
                    return Err(RhythmError::TooMany);
                }
                idx[n] = b;
                n += 1;
            }
        }
        if n == 0 {
            return Err(RhythmError::NoRhythm);
        }

        // Speed deficit integral, from the same profile.
        let mut w = [0.0f32; MAX_BINS];
        let mut wm = 0.0f32;
        for b in 0..m {
            w[b] = sqrtf((1.0 + d[b]).max(0.01));
            wm += w[b] / m as f32;
        }
        let mut sdef = [0.0f32; MAX_BINS];
        let mut run = 0.0f32;
        let mut sm = 0.0f32;
        for b in 0..m {
            let here = w[b] / wm - 1.0;
            let before = if b == 0 { here } else { w[b - 1] / wm - 1.0 };
            run += 0.5 * (here + before) * pitch * if b == 0 { 0.5 } else { 1.0 };
            sdef[b] = run;
            sm += run / m as f32;
        }
        for s in sdef[..m].iter_mut() {
            *s -= sm;
        }

        // Battery sag integral: the starter's current, seen from the ECU's own supply pin.
        let mut vb = [0.0f32; MAX_BINS];
        let mut vm = 0.0f32;
        for b in 0..m {
            vb[b] = self.acc_v[b] / k;
            vm += vb[b] / m as f32;
        }
        let mut vdef = [0.0f32; MAX_BINS];
        let mut run = 0.0f32;
        let mut sm = 0.0f32;
        for b in 0..m {
            let here = (vm - vb[b]) / vm.max(1.0);
            let before = if b == 0 { here } else { (vm - vb[b - 1]) / vm.max(1.0) };
            run += 0.5 * (here + before) * pitch * if b == 0 { 0.5 } else { 1.0 };
            vdef[b] = run;
            sm += run / m as f32;
        }
        for s in vdef[..m].iter_mut() {
            *s -= sm;
        }

        // If the supply barely moves (a separate bench supply), fall back on the speed-dependent starter.
        let mut ripple = 0.0f32;
        for b in 0..m {
            ripple = ripple.max(fabsf(vb[b] - vm));
        }
        let by_voltage = ripple > 0.05 && self.use_sag;
        let mut drive = [0.0f32; MAX_BINS];
        for b in 0..m {
            drive[b] = if by_voltage { vdef[b] } else { -sdef[b] };
        }
        let mut model = Model { m, pitch, d: &d, wgt: &wgt, drive: &drive, n, tab: [0.0; BUMP_HALF_DEG + 2] };
        let mut c = [0.0f32; MAX_CYL];
        for i in 0..n {
            c[i] = (idx[i] as f32 + 0.5) * pitch + 12.0;
        }
        let mut cr = 10.0f32;
        model.set_cr(cr);
        let mut lin = [0.0f32; MAX_LIN];
        let mut best = model.solve(&c, &mut lin);
        let sweeps: [(f32, f32, f32, f32); 4] = [(16.0, 2.0, 6.0, 1.5), (3.0, 0.5, 3.0, 0.75), (0.75, 0.25, 0.75, 0.25), (0.25, 0.125, 0.25, 0.125)];
        for &(c_range, c_step, cr_range, cr_step) in &sweeps {
            for i in 0..n {
                let c0 = c[i];
                let mut best_c = c0;
                let steps = roundf(c_range / c_step) as i32;
                for s in -steps..=steps {
                    if s == 0 {
                        continue;
                    }
                    c[i] = c0 + s as f32 * c_step;
                    let v = model.solve(&c, &mut lin);
                    if v < best {
                        best = v;
                        best_c = c[i];
                    }
                }
                c[i] = best_c;
            }
            let cr0 = cr;
            let mut best_cr = cr0;
            let steps = roundf(cr_range / cr_step) as i32;
            for s in -steps..=steps {
                let cand = cr0 + s as f32 * cr_step;
                if s == 0 || !(4.0..=22.0).contains(&cand) {
                    continue;
                }
                model.set_cr(cand);
                let v = model.solve(&c, &mut lin);
                if v < best {
                    best = v;
                    best_cr = cand;
                }
            }
            cr = best_cr;
            model.set_cr(cr);
        }
        best = model.solve(&c, &mut lin);

        let mut used = 0.0f32;
        let mut tot = 0.0f32;
        for b in 0..m {
            used += wgt[b];
            tot += wgt[b] * (d[b] - mean_d) * (d[b] - mean_d);
        }
        let fit = (1.0 - best / tot.max(1.0e-12)).clamp(0.0, 1.0);
        if fit < min_fit || lin[FIXED..FIXED + n].iter().any(|&a| a <= 0.0) {
            return Err(RhythmError::PoorFit);
        }
        let dof = (used - (2 * n + FIXED + 1) as f32).max(1.0);
        let s2 = best / dof;

        // Sort by angle and work out how well each centre is pinned down.
        let mut order = [0usize; MAX_CYL];
        for (i, o) in order[..n].iter_mut().enumerate() {
            *o = i;
        }
        for i in 0..n {
            c[i] = wrap(c[i], 720.0);
        }
        for i in 1..n {
            let mut j = i;
            while j > 0 && c[order[j - 1]] > c[order[j]] {
                order.swap(j - 1, j);
                j -= 1;
            }
        }
        let mut out = Found { n: n as u8, tdc: [0.0; MAX_CYL], depth: [0.0; MAX_CYL], sigma_deg: 0.0, symmetric: false, snr, cr_eff: cr, fit, starter_b: lin[1], by_voltage };
        let mut worst = 0.0f32;
        let h = 2.0f32;
        for (rank, &i) in order[..n].iter().enumerate() {
            let keep = c[i];
            // Re-solve the linear part each time: a centre that the other terms can imitate
            // must come out as uncertain, not as sharp.
            let mut scratch = [0.0f32; MAX_LIN];
            c[i] = keep + h;
            let up = model.solve(&c, &mut scratch);
            c[i] = keep - h;
            let dn = model.solve(&c, &mut scratch);
            c[i] = keep;
            // misfit ~ best + (c - c*)^2 * sum(dr/dc)^2
            let curv = ((up + dn - 2.0 * best) / (2.0 * h * h)).max(1.0e-12);
            let stat = sqrtf(s2 / curv);
            worst = worst.max(stat);
            out.tdc[rank] = wrap(keep + TDC_BIAS_DEG, 720.0);
            out.depth[rank] = lin[FIXED + i];
        }
        let mut min_gap = 720.0f32;
        for i in 0..n {
            let nxt = if i + 1 < n { out.tdc[i + 1] } else { out.tdc[0] + 720.0 };
            if n > 1 {
                min_gap = min_gap.min(nxt - out.tdc[i]);
            }
        }
        if min_gap / pitch < MIN_BINS_PER_EVENT {
            return Err(RhythmError::TooCoarse);
        }
        let overlap = ((150.0 - min_gap) / 60.0).clamp(0.0, 1.0);
        let sys = SIGMA_FLOOR_DEG + SIGMA_OVERLAP_DEG * overlap + SIGMA_PER_PITCH * pitch;
        out.sigma_deg = sqrtf(worst * worst + sys * sys);

        // Does the pattern repeat every 360 degrees?
        if n % 2 == 0 {
            let half = n / 2;
            let tol = (3.0 * out.sigma_deg).max(2.0);
            let mut all = true;
            for i in 0..half {
                if fabsf(out.tdc[i + half] - 360.0 - out.tdc[i]) > tol {
                    all = false;
                }
            }
            out.symmetric = all;
            if all {
                for i in 0..half {
                    let mean = 0.5 * (out.tdc[i] + out.tdc[i + half] - 360.0);
                    out.tdc[i] = mean;
                    out.tdc[i + half] = mean + 360.0;
                }
            }
        }
        Ok(out)
    }
}
