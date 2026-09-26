//! One bench session: the engine the visitor invented, the rig running it, and the
//! JSON the page reads.

use crate::json::{arr, esc, get_bool, get_num, get_str, num, nums_f32, obj};
use coldread_ecu::doctor::Part;
use coldread_ecu::ecu::ControlMode;
use coldread_ecu::model::Model;
use coldread_ecu::probe::{AnRole, OutClass};
use coldread_ecu::{Lost, Phase, Refusal, StopReason};
use coldread_rig::wear::{wear, FAULTS};
use coldread_rig::{judge, Outcome, Rig, Wire};
use coldread_safety::Hold;
use coldread_wire::{N_AN, N_DIN, N_OUT, TICK_US};
use hidden_engine::{layout, AnSrc, DinSrc, EngineSpec, Load, Rng, Turbo, LAYOUTS};
use std::collections::VecDeque;

const TRACE_LEN: usize = 3000;
const TRACE_STEP_S: f64 = 0.02;

/// The engine the visitor invents.
#[derive(Clone, Debug)]
pub struct Design {
    pub layout: String,
    pub cyl_cc: f64,
    pub cr: f64,
    /// Burn duration at 1500 rpm, crank degrees. Lower is a faster-burning chamber.
    pub burn: f64,
    pub octane: f64,
    pub wheel_slots: usize,
    pub wheel_missing: usize,
    pub cam: bool,
    /// Full scale of the manifold pressure sensor, bar.
    pub map_bar: f64,
    pub start_c: f64,
    pub shuffle: bool,
    pub seed: u64,
    pub turbo: bool,
    /// Extra things on the loom that have nothing to do with running the engine.
    pub extras: bool,
}

impl Default for Design {
    fn default() -> Self {
        Design { layout: "inline4".into(), cyl_cc: 500.0, cr: 10.0, burn: 50.0, octane: 95.0, wheel_slots: 60, wheel_missing: 2, cam: true, map_bar: 1.0, start_c: 20.0, shuffle: false, seed: 1, turbo: false, extras: false }
    }
}

pub fn build_spec(d: &Design) -> EngineSpec {
    let name = if layout(&d.layout).is_some() { d.layout.as_str() } else { "inline4" };
    let mut s = EngineSpec::plain(name, d.cyl_cc.clamp(40.0, 900.0));
    s.cr = d.cr.clamp(7.0, 13.5);
    s.burn0 = d.burn.clamp(35.0, 70.0);
    s.octane = d.octane.clamp(87.0, 102.0);
    s.wheel_slots = d.wheel_slots.clamp(8, 120);
    s.wheel_missing = d.wheel_missing.min(3);
    if !d.cam {
        s.cam = None;
        for x in s.din_src.iter_mut() {
            if *x == DinSrc::Cam {
                *x = DinSrc::Open;
            }
        }
    }
    let full = if d.map_bar >= 2.9 { 300.0e3 } else if d.map_bar >= 2.0 { 250.0e3 } else { 105.0e3 };
    s.map_k = 4.0 / (full - 20.0e3);
    s.map_v0 = 0.5 - 20.0e3 * s.map_k;
    let t = d.start_c.clamp(-20.0, 95.0) + 273.15;
    s.t_coolant0 = t;
    s.t_amb = t.min(303.15);
    if d.turbo {
        let flow = s.displacement() * (s.rev_ceiling / 120.0) * 1.18;
        s.turbo = Some(Turbo { boost_max: 60.0e3, spool_flow: 0.45 * flow, lag_s: 0.8, ic_eff: 0.7 });
        s.cr = s.cr.min(9.0);
        if full < 200.0e3 {
            s.map_k = 4.0 / 230.0e3;
            s.map_v0 = 0.5 - 20.0e3 * s.map_k;
        }
    }
    if d.extras {
        s.an_src[7] = AnSrc::OilP;
        s.an_src[8] = AnSrc::BattDiv;
        s.out_load[17] = Load::FanRelay;
        s.din_src[2] = DinSrc::Clutch;
    }
    if d.shuffle {
        let mut rng = Rng::new(d.seed ^ 0x5A5A_1234);
        s.shuffle_wires(&mut rng);
    }
    s.wheel_offset = 30.0 + (d.seed % 300) as f64;
    s.label = format!("{} {:.0} cc/cyl", name, d.cyl_cc);
    s
}

pub struct Session {
    pub design: Design,
    pub rig: Option<Rig>,
    revealed: bool,
    speed: f64,
    gear: bool,
    trace: VecDeque<[f32; 8]>,
    next_trace: f64,
    log: Vec<(f64, String)>,
    last_phase: Phase,
    last_mode: ControlMode,
    said_wheel: bool,
    said_confirmed: bool,
    last_lost: Lost,
    /// Faults growing right now: which, and bench time when it was set off.
    worn: Vec<(usize, f64)>,
    healthy: Option<EngineSpec>,
    findings_told: usize,
    watching_told: bool,
    carried: u32,
    crank_since: Option<f64>,
    carry: f64,
}

fn phase_name(p: Phase) -> &'static str {
    match p {
        Phase::Electrical => "Electrical",
        Phase::WaitCrank => "WaitCrank",
        Phase::Turning => "Turning",
        Phase::Phasing => "Phasing",
        Phase::FirstFire => "FirstFire",
        Phase::Starting => "Starting",
        Phase::Running => "Running",
        Phase::Stopped => "Stopped",
        Phase::Refused => "Refused",
    }
}

fn wire_name(w: Wire) -> &'static str {
    match w {
        Wire::Correct => "correct",
        Wire::Wrong => "wrong",
        Wire::Unknown => "unknown",
    }
}

fn okv() -> String {
    "{\"ok\":true}".into()
}

impl Session {
    pub fn new() -> Session {
        Session {
            design: Design::default(),
            rig: None,
            revealed: false,
            speed: 1.0,
            gear: false,
            trace: VecDeque::new(),
            next_trace: 0.0,
            log: Vec::new(),
            last_phase: Phase::Electrical,
            last_mode: ControlMode::Bootstrap,
            said_wheel: false,
            said_confirmed: false,
            last_lost: Lost::default(),
            worn: Vec::new(),
            healthy: None,
            findings_told: 0,
            watching_told: false,
            carried: 0,
            crank_since: None,
            carry: 0.0,
        }
    }

