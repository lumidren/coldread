//! A virtual COLDREAD board. The hidden engine hangs on it; the firmware sees nothing but converter counts, shift
//! register bits and edge times. Resistors are off by up to one percent, as the ones on the parts list may be.
#![allow(dead_code)]
use coldread_board::collect::{scan, Collector, Restorer, N_ADC};
use coldread_board::convert::{self, back};
use coldread_board::drive::Drive;
use coldread_board::guard::{Guard, Hands, Look};
use coldread_board::limits::Limits;
use coldread_board::pins::*;
use coldread_board::queue::{Queue, LONGEST};
use coldread_board::sink::Sink;
use coldread_ecu::{Ecu, Phase};
use coldread_rig::{judge, told_for, Outcome, Rig};
use coldread_wire::{EcuIn, EcuOut, Micros, OutCmd, OutMode, NEVER, N_AN, N_DIN, N_KNOCK, N_OUT, TICK_US};
use hidden_engine::{EngineSpec, Load};

/// A cheap repeatable spread for the resistors.
pub fn spread(seed: u64, k: u64) -> f32 {
    let x = (seed ^ 0x9E37_79B9_7F4A_7C15).wrapping_add(k.wrapping_mul(0xBF58_476D_1CE4_E5B9));
    let x = (x ^ x >> 30).wrapping_mul(0x94D0_49BB_1331_11EB);
    ((x ^ x >> 31) % 20_001) as f32 / 10_000.0 - 1.0
}

pub struct Bench {
    pub rig: Rig,
    pub ecu: Box<Ecu>,
    // the clever half
    pub drive: Drive,
    limits: Limits,
    pub sink: Sink,
    collector: Collector,
    queue: Box<Queue<60_000>>,
    restorer: Restorer,
    asked: EcuOut,
    // the safety core
    pub guard: Guard,
    hands: Hands,
    seen_commands: u32,
    // the copper
    thresholds: [u16; 24],
    bus_busy: u8,
    bits: u64,
    window: [(Micros, Micros); N_OUT],
    above: [(Micros, Micros); N_OUT],
    high: [(Micros, Micros); N_OUT],
    seq: [(u8, u8); N_OUT],
    last: EcuIn,
    divider: [f32; N_OUT + 1],
    k: u64,
    pub longest_frame: usize,
    /// Where the amplifier across a load rests. The board gives it 1 V; it was ground at first, and could not go below.
    pub rest_v: f32,
    /// Carry current on an output whatever the gate says: a switch that has failed closed.
    pub welded: Option<(usize, f32)>,
    /// The clever half has stopped.
    pub frozen: bool,
}

impl Bench {
    pub fn new(spec: EngineSpec, seed: u64) -> Bench {
        let told = told_for(&spec);
        let mut divider = [0.0; N_OUT + 1];
        for (k, d) in divider.iter_mut().enumerate() {
            // three resistors of one percent: the ratio moves by up to two
            *d = convert::OUT_DIVIDER * (1.0 + 0.01 * spread(seed, 2 * k as u64) + 0.0096 * spread(seed, 2 * k as u64 + 1));
        }
        Bench {
            rig: Rig::new(spec, seed),
            ecu: Box::new(Ecu::new(told)),
            drive: Drive::new(),
            limits: Limits::new(),
            sink: Sink::new(),
            collector: Collector::new(),
            queue: Box::new(Queue::new()),
            restorer: Restorer::new(),
            asked: EcuOut::SILENT,
            guard: Guard::new(told.rev_ceiling),
            hands: Hands { permissions: 0, gate_supply: false, relay: false },
            seen_commands: 0,
            thresholds: [4095; 24],
            bus_busy: 0,
            bits: 0,
            window: [(NEVER, NEVER); N_OUT],
            above: [(NEVER, NEVER); N_OUT],
            high: [(NEVER, NEVER); N_OUT],
            seq: [(0, 0); N_OUT],
            last: EcuIn::QUIET,
            divider,
            k: 0,
            longest_frame: 0,
            rest_v: 1.0,
            welded: None,
            frozen: false,
        }
    }

    fn bit(&self, place: u8) -> bool {
        self.bits >> (39 - place) & 1 == 1
    }

    /// The amplifier across a load: what the chosen divider and the battery's own one give, in counts.
    fn load_counts(&self, pins: &EcuIn) -> (u16, u16) {
        let address = (0..3).fold(0u8, |a, k| a | (self.bit(REG_MUX_ADDRESS[k]) as u8) << k);
        let chip = (0..3).find(|k| !self.bit(REG_MUX_OFF[*k])).expect("one switch is on") as u8;
        let o = MUX_V.iter().position(|p| *p == chip * 8 + address).expect("an output's divider");
        let sinking = self.bit(REG_SINK[o]);
        let drop = if sinking {
            pins.out_dv[o]
        } else if self.rig.engine.spec().out_load[o] == Load::Open {
            pins.vbatt
        } else {
            0.0
        };
        let (here, battery) = ((pins.vbatt - drop) * self.divider[o], pins.vbatt * self.divider[N_OUT]);
        (back::volts((self.rest_v + convert::LOAD_GAIN * (battery - here)).clamp(0.0, 4.95)), back::volts(here))
    }

