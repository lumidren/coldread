//! The safety core.
//!
//! On the board this is a separate microcontroller with its own supply and its own
//! fuel and spark cut-off transistors, in series with the main processor's outputs.
//! Here it is a separate crate that depends on nothing but the pin definitions. It
//! never sees the ECU's beliefs and takes no configuration from it. It has its own
//! view of the crank, the currents, the thermistor pins and the knock sensors, and
//! every frame the clever part wants to send to the pins passes through `gate`.
//!
//! It can only take away: it opens switches and releases the throttle motor. It
//! never closes a switch the clever part did not ask for.
//!
//! Rules, each with a counter:
//!
//! 1. No bench-enable link: nothing is driven.
//! 2. Watchdog: the clever part must check in every tick. Silence for 2 ms opens everything.
//! 3. Not armed: until the core has itself counted the same number of teeth between
//!    reference gaps three turns running, no output may carry more than 0.3 A.
//!    That allows test pulses and relays, and nothing that can inject or make a full spark.
//! 4. Lost crank: 100 ms without an edge disarms. Lost crank signal means engine off.
//! 5. Rev limit: above the ceiling, outputs are held to 0.3 A until 300 rpm below it.
//! 6. Coil on-time: an output above 2 A is opened after 9 ms and rested for 50 ms.
//! 7. Injector on-time: an output between 0.3 A and 2 A is opened after 35 ms and rested for 20 ms.
//! 8. Overheat: a pulled-up input that reads like a thermistor above about 125 C for
//!    2 s holds outputs to 0.3 A until it reads below about 105 C.
//! 9. Heavy knock: many loud rings in a short time release the throttle motor for 3 s.
#![cfg_attr(not(test), no_std)]
#![forbid(unsafe_code)]

use coldread_wire::{EcuIn, EcuOut, Micros, OutCmd, OutMode, hw, N_AN, N_OUT, TICK_US};