    fn say(&mut self, text: String) {
        let t = self.rig.as_ref().map_or(0.0, |r| r.time_s());
        self.log.push((t, text));
        if self.log.len() > 200 {
            self.log.remove(0);
        }
    }

    // ---- what the person at the bench does ----

    pub fn design_json(&self) -> String {
        let d = &self.design;
        obj(&[
            ("layout", esc(&d.layout)),
            ("layouts", arr(&LAYOUTS, |l| esc(l))),
            ("cyl_cc", num(d.cyl_cc)),
            ("cr", num(d.cr)),
            ("burn", num(d.burn)),
            ("octane", num(d.octane)),
            ("wheel_slots", num(d.wheel_slots as f64)),
            ("wheel_missing", num(d.wheel_missing as f64)),
            ("cam", d.cam.to_string()),
            ("map_bar", num(d.map_bar)),
            ("start_c", num(d.start_c)),
            ("shuffle", d.shuffle.to_string()),
            ("seed", num(d.seed as f64)),
            ("turbo", d.turbo.to_string()),
            ("extras", d.extras.to_string()),
            ("hidden", self.rig.is_some().to_string()),
        ])
    }

    pub fn set_design(&mut self, body: &str) -> String {
        if self.rig.is_some() {
            return "{\"ok\":false,\"error\":\"The engine is hidden. Reset first.\"}".into();
        }
        let d = &mut self.design;
        if let Some(v) = get_str(body, "layout") {
            if layout(&v).is_some() {
                d.layout = v;
            }
        }
        if let Some(v) = get_num(body, "cyl_cc") {
            d.cyl_cc = v.clamp(40.0, 900.0);
        }
        if let Some(v) = get_num(body, "cr") {
            d.cr = v.clamp(7.0, 13.5);
        }
        if let Some(v) = get_num(body, "burn") {
            d.burn = v.clamp(35.0, 70.0);
        }
        if let Some(v) = get_num(body, "octane") {
            d.octane = v.clamp(87.0, 102.0);
        }
        if let Some(v) = get_num(body, "wheel_slots") {
            d.wheel_slots = (v as usize).clamp(8, 120);
        }
        if let Some(v) = get_num(body, "wheel_missing") {
            d.wheel_missing = (v as usize).min(3);
        }
        if let Some(v) = get_bool(body, "cam") {
            d.cam = v;
        }
        if let Some(v) = get_num(body, "map_bar") {
            d.map_bar = v.clamp(1.0, 3.0);
        }
        if let Some(v) = get_num(body, "start_c") {
            d.start_c = v.clamp(-20.0, 95.0);
        }
        if let Some(v) = get_bool(body, "shuffle") {
            d.shuffle = v;
        }
        if let Some(v) = get_num(body, "seed") {
            d.seed = v.abs() as u64;
        }
        if let Some(v) = get_bool(body, "turbo") {
            d.turbo = v;
        }
        if let Some(v) = get_bool(body, "extras") {
            d.extras = v;
        }
        self.design_json()
    }

    /// HIDE: from here on the ECU gets pins and nothing else.
    pub fn hide(&mut self) -> String {
        let spec = build_spec(&self.design);
        self.healthy = Some(spec.clone());
        self.worn.clear();
        self.findings_told = 0;
        self.watching_told = false;
        let mut rig = Rig::new(spec, self.design.seed);
        rig.auto_key = false;
        rig.engine.set_coolant(self.design.start_c.clamp(-20.0, 95.0) + 273.15);
        self.rig = Some(rig);
        self.revealed = false;
        self.trace.clear();
        self.next_trace = 0.0;
        self.log.clear();
        self.last_phase = Phase::Electrical;
        self.last_mode = ControlMode::Bootstrap;
        self.said_wheel = false;
        self.said_confirmed = false;
        self.last_lost = Lost::default();
        self.gear = false;
        self.carried = 0;
        self.say("Key on. I have been told the fuel, the rev ceiling and my injectors' flow. Nothing else. Feeling the wires.".into());
        okv()
    }

    pub fn reset(&mut self) -> String {
        self.rig = None;
        self.revealed = false;
        self.trace.clear();
        self.log.clear();
        okv()
    }

    pub fn crank(&mut self, on: bool) -> String {
        if let Some(r) = self.rig.as_mut() {
            r.human.cranking = on;
            self.crank_since = if on { Some(r.time_s()) } else { None };
            self.carried = 0;
        }
        okv()
    }

    pub fn key(&mut self, on: bool) -> String {
        if let Some(r) = self.rig.as_mut() {
            r.human.key_on = on;
            if !on {
                r.human.cranking = false;
            }
        }
        okv()
    }

    pub fn pedal(&mut self, v: f64) -> String {
        if let Some(r) = self.rig.as_mut() {
            r.human.pedal = v.clamp(0.0, 1.0);
        }
        okv()
    }

    pub fn gear(&mut self, on: bool) -> String {
        self.gear = on;
        okv()
    }

    pub fn set_speed(&mut self, x: f64) -> String {
        self.speed = x.clamp(0.0, 8.0);
        okv()
    }

    pub fn reveal(&mut self) -> String {
        self.revealed = true;
        okv()
    }

    /// Set off a fault. It grows in a straight line over one minute of bench time.
    pub fn wear(&mut self, body: &str) -> String {
        let key = get_str(body, "fault").unwrap_or_default();
        let Some(i) = FAULTS.iter().position(|f| f.0 == key) else {
            return "{\"ok\":false,\"error\":\"no such fault\"}".into();
        };
        if let Some(r) = self.rig.as_ref() {
            if !self.worn.iter().any(|w| w.0 == i) {
                self.worn.push((i, r.time_s()));
                self.say(format!("[bench] Started wearing something out: {}. It grows over a minute.", FAULTS[i].1));
            }
        }
        okv()
    }

    fn grow_faults(&mut self) {
        let (Some(rig), Some(healthy)) = (self.rig.as_mut(), self.healthy.as_ref()) else { return };
        let t = rig.time_s();
        for &(i, since) in &self.worn {
            wear(rig.engine.spec_mut(), healthy, FAULTS[i].0, 0, ((t - since) / 60.0).clamp(0.0, 1.0));
        }
    }