    /// One tick of everything. Returns the frame that went to the ECU.
    pub fn tick(&mut self) {
        let (t0, t1) = (self.k * TICK_US, (self.k + 1) * TICK_US);
        // --- the clever half's fast side: thresholds, slow lines, switches
        self.limits.ask(&self.asked);
        self.bus_busy = self.bus_busy.saturating_sub(1);
        if self.bus_busy == 0 {
            if let Some(m) = self.limits.next() {
                let chip = DAC_ADDRESS.iter().position(|a| *a == m.address).expect("a converter answers") as u8;
                assert_eq!(m.bytes[0] >> 4, 3);
                self.thresholds[(chip * 8 + (m.bytes[0] & 7)) as usize] = (m.bytes[1] as u16) << 4 | (m.bytes[2] as u16) >> 4;
                self.limits.done(&m, true);
                self.bus_busy = 2; // four bytes at 400 kHz take ninety microseconds
            }
        }
        self.sink.ask(&self.asked);
        self.drive.ask(&self.asked);
        let (mut t, mut moves) = (t0, Vec::new());
        loop {
            moves.push((t, self.drive.run(t)));
            t = self.drive.next(t);
            if t >= t1 {
                break;
            }
        }
        // --- the gates: a command and a permission
        let mut cmd = EcuOut::SILENT;
        let mut commands = 0u32;
        for o in 0..N_OUT {
            let allowed = self.hands.gate_supply && self.hands.permissions >> (23 - SAFE[o]) & 1 == 1;
            for (t, mask) in &moves {
                let on = mask & (1 << o) != 0 && allowed;
                let (a, b) = self.window[o];
                let running = a != NEVER && b == NEVER;
                if on && !running {
                    self.window[o] = (*t, NEVER);
                } else if !on && running {
                    self.window[o].1 = *t;
                }
            }
            if moves.last().unwrap().1 & (1 << o) != 0 {
                commands |= 1 << (23 - SEE_CMD[o]);
            }
            let (a, b) = self.window[o];
            if self.bit(REG_SINK[o]) {
                cmd.out[o] = OutCmd::SINK;
            } else if a != NEVER && (b == NEVER || b >= t0) {
                let amps = self.thresholds[DAC_TRIP[o] as usize] as f32 * convert::DAC_LSB_V / convert::V_PER_A;
                let wish = self.asked.out[o];
                cmd.out[o] = OutCmd { mode: OutMode::Drive, on_at: a, off_at: b, trip_ma: if wish.trip_ma > 0 { (amps * 1000.0).round() as u16 } else { 0 }, cut_on_trip: wish.cut_on_trip };
            }
        }
        cmd.etb_duty = if self.hands.gate_supply && self.hands.permissions >> (23 - SAFE_E) & 1 == 1 { self.asked.etb_duty } else { 0.0 };
        for a in 0..N_AN {
            cmd.pullups |= (!self.bit(REG_PULLUP_OFF[a]) as u16) << a;
        }
        // --- the engine, and the noise of real wires
        let raw = self.rig.engine.step(&cmd, &self.rig.human);
        let pins = self.rig.harness.to_ecu(&raw);
        // --- what the comparators show during this tick
        let mut moments = vec![t0, t1 - 1];
        for o in 0..N_OUT {
            if pins.out_trip_seq[o] != self.seq[o].0 {
                self.seq[o].0 = pins.out_trip_seq[o];
                let trip = self.window[o].0 + pins.out_trip_us[o] as u64;
                let end = if cmd.out[o].cut_on_trip { trip + 2 } else { self.window[o].1 };
                self.above[o] = (trip, end);
                if cmd.out[o].cut_on_trip {
                    self.window[o].1 = trip;
                }
            }
            if self.above[o].1 == NEVER && self.window[o].1 != NEVER {
                self.above[o].1 = self.window[o].1;
            }
            if pins.out_fly_seq[o] != self.seq[o].1 {
                self.seq[o].1 = pins.out_fly_seq[o];
                let open = self.window[o].1;
                self.high[o] = (open + 1, open + 1 + pins.out_fly_us[o] as u64);
            }
            for t in [self.above[o].0, self.above[o].1, self.high[o].0, self.high[o].1] {
                if t != NEVER {
                    moments.extend([t, t + 1]);
                }
            }
        }
        for d in 0..N_DIN {
            if pins.din_rise[d] != NEVER {
                moments.push(pins.din_rise[d]);
            }
        }
        moments.retain(|t| (t0..t1).contains(t));
        moments.sort_unstable();
        moments.dedup();
        for t in moments {
            let mut chain = 0u64;
            let mut set = |place: u8, on: bool| chain |= (on as u64) << (39 - place);
            for o in 0..N_OUT {
                set(SCAN_TRIP[o], self.above[o].0 <= t && t < self.above[o].1);
                set(SCAN_FLY[o], self.high[o].0 <= t && t < self.high[o].1);
            }
            for d in 0..N_DIN {
                let level = pins.din & (1 << d) != 0 && (pins.din_rise[d] == NEVER || t >= pins.din_rise[d]);
                set(SCAN_DIN[d], level);
            }
            // --- and what the firmware makes of it
            let s = scan(chain);
            let c = &mut self.collector;
            if self.drive.seen(t, s.above, s.high, |e| c.event(e)) {
                self.drive.run(t);
            }
            self.collector.digital(t, s.din);
        }
        // --- the converters of both halves
        let mut adc = [0u16; N_ADC];
        let (difference, divider) = self.load_counts(&pins);
        for o in 0..N_OUT {
            adc[ADC_I[o] as usize] = back::amps(pins.out_i[o]);
        }
        for a in 0..N_AN {
            adc[ADC_AN[a] as usize] = back::volts(pins.an_v[a]);
        }
        for k in 0..N_KNOCK {
            adc[ADC_KNOCK[k] as usize] = back::knock(pins.knock[k]);
        }
        adc[ADC_VBATS as usize] = back::battery(pins.vbatt);
        adc[ADC_WBF as usize] = back::wideband(pins.wb_v);
        adc[ADC_ETB_I as usize] = back::bridge(pins.etb_i);
        adc[ADC_VDIF as usize] = difference;
        adc[ADC_VMB as usize] = divider;
        let mut amps = [0.0; N_OUT];
        for o in 0..N_OUT {
            amps[o] = convert::amps(adc[ADC_I[o] as usize]);
        }
        self.drive.currents(&amps);
        if let Some(r) = self.sink.step(difference, divider, adc[ADC_VBATS as usize]) {
            self.collector.load(r);
        }
        self.bits = self.sink.bits();
        for e in &pins.crank_edges[..pins.n_crank as usize] {
            self.collector.crank(*e);
        }
        let mut frame = [0u8; LONGEST];
        let n = self.collector.close(&adc, pins.wb_ready, pins.bench_link, &mut frame);
        self.longest_frame = self.longest_frame.max(n);
        assert!(self.queue.push(&frame[..n]));
        // --- the slow side: the ECU
        let mut frame = [0u8; LONGEST];
        while let Some(n) = self.queue.pop(&mut frame) {
            if self.frozen {
                break;
            }
            let testing = self.asked.out.iter().enumerate().fold(0u32, |m, (o, c)| m | ((c.mode == OutMode::Sink) as u32) << o);
            let p = self.restorer.open(&frame[..n], testing).expect("a whole frame");
            self.asked = self.ecu.step(p);
            self.last = *p;
        }
        // --- the safety core, on its own copper
        let mut sadc = [0u16; coldread_board::guard::N_ADC];
        for o in 0..N_OUT {
            sadc[SADC_I[o] as usize] = back::amps(pins.out_i[o]);
        }
        if let Some((o, i)) = self.welded {
            sadc[SADC_I[o] as usize] = back::amps(i);
        }
        for a in 0..N_AN {
            sadc[SADC_AN[a] as usize] = back::volts(pins.an_v[a]);
        }
        for k in 0..N_KNOCK {
            sadc[SADC_KNOCK[k] as usize] = back::knock(pins.knock[k]);
        }
        self.hands = self.guard.step(&Look { t: t1, adc: &sadc, commands: self.seen_commands, crank: &pins.crank_edges[..pins.n_crank as usize], beat: !self.frozen, bench_link: pins.bench_link, pullups: self.asked.pullups });
        self.seen_commands = commands;
        self.k += 1;
    }