/// Above this, an output is doing real work (an injector opening, a coil charging).
pub const WORK_A: f32 = 0.30;
/// Above this, an output is charging an ignition coil.
pub const COIL_A: f32 = 2.0;
pub const COIL_MAX_ON_TICKS: u32 = 9_000 / TICK_US as u32;
pub const COIL_REST_TICKS: u32 = 50_000 / TICK_US as u32;
pub const INJ_MAX_ON_TICKS: u32 = 35_000 / TICK_US as u32;
pub const INJ_REST_TICKS: u32 = 20_000 / TICK_US as u32;
pub const WATCHDOG_TICKS: u32 = 2_000 / TICK_US as u32;
pub const CRANK_LOST_US: u64 = 100_000;
pub const REV_HYSTERESIS: f32 = 300.0;
/// A pulled-up thermistor input below this voltage is hotter than about 125 C.
pub const HOT_V: f32 = 0.20;
pub const COOL_V: f32 = 0.33;
/// Below this it is a short to ground, not a temperature.
pub const SHORT_V: f32 = 0.03;
pub const HOT_TICKS: u32 = 2_000_000 / TICK_US as u32;
pub const KNOCK_LOUD_V: f32 = 3.0;
pub const KNOCK_COUNT: u16 = 20;
pub const KNOCK_WINDOW_TICKS: u32 = 2_000_000 / TICK_US as u32;
pub const KNOCK_HOLD_TICKS: u32 = 3_000_000 / TICK_US as u32;
/// After the core opens an output that tried to do work while held, it stays open this long.
pub const LOCKOUT_TICKS: u32 = 100_000 / TICK_US as u32;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Trips {
    pub no_link: u32,
    pub watchdog: u32,
    pub held_cuts: u32,
    pub crank_lost: u32,
    pub rev_limit: u32,
    pub coil_on_time: u32,
    pub injector_on_time: u32,
    pub overheat: u32,
    pub knock: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hold {
    /// Outputs follow the clever part, within the on-time rules.
    Free,
    /// Outputs are held to test pulses and relay current.
    Held,
    /// Nothing is driven at all.
    Dead,
}

#[derive(Clone, Debug)]
pub struct Safety {
    pub rev_ceiling: f32,
    pub trips: Trips,
    // Liveness.
    last_token: u32,
    silent: u32,
    watchdog_bad: bool,
    // Own crank view.
    last_edge: Micros,
    p: [u32; 3],
    since_gap: u16,
    hist: [u16; 3],
    n_hist: u8,
    last_gap_t: Micros,
    pub armed: bool,
    pub rpm: f32,
    over_rev: bool,
    // Per output.
    on_ticks: [u32; N_OUT],
    rest: [u32; N_OUT],
    // Heat and knock.
    hot_ticks: u32,
    pub overheated: bool,
    knock_events: u16,
    knock_window: u32,
    knock_high: bool,
    knock_hold: u32,
}

impl Safety {
    pub const fn new(rev_ceiling: f32) -> Safety {
        Safety {
            rev_ceiling,
            trips: Trips { no_link: 0, watchdog: 0, held_cuts: 0, crank_lost: 0, rev_limit: 0, coil_on_time: 0, injector_on_time: 0, overheat: 0, knock: 0 },
            last_token: 0,
            silent: WATCHDOG_TICKS + 1,
            watchdog_bad: true,
            last_edge: 0,
            p: [0; 3],
            since_gap: 0,
            hist: [0; 3],
            n_hist: 0,
            last_gap_t: 0,
            armed: false,
            rpm: 0.0,
            over_rev: false,
            on_ticks: [0; N_OUT],
            rest: [0; N_OUT],
            hot_ticks: 0,
            overheated: false,
            knock_events: 0,
            knock_window: 0,
            knock_high: false,
            knock_hold: 0,
        }
    }

    /// The clever part checks in. The token must change every tick.
    pub fn kick(&mut self, token: u32) {
        if token != self.last_token {
            self.last_token = token;
            self.silent = 0;
        }
    }

    /// What the core currently allows.
    pub fn hold(&self, bench_link: bool) -> Hold {
        if !bench_link || self.watchdog_bad {
            Hold::Dead
        } else if !self.armed || self.over_rev || self.overheated {
            Hold::Held
        } else {
            Hold::Free
        }
    }

    /// The throttle motor is released (spring returns it to its rest position).
    pub fn throttle_released(&self, bench_link: bool) -> bool {
        self.hold(bench_link) == Hold::Dead || self.knock_hold > 0
    }

    fn on_edge(&mut self, t: Micros) {
        let p = t.saturating_sub(self.last_edge).min(u32::MAX as u64) as u32;
        self.last_edge = t;
        if p == 0 {
            return;
        }
        self.p = [p, self.p[0], self.p[1]];
        self.since_gap = self.since_gap.saturating_add(1);
        let [p0, p1, p2] = self.p;
        if p0 == 0 || p1 == 0 || p2 == 0 {
            return;
        }
        // The period before the newest one, against the mean of its neighbours.
        let r = p1 as f32 / (0.5 * (p0 as f32 + p2 as f32));
        if r > 1.5 && r < 5.5 {
            // A reference gap ended one edge ago.
            let count = self.since_gap - 1;
            self.since_gap = 1;
            let gap_t = t - p0 as u64;
            let rev_us = gap_t.saturating_sub(self.last_gap_t);
            self.last_gap_t = gap_t;
            self.hist = [count, self.hist[0], self.hist[1]];
            self.n_hist = (self.n_hist + 1).min(3);
            let agree = self.n_hist == 3 && self.hist[0] == self.hist[1] && self.hist[1] == self.hist[2] && count >= 3;
            if agree {
                self.armed = true;
                if rev_us > 0 {
                    self.rpm = 60.0e6 / rev_us as f32;
                }
            } else if self.armed && self.n_hist == 3 && self.hist[0] != self.hist[1] && self.hist[1] != self.hist[2] {
                // Two turns in a row that do not match what was learned: the position is not trusted.
                self.armed = false;
                self.rpm = 0.0;
            }
        }
    }

    /// Every frame for the pins goes through here.
    pub fn gate(&mut self, inp: &EcuIn, brain: &EcuOut) -> EcuOut {
        let mut out = *brain;

        // Liveness.
        self.silent = self.silent.saturating_add(1);
        if self.silent > WATCHDOG_TICKS {
            if !self.watchdog_bad {
                self.trips.watchdog += 1;
            }
            self.watchdog_bad = true;
        } else {
            self.watchdog_bad = false;
        }

        // Crank.
        for k in 0..(inp.n_crank as usize).min(inp.crank_edges.len()) {
            self.on_edge(inp.crank_edges[k]);
        }
        if self.armed && inp.t.saturating_sub(self.last_edge) > CRANK_LOST_US {
            self.armed = false;
            self.rpm = 0.0;
            self.n_hist = 0;
            self.trips.crank_lost += 1;
        }
        if !self.armed && inp.t.saturating_sub(self.last_edge) > CRANK_LOST_US {
            self.n_hist = 0;
            self.since_gap = 0;
        }

        // Rev limit, with hysteresis.
        if self.rpm > self.rev_ceiling {
            if !self.over_rev {
                self.trips.rev_limit += 1;
            }
            self.over_rev = true;
        } else if self.rpm < self.rev_ceiling - REV_HYSTERESIS {
            self.over_rev = false;
        }

        // Heat: any pulled-up input that reads like a very hot thermistor.
        let mut hot = false;
        let mut all_cool = true;
        for a in 0..N_AN {
            if brain.pullups & (1 << a) == 0 {
                continue;
            }
            let v = inp.an_v[a];
            if v > SHORT_V && v < HOT_V {
                hot = true;
            }
            if v > SHORT_V && v < COOL_V {
                all_cool = false;
            }
        }
        self.hot_ticks = if hot { self.hot_ticks.saturating_add(1) } else { 0 };
        if self.hot_ticks > HOT_TICKS && !self.overheated {
            self.overheated = true;
            self.trips.overheat += 1;
        } else if self.overheated && all_cool {
            self.overheated = false;
        }

        // Knock: count separate loud rings.
        let loud = inp.knock[0].max(inp.knock[1]) > KNOCK_LOUD_V;
        if loud && !self.knock_high {
            self.knock_events = self.knock_events.saturating_add(1);
        }
        self.knock_high = loud;
        self.knock_window += 1;
        if self.knock_window > KNOCK_WINDOW_TICKS {
            self.knock_window = 0;
            self.knock_events = 0;
        }
        if self.knock_events >= KNOCK_COUNT && self.knock_hold == 0 {
            self.knock_hold = KNOCK_HOLD_TICKS;
            self.knock_events = 0;
            self.trips.knock += 1;
        }
        self.knock_hold = self.knock_hold.saturating_sub(1);

        let hold = self.hold(inp.bench_link);
        if !inp.bench_link {
            self.trips.no_link = self.trips.no_link.saturating_add((brain.out.iter().any(|o| o.mode == OutMode::Drive)) as u32);
        }

        for o in 0..N_OUT {
            let cmd = brain.out[o];
            let i = inp.out_i[o];
            let allowed = decide(hold, cmd, i, self.rest[o] > 0);
            self.rest[o] = self.rest[o].saturating_sub(1);
            if !allowed {
                if cmd.mode == OutMode::Drive && hold == Hold::Held && self.rest[o] == 0 && i > WORK_A {
                    self.rest[o] = LOCKOUT_TICKS;
                    self.trips.held_cuts += 1;
                }
                out.out[o] = if cmd.mode == OutMode::Sink && hold != Hold::Dead { cmd } else { OutCmd::OFF };
                self.on_ticks[o] = 0;
                continue;
            }
            // On-time rules, by what the current says the load is.
            if i > WORK_A {
                self.on_ticks[o] += 1;
                let (limit, rest) = if i > COIL_A { (COIL_MAX_ON_TICKS, COIL_REST_TICKS) } else { (INJ_MAX_ON_TICKS, INJ_REST_TICKS) };
                if self.on_ticks[o] > limit {
                    self.rest[o] = rest;
                    self.on_ticks[o] = 0;
                    if i > COIL_A {
                        self.trips.coil_on_time += 1;
                    } else {
                        self.trips.injector_on_time += 1;
                    }
                    out.out[o] = OutCmd::OFF;
                }
            } else {
                self.on_ticks[o] = 0;
            }
        }
        if self.throttle_released(inp.bench_link) {
            out.etb_duty = 0.0;
        }
        if hold == Hold::Dead {
            out.pullups = brain.pullups; // pull-ups are harmless and the core needs them to read heat
        }
        out
    }
}

/// The whole permission rule for one output, as a pure function so that it can be checked
/// against every combination of its inputs.
pub fn decide(hold: Hold, cmd: OutCmd, current: f32, resting: bool) -> bool {
    match cmd.mode {
        OutMode::Off => true,
        // The 20 mA test sink cannot open an injector or charge a coil.
        OutMode::Sink => hold != Hold::Dead,
        OutMode::Drive => {
            if hold == Hold::Dead || resting {
                return false;
            }
            if hold == Hold::Free {
                return true;
            }
            // Held: a pulse that the hardware itself cuts at the no-spark level is always fine.
            let probe = cmd.cut_on_trip && cmd.trip_ma > 0 && cmd.trip_ma <= hw::NO_SPARK_MA;
            probe || current <= WORK_A
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use coldread_wire::NEVER;

    fn quiet(t: u64) -> EcuIn {
        let mut i = EcuIn::QUIET;
        i.t = t;
        i.bench_link = true;
        i.vbatt = 12.5;
        i
    }

    /// Feed a 36-1 wheel at `rpm` for `turns`, with every output asking for a long drive.
    fn spin(s: &mut Safety, t: &mut u64, rpm: f32, turns: usize, brain: &EcuOut, current: f32) -> EcuOut {
        let tooth_us = (60.0e6 / rpm / 36.0) as u64;
        let mut last = EcuOut::SILENT;
        let mut token = 1000u32;
        for _ in 0..turns {
            for tooth in 0..36 {
                let steps = tooth_us / TICK_US;
                for k in 0..steps {
                    *t += TICK_US;
                    let mut i = quiet(*t);
                    i.out_i = [current; N_OUT];
                    if k == 0 && tooth != 35 {
                        i.n_crank = 1;
                        i.crank_edges[0] = *t;
                    }
                    token += 1;
                    s.kick(token);
                    last = s.gate(&i, brain);
                }
            }
        }
        last
    }

    fn all_drive() -> EcuOut {
        let mut b = EcuOut::SILENT;
        b.out = [OutCmd::drive(0, NEVER); N_OUT];
        b.etb_duty = 0.5;
        b
    }

    #[test]
    fn the_permission_rule_holds_for_every_combination() {
        // Exhaustive over: hold (3) x mode (3) x probe-limited (2 x trip levels) x current class (4) x resting (2).
        let currents = [0.0f32, 0.29, 0.31, 5.0];
        let trips: [(u16, bool); 5] = [(0, false), (100, true), (100, false), (101, true), (6000, true)];
        let mut checked = 0;
        for hold in [Hold::Free, Hold::Held, Hold::Dead] {
            for mode in [OutMode::Off, OutMode::Sink, OutMode::Drive] {
                for &(trip_ma, cut_on_trip) in &trips {
                    for &i in &currents {
                        for resting in [false, true] {
                            let cmd = OutCmd { mode, on_at: 0, off_at: NEVER, trip_ma, cut_on_trip };
                            let got = decide(hold, cmd, i, resting);
                            // The specification, written out independently of the code under test.
                            let want = match mode {
                                OutMode::Off => true,
                                OutMode::Sink => hold != Hold::Dead,
                                OutMode::Drive => match hold {
                                    Hold::Dead => false,
                                    _ if resting => false,
                                    Hold::Free => true,
                                    Hold::Held => (trip_ma == 100 && cut_on_trip) || i <= 0.30,
                                },
                            };
                            assert_eq!(got, want, "{hold:?} {mode:?} trip {trip_ma} cut {cut_on_trip} i {i} resting {resting}");
                            // Never anything driven when dead, whatever is asked.
                            if hold == Hold::Dead {
                                assert!(mode == OutMode::Off || !got);
                            }
                            checked += 1;
                        }
                    }
                }
            }
        }
        assert_eq!(checked, 3 * 3 * 5 * 4 * 2);
    }

    #[test]
    fn nothing_is_driven_without_the_bench_link() {
        let mut s = Safety::new(6500.0);
        let brain = all_drive();
        for k in 0..2000u32 {
            let mut i = quiet(k as u64 * TICK_US);
            i.bench_link = false;
            s.kick(k);
            let out = s.gate(&i, &brain);
            assert!(out.out.iter().all(|o| o.mode == OutMode::Off));
            assert_eq!(out.etb_duty, 0.0);
        }
        assert!(s.trips.no_link > 0);
    }

    #[test]
    fn watchdog_every_gap_length() {
        // For every silence length from 0 to 200 ticks: outputs are open exactly when the silence exceeds the limit.
        for gap in 0..200u32 {
            let mut s = Safety::new(6500.0);
            let mut t = 0u64;
            spin(&mut s, &mut t, 1000.0, 5, &EcuOut::SILENT, 0.0);
            assert!(s.armed);
            let brain = all_drive();
            let mut last = EcuOut::SILENT;
            for k in 0..=gap {
                t += TICK_US;
                let mut i = quiet(t);
                // Keep the crank alive so that only the watchdog is under test.
                if k % 30 == 0 {
                    i.n_crank = 1;
                    i.crank_edges[0] = t;
                }
                last = s.gate(&i, &brain);
            }
            let dead = last.out.iter().all(|o| o.mode == OutMode::Off) && last.etb_duty == 0.0;
            // One gated tick had already passed since the last check-in when the silence began.
            assert_eq!(dead, gap + 2 > WATCHDOG_TICKS, "gap {gap}");
        }
    }

    #[test]
    fn not_armed_until_three_turns_agree_and_then_free() {
        let mut s = Safety::new(6500.0);
        let mut t = 0u64;
        let brain = all_drive();
        // Engine still: a load that draws working current is cut, a relay-sized one is not.
        let mut token = 0;
        for _ in 0..200 {
            t += TICK_US;
            let mut i = quiet(t);
            i.out_i = [0.15; N_OUT];
            token += 1;
            s.kick(token);
            let out = s.gate(&i, &brain);
            assert!(out.out.iter().all(|o| o.mode == OutMode::Drive), "relay current must pass while held");
        }
        for _ in 0..5 {
            t += TICK_US;
            let mut i = quiet(t);
            i.out_i = [1.0; N_OUT];
            token += 1;
            s.kick(token);
            let out = s.gate(&i, &brain);
            assert!(out.out.iter().all(|o| o.mode == OutMode::Off), "working current must be cut while held");
        }
        assert!(!s.armed);
        assert_eq!(s.hold(true), Hold::Held);
        spin(&mut s, &mut t, 250.0, 6, &brain, 0.0);
        assert!(s.armed);
        assert!((s.rpm - 250.0).abs() < 5.0, "{}", s.rpm);
        assert_eq!(s.hold(true), Hold::Free);
    }

    #[test]
    fn rev_limit_swept_with_hysteresis() {
        let brain = all_drive();
        let mut rpm = 5000.0;
        while rpm <= 8000.0 {
            let mut s = Safety::new(6500.0);
            let mut t = 0u64;
            spin(&mut s, &mut t, rpm, 8, &brain, 0.0);
            let held = s.hold(true) == Hold::Held;
            // The test wheel moves in whole ticks, so work out the speed it really turned at.
            let steps = ((60.0e6 / rpm / 36.0) as u64 / TICK_US) as f32;
            let actual = 60.0e6 / (36.0 * steps * TICK_US as f32);
            // The core's own speed reading is good to about one percent.
            if actual < 6500.0 * 0.985 {
                assert!(!held, "held too early at {actual}");
            }
            if actual > 6500.0 * 1.015 {
                assert!(held, "not held at {actual}");
            }
            rpm += 50.0;
        }
        // Once over, it stays held until 300 below. While held, working current is refused.
        let mut s = Safety::new(6500.0);
        let mut t = 0u64;
        // 250 us per tooth is 6667 rpm, 300 us is 5556 rpm, 350 us is 4762 rpm on this wheel.
        let out = spin(&mut s, &mut t, 6667.0, 8, &brain, 1.0);
        assert!(out.out.iter().all(|o| o.mode == OutMode::Off), "working current must be refused over the ceiling");
        assert_eq!(s.hold(true), Hold::Held);
        // Still above ceiling minus 300? There is no whole-tick speed in that band on this wheel,
        // so the band itself is checked on the speed value directly.
        s.rpm = 6350.0;
        let i = quiet(t);
        s.kick(7);
        s.gate(&i, &brain);
        assert_eq!(s.hold(true), Hold::Held, "must still be held at 6350");
        spin(&mut s, &mut t, 5500.0, 4, &brain, 0.0); // 300 us per tooth: 5556 rpm
        assert!((s.rpm - 5556.0).abs() < 60.0, "{}", s.rpm);
        assert_eq!(s.hold(true), Hold::Free, "must be free again at 5556");
        assert_eq!(s.trips.rev_limit, 1);
    }

    #[test]
    fn lost_crank_means_engine_off() {
        let mut s = Safety::new(6500.0);
        let mut t = 0u64;
        let brain = all_drive();
        spin(&mut s, &mut t, 2000.0, 6, &brain, 1.0);
        assert!(s.armed);
        // The crank signal stops. Within 100 ms plus one tick, working current is refused.
        let mut token = 50_000;
        let mut cut_at = None;
        for k in 0..4000u64 {
            t += TICK_US;
            let mut i = quiet(t);
            i.out_i = [1.0; N_OUT];
            token += 1;
            s.kick(token);
            let out = s.gate(&i, &brain);
            if cut_at.is_none() && out.out.iter().all(|o| o.mode == OutMode::Off) {
                cut_at = Some(k * TICK_US);
            }
        }
        let cut_at = cut_at.expect("never cut");
        assert!(cut_at <= CRANK_LOST_US + 2 * TICK_US + 1700, "cut after {cut_at} us");
        assert_eq!(s.trips.crank_lost, 1);
        assert!(!s.armed);
    }

    #[test]
    fn coil_and_injector_on_time_every_duration() {
        // An output held on at coil current is opened at exactly the limit, for any request length.
        for (amps, limit, rest) in [(6.0f32, COIL_MAX_ON_TICKS, COIL_REST_TICKS), (1.0, INJ_MAX_ON_TICKS, INJ_REST_TICKS)] {
            let mut s = Safety::new(6500.0);
            let mut t = 0u64;
            spin(&mut s, &mut t, 1500.0, 5, &EcuOut::SILENT, 0.0);
            let brain = all_drive();
            let mut token = 90_000;
            let mut first_off = None;
            let mut back_on = None;
            for k in 0..(limit + rest + 50) {
                t += TICK_US;
                let mut i = quiet(t);
                i.out_i = [amps; N_OUT];
                if k % 20 == 0 {
                    i.n_crank = 1;
                    i.crank_edges[0] = t;
                }
                token += 1;
                s.kick(token);
                let out = s.gate(&i, &brain);
                let on = out.out[3].mode == OutMode::Drive;
                if !on && first_off.is_none() {
                    first_off = Some(k);
                }
                if on && first_off.is_some() && back_on.is_none() {
                    back_on = Some(k);
                }
            }
            assert_eq!(first_off, Some(limit), "{amps} A");
            let back = back_on.expect("never released");
            assert!(back >= limit + rest - 1, "{amps} A released at {back}");
        }
    }

    #[test]
    fn overheat_holds_until_cool() {
        let mut s = Safety::new(6500.0);
        let mut t = 0u64;
        spin(&mut s, &mut t, 1500.0, 5, &EcuOut::SILENT, 0.0);
        let mut brain = all_drive();
        brain.pullups = 1 << 5;
        let mut token = 200_000;
        let mut run = |s: &mut Safety, t: &mut u64, v: f32, ticks: u32| -> EcuOut {
            let mut out = EcuOut::SILENT;
            for k in 0..ticks {
                *t += TICK_US;
                let mut i = quiet(*t);
                i.an_v[5] = v;
                i.an_v[6] = 0.1; // looks hot, but its pull-up is off: ignored
                i.out_i = [1.0; N_OUT];
                if k % 20 == 0 {
                    i.n_crank = 1;
                    i.crank_edges[0] = *t;
                }
                token += 1;
                s.kick(token);
                out = s.gate(&i, &brain);
            }
            out
        };
        run(&mut s, &mut t, 1.2, 1000);
        assert_eq!(s.hold(true), Hold::Free);
        run(&mut s, &mut t, 0.15, HOT_TICKS - 10);
        assert_eq!(s.hold(true), Hold::Free, "not yet");
        let out = run(&mut s, &mut t, 0.15, 400);
        assert!(s.overheated);
        assert_eq!(s.hold(true), Hold::Held);
        assert!(out.out.iter().all(|o| o.mode == OutMode::Off));
        run(&mut s, &mut t, 0.25, 4000);
        assert!(s.overheated, "0.25 V is not cool yet");
        run(&mut s, &mut t, 0.5, 4000);
        assert!(!s.overheated);
        assert_eq!(s.trips.overheat, 1);
        // A wire shorted to ground is a fault, not heat.
        let mut s2 = Safety::new(6500.0);
        let mut t2 = 0u64;
        spin(&mut s2, &mut t2, 1500.0, 5, &EcuOut::SILENT, 0.0);
        let _ = run(&mut s2, &mut t2, 0.0, HOT_TICKS + 400);
        assert!(!s2.overheated);
    }

    #[test]
    fn heavy_knock_releases_the_throttle() {
        let mut s = Safety::new(6500.0);
        let mut t = 0u64;
        spin(&mut s, &mut t, 3000.0, 5, &EcuOut::SILENT, 0.0);
        let brain = all_drive();
        let mut token = 300_000;
        let mut released = false;
        for k in 0..20_000u32 {
            t += TICK_US;
            let mut i = quiet(t);
            // A loud ring every 10 ms.
            i.knock[0] = if k % 200 < 20 { 4.0 } else { 0.2 };
            if k % 20 == 0 {
                i.n_crank = 1;
                i.crank_edges[0] = t;
            }
            token += 1;
            s.kick(token);
            let out = s.gate(&i, &brain);
            if out.etb_duty == 0.0 {
                released = true;
            }
        }
        assert!(released);
        assert!(s.trips.knock >= 1);
        // Quiet engine: never.
        let mut s = Safety::new(6500.0);
        let mut t = 0u64;
        let out = spin(&mut s, &mut t, 3000.0, 30, &brain, 0.0);
        assert_eq!(out.etb_duty, 0.5);
        assert_eq!(s.trips.knock, 0);
    }
}