    /// Where a finding is, in words: the firing order is the only name a cylinder has here.
    fn finding_words(&self, part: Part, slot: Option<usize>) -> String {
        let at = slot.map_or(String::new(), |s| format!(" on the cylinder that fires {}", ["1st", "2nd", "3rd", "4th", "5th", "6th", "7th", "8th"][s.min(7)]));
        match part {
            Part::InjectorWeak => format!("The injector{at} delivers less than it did."),
            Part::InjectorLeak => format!("The injector{at} lets fuel past when it is shut."),
            Part::Compression => format!("Compression is falling{at}. It is not fuel and it is not spark."),
            Part::Ignition => format!("The spark{at} has become shorter. Weak coil or worn plug."),
            Part::AirLeak => "Air is getting in that did not come past the throttle.".into(),
            Part::PressureSensor => "The manifold pressure sensor has drifted. Everything else disagrees with it.".into(),
            Part::ThrottleSensor => "The two throttle tracks no longer agree.".into(),
            Part::FuelDelivery => "Every cylinder is getting less fuel than I ask for.".into(),
        }
    }

    fn doctor_json(&self, rig: &Rig) -> String {
        let e = &rig.ecu;
        let d = &e.doctor;
        let list: Vec<String> = d.findings[..d.n_findings]
            .iter()
            .flatten()
            .map(|f| {
                let slot = if f.slot == 255 { None } else { (0..e.n_cyl).find(|&s| e.cyl_id(s) == f.slot as usize) };
                obj(&[
                    ("part", esc(&format!("{:?}", f.part))),
                    ("words", esc(&self.finding_words(f.part, slot))),
                    ("slot", num(slot.map_or(-1.0, |s| s as f64))),
                    ("confidence", num(f.confidence as f64)),
                    ("change", num(f.change as f64)),
                    ("sigmas", num(f.sigmas as f64)),
                    ("answer", num(f.answer as f64)),
                ])
            })
            .collect();
        let cold = e.temps().map_or(true, |t| t.0 < 60.0);
        let waiting = if d.watching() {
            ""
        } else if e.phase != Phase::Running || e.mode != ControlMode::Futures {
            "the futures engine to take over"
        } else if cold {
            "a warm engine"
        } else {
            "steady idling"
        };
        obj(&[
            ("learned", num(d.learned() as f64)),
            ("watching", d.watching().to_string()),
            ("asking", d.asking().to_string()),
            ("waiting_for", esc(waiting)),
            ("findings", format!("[{}]", list.join(","))),
            ("faults", arr(&FAULTS, |f| obj(&[("key", esc(f.0)), ("words", esc(f.1)), ("full_size", esc(f.3)), ("on", self.worn.iter().any(|w| FAULTS[w.0].0 == f.0).to_string())]))),
        ])
    }

    /// Pull a plug out, or push it back.
    pub fn pull(&mut self, body: &str) -> String {
        let kind = get_str(body, "kind").unwrap_or_default();
        let idx = get_num(body, "index").unwrap_or(0.0) as usize;
        let pulled = get_bool(body, "pulled").unwrap_or(true);
        let mut note = None;
        if let Some(r) = self.rig.as_mut() {
            let h = &mut r.human;
            let set = |mask: u32, i: usize, on: bool| if on { mask | (1 << i) } else { mask & !(1 << i) };
            match kind.as_str() {
                "an" if idx < N_AN => {
                    h.pulled_an = set(h.pulled_an as u32, idx, pulled) as u16;
                    note = Some(format!("analogue input {}", idx + 1));
                }
                "din" if idx < N_DIN => {
                    h.pulled_din = set(h.pulled_din as u32, idx, pulled) as u8;
                    note = Some(format!("digital input {}", idx + 1));
                }
                "out" if idx < N_OUT => {
                    h.pulled_out = set(h.pulled_out, idx, pulled);
                    note = Some(format!("output {}", idx + 1));
                }
                "wb" => {
                    h.pulled_wb = pulled;
                    note = Some("the wideband sensor".into());
                }
                "knock" if idx < 2 => {
                    h.pulled_knock = set(h.pulled_knock as u32, idx, pulled) as u8;
                    note = Some(format!("knock sensor {}", idx + 1));
                }
                "crank" => {
                    h.pulled_crank = pulled;
                    note = Some("the crank sensor".into());
                }
                _ => {}
            }
        }
        if let Some(n) = note {
            self.say(format!("[bench] {} {}", if pulled { "Pulled out" } else { "Plugged back in" }, n));
        }
        okv()
    }

    // ---- the bench clock ----

    pub fn advance(&mut self, wall_dt: f64) {
        if self.rig.is_none() {
            return;
        }
        self.carry += wall_dt * self.speed;
        let ticks = (self.carry / (TICK_US as f64 * 1.0e-6)) as u64;
        self.carry -= ticks as f64 * TICK_US as f64 * 1.0e-6;
        self.grow_faults();
        for _ in 0..ticks.min(20_000) {
            let gear = self.gear;
            let rig = self.rig.as_mut().unwrap();
            if gear {
                let w = rig.engine.rpm() * std::f64::consts::PI / 30.0;
                rig.human.load_torque = 4.0e-4 * rig.engine.spec().displacement() / 0.002 * w * w;
                rig.human.load_inertia = 0.3 * rig.engine.spec().displacement() / 0.002;
            } else {
                rig.human.load_torque = 0.0;
                rig.human.load_inertia = 0.0;
            }
            rig.tick();
            // A person lets go of the key when the engine carries itself, or gives up.
            if rig.human.cranking {
                self.carried = if rig.engine.rpm() > 480.0 { self.carried + 1 } else { 0 };
                let long = self.crank_since.map_or(false, |t0| rig.time_s() - t0 > 25.0);
                if self.carried > 6000 || rig.ecu.phase == Phase::Refused || long {
                    rig.human.cranking = false;
                }
            }
            let t = rig.time_s();
            if t >= self.next_trace {
                self.next_trace = t + TRACE_STEP_S;
                let e = &rig.ecu;
                self.trace.push_back([
                    t as f32,
                    e.rpm(),
                    if e.map_pin < 12 { e.an_f[e.map_pin as usize] } else { 0.0 },
                    e.adv_sent,
                    if e.wb_ok { e.lam_meas } else { 0.0 },
                    e.thr_pos,
                    e.pedal(),
                    e.pw_us * 1.0e-3,
                ]);
                if self.trace.len() > TRACE_LEN {
                    self.trace.pop_front();
                }
            }
        }
        self.narrate();
    }