    pub fn hands(&self) -> Hands {
        self.hands
    }

    /// What the ECU was told by the last frame.
    pub fn told(&self) -> &EcuIn {
        &self.last
    }

    /// The person with the key, as in the rig: lets go when the engine has caught, and tries again after a stall, three
    /// times in all. Runs until `seconds`, or a refusal.
    pub fn session(&mut self, seconds: f64) -> Outcome {
        let (mut tries, mut carried, mut still, mut from) = (0, 0u32, 0u32, 0u64);
        while (self.k as f64) < seconds / 50.0e-6 && self.ecu.phase != Phase::Refused {
            self.tick();
            let rpm = self.rig.engine.rpm();
            if self.rig.human.cranking {
                carried = if rpm > 480.0 { carried + 1 } else { 0 };
                if carried > 6000 || self.k - from > 400_000 {
                    self.rig.human.cranking = false;
                }
                continue;
            }
            still = if self.ecu.phase == Phase::Stopped && rpm < 20.0 { still + 1 } else { 0 };
            if (tries == 0 && self.ecu.phase == Phase::WaitCrank) || (tries > 0 && tries < 3 && still > 20_000) {
                self.rig.human.cranking = true;
                tries += 1;
                (from, carried, still) = (self.k, 0, 0);
            }
        }
        self.outcome()
    }

    pub fn outcome(&mut self) -> Outcome {
        self.rig.ecu = (*self.ecu).clone();
        self.rig.last_in = self.last; // the judge reads the time of day from here
        judge(&self.rig).outcome
    }
}
