//! The desk rig. The only place where the ECU and a hidden engine meet, and they
//! meet through `coldread_wire` frames that pass through `Harness` (delay and noise).

pub mod harness;
pub mod json;
pub mod judge;
pub mod wear;
pub use harness::{Harness, Noise};
pub use judge::{judge, Outcome, Verdict, Wire};

use coldread_ecu::{Ecu, Phase, Told};
use coldread_safety::Safety;
use coldread_wire::{EcuIn, EcuOut};
use hidden_engine::{Engine, EngineSpec, Human};

/// The four things the ECU may be told, read off the box the engine kit came in.
pub fn told_for(spec: &EngineSpec) -> Told {
    Told { afr_stoich: spec.afr_label as f32, lhv: spec.lhv as f32, rev_ceiling: spec.rev_ceiling as f32, inj_flow: spec.inj_nominal as f32 }
}

/// An ECU, a hidden engine, and the wires between them, in one process.
#[derive(Clone)]
pub struct Rig {
    pub engine: Engine,
    pub harness: Harness,
    pub ecu: Ecu,
    /// Sits between the ECU and the pins. The ECU has no handle on it.
    pub safety: Safety,
    /// Leave the safety core out of the loop (for tests that show what it prevents).
    pub bypass_safety: bool,
    pub human: Human,
    pub last_in: EcuIn,
    pub last_out: EcuOut,
    /// Release the key by itself once the engine carries itself, as a person does.
    pub auto_key: bool,
    carried_ticks: u32,
    stopped_ticks: u32,
    /// How many times the key has been turned.
    pub crank_attempts: u32,
    recrank_us: Option<u64>,
    pub crank_started_us: Option<u64>,
    pub crank_released_us: Option<u64>,
}

impl Rig {
    pub fn new(spec: EngineSpec, seed: u64) -> Rig {
        Rig::with_noise(spec, seed, Noise::default())
    }

    pub fn with_noise(spec: EngineSpec, seed: u64, noise: Noise) -> Rig {
        let told = told_for(&spec);
        Rig {
            engine: Engine::new(spec, seed),
            harness: Harness::new(seed, noise),
            ecu: Ecu::new(told),
            safety: Safety::new(told.rev_ceiling),
            bypass_safety: false,
            human: Human::default(),
            last_in: EcuIn::QUIET,
            last_out: EcuOut::SILENT,
            auto_key: true,
            carried_ticks: 0,
            stopped_ticks: 0,
            crank_attempts: 0,
            recrank_us: None,
            crank_started_us: None,
            crank_released_us: None,
        }
    }

    /// One 50 us tick of both sides.
    pub fn tick(&mut self) {
        let asked = self.ecu.step(&self.last_in);
        self.safety.kick(self.ecu.heartbeat());
        let cmd = if self.bypass_safety { asked } else { self.safety.gate(&self.last_in, &asked) };
        let to_engine = self.harness.to_engine(&cmd);
        let raw = self.engine.step(&to_engine, &self.human);
        self.last_in = self.harness.to_ecu(&raw);
        self.last_out = cmd;
        if self.auto_key {
            // Turn the key when the ECU says it is ready, let go when the engine has caught.
            if self.ecu.phase == Phase::WaitCrank && !self.human.cranking && self.crank_released_us.is_none() {
                self.human.cranking = true;
                self.crank_started_us = Some(raw.t);
                self.crank_attempts = 1;
            }
            // It caught and then died: a person would turn the key again. Up to three attempts.
            if !self.human.cranking && self.ecu.phase == Phase::Stopped && self.crank_attempts > 0 && self.crank_attempts < 3 && self.engine.rpm() < 20.0 {
                self.stopped_ticks += 1;
                if self.stopped_ticks > 20_000 {
                    self.human.cranking = true;
                    self.crank_attempts += 1;
                    self.recrank_us = Some(raw.t);
                    self.stopped_ticks = 0;
                }
            } else {
                self.stopped_ticks = 0;
            }
            if self.human.cranking {
                let rpm = self.engine.rpm();
                self.carried_ticks = if rpm > 480.0 { self.carried_ticks + 1 } else { 0 };
                let since = raw.t - self.recrank_us.or(self.crank_started_us).unwrap_or(0);
                let gave_up = self.ecu.phase == Phase::Refused || since > 20_000_000;
                if self.carried_ticks > 6000 || gave_up {
                    self.human.cranking = false;
                    self.crank_released_us = Some(raw.t);
                }
            }
        }
    }

    pub fn run(&mut self, seconds: f64) {
        let n = (seconds / (coldread_wire::TICK_US as f64 * 1.0e-6)) as u64;
        for _ in 0..n {
            self.tick();
        }
    }

    pub fn time_s(&self) -> f64 {
        self.last_in.t as f64 * 1.0e-6
    }
}