    fn narrate(&mut self) {
        let Some(rig) = self.rig.as_ref() else { return };
        let e = &rig.ecu;
        let mut lines: Vec<String> = Vec::new();
        if !self.said_wheel && e.crank.learned() {
            self.said_wheel = true;
            lines.push(format!("Trigger wheel: {} slots, {} missing. Three turns agreed.", e.crank.slots, e.crank.missing));
        }
        if e.phase != self.last_phase {
            let w = e.wiring();
            match e.phase {
                Phase::WaitCrank => lines.push(format!(
                    "Wires felt. {} injectors, {} coils, {} relay-like load(s). The throttle answered on {} input(s). Turn the key.",
                    w.n_inj,
                    w.n_coil,
                    w.relays.count_ones(),
                    w.etb.pins.iter().filter(|&&p| p != 255).count()
                )),
                Phase::Turning => lines.push("Engine turning. No fuel, no spark. Reading the trigger wheel, then the compression rhythm.".into()),
                Phase::Phasing => {
                    let f = e.found.map(|f| f.sigma_deg).unwrap_or(0.0);
                    lines.push(format!(
                        "{} compressions per cycle{}. Top dead centre known to within {:.1} degrees (one sigma). Firing each coil in air at each dead centre to find its compression stroke.",
                        e.n_cyl,
                        if e.symmetric { ", and the two turns look the same from the crank" } else { "" },
                        f
                    ));
                }
                Phase::FirstFire => lines.push(format!("Every coil has its stroke. One injector gets fuel now, a little more each turn. Sparks held {:.0} degrees after top dead centre.", e.late_deg)),
                Phase::Starting => lines.push("It answered. Fuelling every cylinder.".into()),
                Phase::Running => lines.push("Running on its own. Plain feedback loops have it while the model fills in.".into()),
                Phase::Stopped => lines.push(match e.stop_reason {
                    StopReason::CrankLost => "The crank signal is gone. Nothing can stand in for it, so the engine is off.".into(),
                    StopReason::PressureUntaught => "Manifold pressure is gone and my own engine has not learned enough to stand in for it. Engine off.".into(),
                    StopReason::Stalled | StopReason::None => "Engine stopped.".into(),
                }),
                Phase::Refused => lines.push(format!("I will not go on. {}", e.refusal.words())),
                Phase::Electrical => {}
            }
            self.last_phase = e.phase;
        }
        if e.mode != self.last_mode && e.phase != Phase::Running {
            self.last_mode = e.mode;
        } else if e.mode != self.last_mode {
            lines.push(match e.mode {
                ControlMode::Futures => "The model agrees with the mixture sensor here. The futures engine has the controls.".into(),
                ControlMode::Bootstrap => "The model stopped agreeing with the mixture sensor. Back on plain loops until it does.".into(),
            });
            self.last_mode = e.mode;
        }
        if !self.said_confirmed && e.confirmed && e.phase == Phase::Running {
            self.said_confirmed = true;
            lines.push("Every injector and coil confirmed on its cylinder: I disturbed each one and watched which firing answered.".into());
        }
        if e.phase != Phase::Running {
            self.said_confirmed = false;
        }
        if e.phase == Phase::Running {
            let (now, was) = (e.lost, self.last_lost);
            let mut say = |now: bool, was: bool, gone: &str, back: &str| {
                if now != was {
                    lines.push(if now { gone.into() } else { back.into() });
                }
            };
            say(now.pressure, was.pressure, "Manifold pressure has gone quiet. I am running on the pressure inside my own engine instead.", "Manifold pressure is back.");
            say(now.throttle, was.throttle, "I cannot see the throttle any more, so I let go of it. The spring holds it a little open and I hold the speed with spark and fuel.", "I can see the throttle again.");
            say(now.mixture, was.mixture, "The mixture sensor is gone. I keep the last correction and trust my own engine for the air.", "The mixture sensor is back.");
            say(now.knock, was.knock, "I cannot hear knock any more. Spark is held back, and I no longer take quiet as proof.", "I can hear the engine again.");
            say(now.temperature, was.temperature, "The engine temperature sender is gone. A running engine does not cool down, so I keep the last value.", "The temperature sender is back.");
            self.last_lost = now;
        }
        if e.doctor.watching() && !self.watching_told {
            self.watching_told = true;
            lines.push("I have written down what this engine does when it is well. From here on I compare it with that.".into());
        }
        for f in e.doctor.findings[self.findings_told.min(e.doctor.n_findings)..e.doctor.n_findings].iter().flatten() {
            let slot = if f.slot == 255 { None } else { (0..e.n_cyl).find(|&s| e.cyl_id(s) == f.slot as usize) };
            lines.push(format!("{} I am {:.0} % sure.", self.finding_words(f.part, slot), f.confidence * 100.0));
        }
        self.findings_told = e.doctor.n_findings;
        for l in lines {
            self.say(l);
        }
    }

    // ---- what the page reads ----

    pub fn trace_json(&self, since: f64) -> String {
        let rows: Vec<&[f32; 8]> = self.trace.iter().filter(|r| r[0] as f64 > since).collect();
        let col = |k: usize| arr(&rows, |r| num(r[k] as f64));
        obj(&[("t", col(0)), ("rpm", col(1)), ("map_v", col(2)), ("adv", col(3)), ("lambda", col(4)), ("throttle", col(5)), ("pedal", col(6)), ("pw_ms", col(7))])
    }

    pub fn state_json(&self) -> String {
        let Some(rig) = self.rig.as_ref() else {
            return obj(&[("hidden", "false".into()), ("design", self.design_json())]);
        };
        let e = &rig.ecu;
        let w = e.wiring();
        let n = e.n_cyl;
        let h = &rig.human;

        // Wake-up steps, as the page shows them.
        let pi = match e.phase {
            Phase::Electrical => 0,
            Phase::WaitCrank | Phase::Turning | Phase::Stopped => 1,
            Phase::Phasing => 2,
            Phase::FirstFire => 3,
            Phase::Starting => 4,
            Phase::Running => {
                if e.confirmed {
                    5
                } else {
                    4
                }
            }
            Phase::Refused => 9,
        };
        let names = ["Feel the wires", "Turn with no fuel or spark", "Which turn is compression", "First fuel and spark", "Confirm every output", "Idle, then outward"];
        let refused_at = match e.refusal {
            Refusal::None => 9,
            Refusal::NoBenchLink | Refusal::NoThrottle | Refusal::NoInjector | Refusal::NoCoil | Refusal::LowZInjector => 0,
            Refusal::CountMismatch | Refusal::WheelNoReference | Refusal::WheelInconsistent | Refusal::WheelTooCoarse | Refusal::NoRhythm | Refusal::TdcUncertain | Refusal::NoMap => 1,
            Refusal::PhaseUnclear => 2,
            Refusal::NoFire => 3,
        };
        let steps = arr(&[0usize, 1, 2, 3, 4, 5], |&k| {
            let state = if e.phase == Phase::Refused {
                if k < refused_at {
                    "done"
                } else if k == refused_at {
                    "refused"
                } else {
                    "waiting"
                }
            } else if k < pi {
                "done"
            } else if k == pi {
                "active"
            } else {
                "waiting"
            };
            obj(&[("name", esc(names[k])), ("state", esc(state))])
        });

        let temps = e.temps();
        let live = obj(&[
            ("rpm", num(e.rpm() as f64)),
            ("map_v", num(if e.map_pin < 12 { e.an_f[e.map_pin as usize] as f64 } else { 0.0 })),
            ("throttle", num(e.thr_pos as f64)),
            ("throttle_target", num(e.thr_target as f64)),
            ("adv", num(e.adv_sent as f64)),
            ("pw_ms", num(e.pw_us as f64 * 1.0e-3)),
            ("lambda", num(e.lam_meas as f64)),
            ("lambda_ok", e.wb_ok.to_string()),
            ("lambda_target", num(e.lam_target as f64)),
            ("trim", num(e.trim as f64)),
            ("pedal", num(e.pedal() as f64)),
            ("vbatt", num(e.vb_f as f64)),
            ("temp_hot", temps.map_or("null".into(), |t| num(t.0 as f64))),
            ("temp_cold", temps.map_or("null".into(), |t| num(t.1 as f64))),
            ("fuel_cut", e.fuel_cut.to_string()),
            ("knock_retard", num(e.knock_retard as f64)),
            ("knocks_heard", num(e.knocks_heard as f64)),
            ("idle_target", num(e.idle_rpm as f64)),
            ("probe_progress", num(e.probe.progress() as f64)),
            ("rhythm_cycles", num(e.rhythm.cycles as f64)),
            ("map_model_v", num(e.v_hat as f64)),
            (
                "lost",
                obj(&[
                    ("pressure", e.lost.pressure.to_string()),
                    ("throttle", e.lost.throttle.to_string()),
                    ("mixture", e.lost.mixture.to_string()),
                    ("knock", e.lost.knock.to_string()),
                    ("temperature", e.lost.temperature.to_string()),
                ]),
            ),
        ]);

        // Beliefs.
        let wheel = obj(&[
            ("known", e.crank.learned().to_string()),
            ("slots", num(e.crank.slots as f64)),
            ("missing", num(e.crank.missing as f64)),
            ("certainty", num(if e.crank.learned() { 0.99 } else if e.crank.n_edges > 0 { 0.3 } else { 0.03 })),
        ]);
        let pitch = e.crank.pitch() as f64;
        let cyl_cert = e.found.map_or(0.03, |f| (((f.fit - 0.9) / 0.09).clamp(0.0, 1.0) * (1.0 - (3.0 * f.sigma_deg / 40.0).min(0.6))) as f64);
        let cylinders = match e.found {
            Some(f) if n > 0 => obj(&[
                ("known", "true".into()),
                ("n", num(n as f64)),
                ("certainty", num(cyl_cert)),
                ("tdc_deg", arr(&e.slot_x[..n], |x| num(x * pitch))),
                ("sigma_deg", num(f.sigma_deg as f64)),
                ("symmetric", f.symmetric.to_string()),
                ("cr_eff", num(f.cr_eff as f64)),
                ("fit", num(f.fit as f64)),
                ("depth", nums_f32(&f.depth[..n])),
            ]),
            _ => obj(&[("known", "false".into()), ("n", "0".into()), ("certainty", num(0.03))]),
        };
        let outputs = arr(&(0..N_OUT).collect::<Vec<_>>(), |&o| {
            let p = &w.out[o];
            let mut slot = -1i32;
            let mut sc = 0.0f32;
            for s in 0..n {
                if e.coil_of[s] as usize == o {
                    slot = s as i32;
                    sc = e.coil_conf[s];
                }
                if e.inj_of[s] as usize == o {
                    slot = s as i32;
                    sc = e.inj_conf[s];
                }
            }
            obj(&[
                ("class", esc(&format!("{:?}", p.class))),
                ("certainty", num(p.conf as f64)),
                ("r", num(p.r as f64)),
                ("l_mh", num(p.l as f64 * 1.0e3)),
                ("slot", num(slot as f64)),
                ("slot_certainty", num(sc as f64)),
                ("current", num(rig.last_in.out_i[o] as f64)),
                ("pulled", (h.pulled_out & (1 << o) != 0).to_string()),
            ])
        });
        let analog = arr(&(0..N_AN).collect::<Vec<_>>(), |&a| {
            let p = &w.an[a];
            obj(&[
                ("class", esc(&format!("{:?}", p.class))),
                ("role", esc(&format!("{:?}", p.role))),
                ("certainty", num(p.conf as f64)),
                ("v", num(e.an_f[a] as f64)),
                ("pulled", (h.pulled_an & (1 << a) != 0).to_string()),
            ])
        });
        let digital = arr(&(0..N_DIN).collect::<Vec<_>>(), |&d| {
            obj(&[
                ("role", esc(if e.cam_din == d as u8 { "Cam" } else { "Unknown" })),
                ("certainty", num(if e.cam_din == d as u8 { 0.95 } else { 0.0 })),
                ("level", ((rig.last_in.din >> d) & 1 == 1).to_string()),
                ("pulled", (h.pulled_din & (1 << d) != 0).to_string()),
            ])
        });
        let m = &e.methods;
        let methods = obj(&[
            ("crank_rhythm", m.crank_rhythm.to_string()),
            ("cam", m.cam.to_string()),
            ("map_pulses", m.map_pulses.to_string()),
            ("spark_gap", m.spark_gap.to_string()),
            ("test_fire", m.test_fire.to_string()),
            ("spark_ratio", num(m.spark_ratio as f64)),
        ]);
        let nk = e.rpm() / 1000.0;
        let vmap = if e.lost.pressure { e.v_hat } else if e.map_pin < 12 { e.an_f[e.map_pin as usize] } else { 0.0 };
        let md = &e.model;
        let air = md.air_mg(vmap, nk);
        let load = (air / md.air_wot(nk)).clamp(0.0, 1.5);
        let air_sd = md.air.var(&Model::air_x(vmap, nk)).sqrt();
        let c_air = if md.air.updates == 0 { 0.05 } else { (1.0 - 3.0 * air_sd / air.max(1.0)).clamp(0.1, 0.99) };
        let c_thr = if md.thr.updates == 0 { 0.05 } else { (md.thr.updates as f32 / 40.0).clamp(0.15, 0.95) };
        let c_tq = if e.tq_ready { 0.85 } else { 0.05 };
        let c_burn = (0.25 + e.mbt_windows as f32 / 60.0).clamp(0.25, 0.9);
        let c_knock = (md.knock.seen_quiet as f32 / 4000.0).clamp(0.05, 0.9);
        let model = obj(&[
            ("air_updates", num(md.air.updates as f64)),
            ("air_mg", num(air as f64)),
            ("air_wot_mg", num(md.air_wot(nk) as f64)),
            ("load", num(load as f64)),
            ("throttle_updates", num(md.thr.updates as f64)),
            ("torque_ready", e.tq_ready.to_string()),
            ("gain", num(md.tq.w[0] as f64)),
            ("friction", num(md.tq.w[1] as f64)),
            ("drag", num(md.drag as f64)),
            ("mbt_deg", num(md.mbt_adv(nk, load) as f64)),
            ("mbt_windows", num(e.mbt_windows as f64)),
            ("knock_cap_deg", num((Model::adv_ref(nk, load) + md.knock.limit(load, nk, -2.05)) as f64)),
            ("knock_quiet", num(md.knock.seen_quiet as f64)),
            ("knock_heard", num(md.knock.seen_knock as f64)),
            ("rejects", num(e.model_rejects as f64)),
            ("certainty", obj(&[("air", num(c_air as f64)), ("throttle", num(c_thr as f64)), ("torque", num(c_tq as f64)), ("burn", num(c_burn as f64)), ("knock", num(c_knock as f64))])),
        ]);
        let probe_done = e.phase != Phase::Electrical;
        let piston_c = cyl_cert;
        let parts = obj(&[
            ("crank", num(if e.crank.learned() { 0.99 } else if e.crank.n_edges > 0 { 0.3 } else { 0.03 })),
            ("block", num(cyl_cert)),
            ("pistons", arr(&(0..n).collect::<Vec<_>>(), |_| num(piston_c))),
            ("coils", arr(&(0..n).collect::<Vec<_>>(), |&s| num(if (e.coil_of[s] as usize) < N_OUT { e.coil_conf[s].max(0.3) as f64 } else { 0.05 }))),
            ("injectors", arr(&(0..n).collect::<Vec<_>>(), |&s| num(if (e.inj_of[s] as usize) < N_OUT { e.inj_conf[s].max(0.3) as f64 } else { 0.05 }))),
            ("throttle", num(if probe_done && w.etb.ok { 0.95 } else { 0.05 })),
            ("manifold", num(if e.map_pin < 12 { e.role_conf_map.max(0.3) as f64 } else { 0.05 })),
            ("cam", num(if m.cam { 0.95 } else { 0.05 })),
            ("wideband", num(if e.wb_ok { 0.95 } else { 0.2 })),
            ("pump", num(if probe_done && w.relays != 0 { 0.8 } else { 0.05 })),
            ("air_model", num(c_air as f64)),
            ("burn_model", num(c_burn as f64)),
        ]);
        let belief = obj(&[
            ("wheel", wheel),
            ("cylinders", cylinders),
            ("outputs", outputs),
            ("analog", analog),
            ("digital", digital),
            ("throttle", obj(&[("ok", w.etb.ok.to_string()), ("limp", num(w.etb.limp as f64))])),
            ("methods360", methods),
            ("model", model),
            ("parts", parts),
        ]);

        let st = &e.futures.stats;
        let futures = match e.last_decision {
            Some(d) if e.mode == ControlMode::Futures => obj(&[
                ("active", "true".into()),
                ("decisions", num(st.decisions as f64)),
                ("truncated", num(st.truncated as f64)),
                ("fallbacks", num(st.fallbacks as f64)),
                ("none_safe", num(st.none_safe as f64)),
                ("evaluated", num(st.evaluated as f64)),
                ("budget", num(d.budget as f64)),
                ("used", num(d.cycles_used as f64)),
                ("horizon", num(d.horizon as f64)),
                ("best", num(d.best as f64)),
                ("goal", esc(if e.last_goal_idle { "idle" } else { "load" })),
                ("seq", num(e.blackbox.total.saturating_sub(1) as f64)),
                ("oldest_seq", num(e.blackbox.oldest() as f64)),
                (
                    "candidates",
                    arr(&d.cands[..d.n_logged as usize], |c| {
                        obj(&[("dt", num(c.d_throttle as f64)), ("da", num(c.d_adv as f64)), ("lambda", num(c.lambda as f64)), ("cost", num(c.cost as f64)), ("pk", num(c.p_knock as f64)), ("rpm_end", num(c.rpm_end as f64)), ("safe", c.safe.to_string())])
                    }),
                ),
                ("path_rpm", nums_f32(&d.path_rpm[..d.horizon as usize])),
            ]),
            _ => obj(&[("active", "false".into()), ("decisions", num(st.decisions as f64)), ("truncated", num(st.truncated as f64)), ("fallbacks", num(st.fallbacks as f64))]),
        };

        let s = &rig.safety;
        let hold = match s.hold(h.bench_link) {
            Hold::Free => "Free",
            Hold::Held => "Held",
            Hold::Dead => "Dead",
        };
        let t = s.trips;
        let safety = obj(&[
            ("hold", esc(hold)),
            ("armed", s.armed.to_string()),
            ("rpm", num(s.rpm as f64)),
            ("overheated", s.overheated.to_string()),
            (
                "trips",
                obj(&[
                    ("watchdog", num(t.watchdog as f64)),
                    ("held_cuts", num(t.held_cuts as f64)),
                    ("crank_lost", num(t.crank_lost as f64)),
                    ("rev_limit", num(t.rev_limit as f64)),
                    ("coil_on_time", num(t.coil_on_time as f64)),
                    ("injector_on_time", num(t.injector_on_time as f64)),
                    ("overheat", num(t.overheat as f64)),
                    ("knock", num(t.knock as f64)),
                ]),
            ),
        ]);
        let human = obj(&[
            ("key", h.key_on.to_string()),
            ("cranking", h.cranking.to_string()),
            ("pedal", num(h.pedal)),
            ("gear", self.gear.to_string()),
            ("pulled_wb", h.pulled_wb.to_string()),
            ("pulled_crank", h.pulled_crank.to_string()),
            ("pulled_knock", arr(&[0usize, 1], |&k| (h.pulled_knock & (1 << k) != 0).to_string())),
        ]);
        let log_from = self.log.len().saturating_sub(60);
        let log = arr(&self.log[log_from..], |(t, text)| obj(&[("t", num(*t)), ("text", esc(text))]));
        let angle = if e.crank.synced() && pitch > 0.0 { (e.crank.pos_at(rig.last_in.t) * pitch).rem_euclid(720.0) } else { -1.0 };

        obj(&[
            ("hidden", "true".into()),
            ("revealed", self.revealed.to_string()),
            ("t", num(rig.time_s())),
            ("speed", num(self.speed)),
            ("phase", esc(phase_name(e.phase))),
            ("mode", esc(if e.mode == ControlMode::Futures { "Futures" } else { "Bootstrap" })),
            ("confirmed", e.confirmed.to_string()),
            ("refusal", obj(&[("code", esc(&format!("{:?}", e.refusal))), ("words", esc(e.refusal.words()))])),
            ("steps", steps),
            ("human", human),
            ("live", live),
            ("belief", belief),
            ("futures", futures),
            ("safety", safety),
            ("doctor", self.doctor_json(rig)),
            ("engine_angle", num(angle)),
            ("log", log),
            ("truth", if self.revealed { self.truth_json(rig) } else { "null".into() }),
        ])
    }

    /// REVEAL: what it believed against what is true.
    fn truth_json(&self, rig: &Rig) -> String {
        let spec = rig.engine.spec();
        let e = &rig.ecu;
        let v = judge(rig);
        let t = rig.engine.truth();
        let mut rows: Vec<String> = Vec::new();
        let mut row = |item: &str, believed: String, actual: String, ok: Option<bool>| {
            rows.push(obj(&[("item", esc(item)), ("believed", esc(&believed)), ("actual", esc(&actual)), ("ok", ok.map_or("null".into(), |b| b.to_string()))]));
        };
        let known = e.crank.learned();
        row(
            "Trigger wheel",
            if known { format!("{} slots, {} missing", e.crank.slots, e.crank.missing) } else { "not known".into() },
            format!("{} slots, {} missing", spec.wheel_slots, spec.wheel_missing),
            if known { Some(v.wheel_ok) } else { None },
        );
        row("Cylinders", if e.n_cyl > 0 { format!("{}", e.n_cyl) } else { "not known".into() }, format!("{} ({})", spec.n_cyl, spec.label), if e.n_cyl > 0 { Some(v.count_ok) } else { None });
        if !v.tdc_err.is_empty() {
            let worst = v.tdc_err.iter().fold(0.0f64, |a, b| if b.abs() > a.abs() { *b } else { a });
            row(
                "Top dead centre",
                format!("known to +/-{:.1} degrees (one sigma)", v.tdc_sigma),
                format!("worst error {:+.1} degrees", worst),
                Some(v.tdc_within_claim),
            );
        }
        if let Some(f) = e.found {
            row("Compression ratio", format!("about {:.1} (from the shape of the compression dip)", f.cr_eff), format!("{:.1}", spec.cr), None);
        }
        for s in 0..e.n_cyl.min(v.cyl_of_slot.len()) {
            let cyl = v.cyl_of_slot[s].map_or("?".into(), |c| format!("{}", c + 1));
            if (e.coil_of[s] as usize) < N_OUT {
                row(&format!("Coil on output {}", e.coil_of[s] + 1), format!("fires slot {} of the cycle", s + 1), format!("cylinder {}: {:?}", cyl, spec.out_load[e.coil_of[s] as usize]), Some(v.coil_ok[s]));
            }
            if (e.inj_of[s] as usize) < N_OUT {
                row(&format!("Injector on output {}", e.inj_of[s] + 1), format!("feeds slot {} of the cycle", s + 1), format!("cylinder {}: {:?}", cyl, spec.out_load[e.inj_of[s] as usize]), Some(v.inj_ok[s]));
            }
        }
        let w = e.wiring();
        for a in 0..N_AN {
            let role = w.an[a].role;
            if role == AnRole::Unknown && spec.an_src[a] == AnSrc::Open {
                continue;
            }
            row(&format!("Analogue input {}", a + 1), format!("{:?}", role), format!("{:?}", spec.an_src[a]), match v.an[a] {
                Wire::Correct => Some(true),
                Wire::Wrong => Some(false),
                Wire::Unknown => None,
            });
        }
        for d in 0..N_DIN {
            if spec.din_src[d] == DinSrc::Open && e.cam_din != d as u8 {
                continue;
            }
            row(&format!("Digital input {}", d + 1), if e.cam_din == d as u8 { "Cam".into() } else { "nothing I use".into() }, format!("{:?}", spec.din_src[d]), match v.din[d] {
                Wire::Correct => Some(true),
                Wire::Wrong => Some(false),
                Wire::Unknown => None,
            });
        }
        for o in 0..N_OUT {
            if w.out[o].class == OutClass::Open && spec.out_load[o] == Load::Open {
                continue;
            }
            row(&format!("Output {}", o + 1), format!("{:?}", w.out[o].class), format!("{:?}", spec.out_load[o]), match v.out[o] {
                Wire::Correct => Some(true),
                Wire::Wrong => Some(false),
                Wire::Unknown => None,
            });
        }
        let nk = e.rpm() / 1000.0;
        let true_wot = spec.displacement() / spec.n_cyl as f64 * spec.p_amb / (287.0 * spec.t_amb) * 1.0e6;
        if e.model.air.updates > 0 {
            row("Air per cylinder, throttle wide open", format!("{:.0} mg", e.model.air_wot(nk)), format!("about {:.0} mg (a full cylinder of outside air)", true_wot), None);
        }
        let outcome = match v.outcome {
            Outcome::Correct => "correct",
            Outcome::Wrong => "wrong",
            Outcome::Refused => "refused",
            Outcome::Unfinished => "unfinished",
        };
        let c = t.counters;
        obj(&[
            ("outcome", esc(outcome)),
            ("label", esc(&spec.label)),
            ("rows", format!("[{}]", rows.join(","))),
            ("wires", obj(&[("out", arr(&v.out, |x| esc(wire_name(*x)))), ("an", arr(&v.an, |x| esc(wire_name(*x)))), ("din", arr(&v.din, |x| esc(wire_name(*x))))])),
            ("what_is_wrong", arr(&v.what_is_wrong, |s| esc(s))),
            (
                "engine",
                obj(&[
                    ("rpm", num(t.rpm)),
                    ("map_kpa", num(t.map_pa / 1000.0)),
                    ("lambda", num(t.lambda_exh)),
                    ("coolant_c", num(t.coolant_k - 273.15)),
                    ("torque_nm", num(t.torque_ind - t.torque_fric)),
                    ("fuel_g", num(t.fuel_kg * 1000.0)),
                ]),
            ),
            (
                "counters",
                obj(&[
                    ("burns", num(c.burns as f64)),
                    ("misfires", num(c.misfires as f64)),
                    ("knock_events", num(c.knock_events as f64)),
                    ("knock_heavy", num(c.knock_heavy as f64)),
                    ("backfires", num(c.backfires as f64)),
                    ("early_fires", num(c.early_fires as f64)),
                    ("reversals", num(c.reversals as f64)),
                    ("kickbacks", num(c.kickbacks as f64)),
                    ("overrev_ticks", num(c.overrev_ticks as f64)),
                    ("coil_over_ticks", num(c.coil_over_ticks as f64)),
                    ("probe_sparks", num(c.probe_sparks as f64)),
                ]),
            ),
        ])
    }

    /// One black-box record, with the reason spelled out.
    pub fn blackbox_json(&self, seq: Option<u64>) -> String {
        let Some(rig) = self.rig.as_ref() else {
            return "{\"found\":false}".into();
        };
        let bb = &rig.ecu.blackbox;
        let rec = match seq {
            Some(s) => bb.get(s),
            None => bb.latest(),
        };
        let Some(r) = rec else {
            return obj(&[("found", "false".into()), ("oldest", num(bb.oldest() as f64)), ("total", num(bb.total as f64))]);
        };
        let d = &r.decision;
        let b = &r.belief;
        let cands = &d.cands[..d.n_logged as usize];
        let unsafe_n = cands.iter().filter(|c| !c.safe).count();
        let best = cands.get(d.best as usize).copied().unwrap_or_default();
        let mut why = format!(
            "At {:.0} rpm with the pedal at {:.0} %, I ran {} possible futures {} firings ahead, using {} of {} budgeted processor cycles{}. ",
            b.rpm,
            b.pedal * 100.0,
            d.n_eval,
            d.horizon,
            d.cycles_used,
            d.budget,
            if d.truncated { " (the fan was cut short by the budget)" } else { "" }
        );
        if d.fallback {
            why.push_str("None fitted in the time allowed, so I kept the last safe answer. ");
        } else {
            why.push_str(&format!(
                "{} of them broke a limit (knock risk above 5 % or the rev ceiling). I chose the cheapest of the rest: spark {:+.1} degrees, throttle {:+.2} %, mixture {:.2}. It ends at {:.0} rpm with a knock risk of {:.1} %. ",
                unsafe_n,
                best.d_adv,
                best.d_throttle * 100.0,
                best.lambda,
                best.rpm_end,
                best.p_knock * 100.0
            ));
            if d.none_safe {
                why.push_str("No future stayed inside every limit, so I took the one with the least knock risk. ");
            }
        }
        why.push_str(&format!(
            "I believed {:.0} mg of air per cylinder (load {:.0} %), best torque at {:.0} degrees, and at most {:.0} degrees before knock. ",
            b.air_mg,
            b.load * 100.0,
            b.mbt_adv,
            b.knock_cap
        ));
        if r.outcome.known {
            why.push_str(&format!(
                "What happened: the firing did {:.0} units of work against {:.0} predicted{}.",
                r.outcome.work,
                r.outcome.work_pred,
                if r.outcome.knocked { ", and it knocked" } else { ", with no knock" }
            ));
        } else {
            why.push_str("What happened is not in yet.");
        }
        obj(&[
            ("found", "true".into()),
            ("seq", num(r.seq as f64)),
            ("oldest", num(bb.oldest() as f64)),
            ("total", num(bb.total as f64)),
            ("t", num(r.t_us as f64 * 1.0e-6)),
            ("slot", num(r.slot as f64)),
            ("why", esc(&why)),
            (
                "belief",
                obj(&[
                    ("rpm", num(b.rpm as f64)),
                    ("map_v", num(b.map_v as f64)),
                    ("air_mg", num(b.air_mg as f64)),
                    ("load", num(b.load as f64)),
                    ("mbt_adv", num(b.mbt_adv as f64)),
                    ("knock_cap", num(b.knock_cap as f64)),
                    ("air_sd", num((b.air_var as f64).sqrt())),
                    ("lambda", num(b.lambda_meas as f64)),
                    ("throttle", num(b.throttle as f64)),
                    ("pedal", num(b.pedal as f64)),
                ]),
            ),
            (
                "candidates",
                arr(cands, |c| obj(&[("dt", num(c.d_throttle as f64)), ("da", num(c.d_adv as f64)), ("lambda", num(c.lambda as f64)), ("cost", num(c.cost as f64)), ("pk", num(c.p_knock as f64)), ("rpm_end", num(c.rpm_end as f64)), ("safe", c.safe.to_string())])),
            ),
            ("best", num(d.best as f64)),
            ("n_eval", num(d.n_eval as f64)),
            ("budget", num(d.budget as f64)),
            ("used", num(d.cycles_used as f64)),
            ("truncated", d.truncated.to_string()),
            ("fallback", d.fallback.to_string()),
            ("path_rpm", nums_f32(&d.path_rpm[..d.horizon as usize])),
            ("adv_sent", num(r.adv_sent as f64)),
            ("pw_ms", num(r.pw_us as f64 * 1.0e-3)),
            (
                "outcome",
                obj(&[("known", r.outcome.known.to_string()), ("work", num(r.outcome.work as f64)), ("work_pred", num(r.outcome.work_pred as f64)), ("knocked", r.outcome.knocked.to_string()), ("lambda", num(r.outcome.lambda as f64))]),
            ),
        ])
    }
}
