//! One bench session: wake an ECU on one hidden engine, let it start and settle, drive
//! it, and write down what happened. All numbers come from the hidden truth or from
//! the judge; none are taken on the ECU's word.

use coldread_ecu::ecu::ControlMode;
use coldread_ecu::Phase;
use coldread_rig::json::{arr, esc, num, obj};
use coldread_rig::{judge, Outcome, Rig, Wire};
use hidden_engine::EngineSpec;

#[derive(Clone, Copy, Debug)]
pub struct Script {
    /// Idle this long after the futures engine takes over (or after `settle_cap_s`), then measure.
    pub settle_cap_s: f64,
    /// Drive part: in gear, part throttle, full throttle, lift.
    pub drive: bool,
    /// After the drive, pull the pressure sensor and see whether the engine lives.
    pub lose_pressure: bool,
}

impl Default for Script {
    fn default() -> Self {
        Script { settle_cap_s: 60.0, drive: true, lose_pressure: false }
    }
}

/// What the crank is geared to: extra inertia, and a drag that grows with speed squared,
/// sized so that about 85 N m per litre balances at 70 % of the rev ceiling. Full throttle
/// then settles in the middle of the range.
#[derive(Clone, Copy, Debug)]
pub struct Load {
    k: f64,
    inertia: f64,
}

impl Load {
    pub fn for_engine(spec: &EngineSpec) -> Load {
        let disp = spec.displacement();
        let w = 0.7 * spec.rev_ceiling * std::f64::consts::PI / 30.0;
        Load { k: 85.0 * disp * 1000.0 / (w * w), inertia: 0.3 * disp / 0.002 }
    }
    pub fn apply(&self, rig: &mut Rig, gear: bool) {
        let w = rig.engine.rpm() * std::f64::consts::PI / 30.0;
        rig.human.load_torque = if gear { self.k * w * w } else { 0.0 };
        rig.human.load_inertia = if gear { self.inertia } else { 0.0 };
    }
}

#[derive(Clone, Debug, Default)]
pub struct Stat {
    n: f64,
    sum: f64,
    sq: f64,
}

impl Stat {
    pub fn add(&mut self, x: f64) {
        self.n += 1.0;
        self.sum += x;
        self.sq += x * x;
    }
    pub fn mean(&self) -> f64 {
        if self.n > 0.0 {
            self.sum / self.n
        } else {
            f64::NAN
        }
    }
    pub fn sd(&self) -> f64 {
        if self.n > 1.0 {
            ((self.sq / self.n - self.mean() * self.mean()).max(0.0)).sqrt()
        } else {
            f64::NAN
        }
    }
}

#[derive(Clone, Debug)]
pub struct RunResult {
    pub seed: u64,
    pub label: String,
    pub n_cyl: usize,
    pub start_c: f64,
    pub shuffled: bool,
    pub outcome: Outcome,
    pub refusal: String,
    pub what_is_wrong: Vec<String>,
    pub t_wires: Option<f64>,
    pub crank_to_first_burn: Option<f64>,
    pub crank_to_running: Option<f64>,
    pub crank_attempts: u32,
    pub key_to_confirmed: Option<f64>,
    pub key_to_futures: Option<f64>,
    pub tdc_worst: f64,
    pub tdc_sigma: f64,
    pub tdc_within: bool,
    pub wires: [u32; 3],
    pub idle_target: f64,
    pub idle_rpm: f64,
    pub idle_rpm_sd: f64,
    pub idle_lambda: f64,
    pub part_torque: f64,
    pub part_rpm: f64,
    pub part_lambda: f64,
    /// Scatter of the mixture over the whole part-throttle leg, tip-in included.
    pub part_lambda_sd: f64,
    pub wot_torque: f64,
    pub wot_rpm: f64,
    pub wot_lambda: f64,
    pub wot_adv: f64,
    pub burns: u64,
    pub misfires: u64,
    pub knock_events: u64,
    pub knock_heavy: u64,
    pub backfires: u64,
    pub early_fires: u64,
    pub reversals: u64,
    pub kickbacks: u64,
    pub overrev_ticks: u64,
    pub coil_over_ticks: u64,
    pub probe_sparks: u64,
    pub decisions: u64,
    pub truncated: u64,
    pub missed: u64,
    pub max_cycles: u32,
    pub budget: u32,
    pub model_rejects: u32,
    pub safety_cuts: u32,
    pub methods: [bool; 5],
    pub symmetric_true: bool,
    /// The model's air per cylinder at wide open throttle, over a cylinder full of outside air.
    pub air_wot_ratio: f64,
    pub mbt_windows: u32,
    pub mbt_dropped: u32,
    pub engine_s: f64,
    /// Alive six seconds after losing the pressure sensor. None if it was never pulled.
    pub survived_loss: Option<bool>,
}

/// CR_TRACE="from,to,step" (seconds) prints what is happening inside a run.
pub fn trace(rig: &Rig) {
    static WINDOW: std::sync::OnceLock<Option<[f64; 3]>> = std::sync::OnceLock::new();
    let w = WINDOW.get_or_init(|| {
        let v: Vec<f64> = std::env::var("CR_TRACE").ok()?.split(',').filter_map(|x| x.parse().ok()).collect();
        (v.len() == 3).then(|| [v[0], v[1], v[2]])
    });
    let Some([from, to, step]) = *w else { return };
    let ticks = (step / 50.0e-6).round().max(1.0) as u64;
    let t = rig.time_s();
    if t < from || t > to || (rig.last_in.t / 50) % ticks != 0 {
        return;
    }
    let (e, x) = (&rig.ecu, rig.engine.truth());
    let c = x.counters;
    println!(
        "t {:6.2} {:?}/{:?} rpm {:5.0}>{:4.0} map {:5.1} v {:.2}~{:.2} thr {:.3}>{:.3} adv {:5.1} pw {:5.0} lam {:.2}/{:.2} (true {:.2}) cut {} ped {:.2} trim {:.2} drag {:5.0} Tind {:6.1} burn {} mis {} hold {:?} cuts {} rdy {:08b} doc {:.1}/{} lost {:?} cyl {}",
        t, e.phase, e.mode, x.rpm, e.idle_now, x.map_pa / 1000.0, rig.last_in.an_v[e.map_pin.min(11) as usize], e.v_hat, x.throttle, e.thr_target, e.adv_sent, e.pw_us, e.lam_meas, e.lam_target, x.lambda_exh, e.fuel_cut as u8,
        e.pedal(), e.trim, e.model.drag, x.torque_ind, c.burns, c.misfires, rig.safety.hold(true), rig.safety.trips.held_cuts, e.ready_flags, e.doctor.learned(), e.doctor.windows, e.lost,
        x.cyl[..rig.engine.spec().n_cyl].iter().map(|c| format!("[{:.2} {:.2} {:.0}mg {}]", c.lambda, c.residual, c.air_kg * 1.0e6, c.cycles)).collect::<String>()
    );
}

/// Wake, start, settle, drive.
pub fn run(spec: EngineSpec, seed: u64, script: Script) -> RunResult {
    run_with(spec, seed, script, coldread_ecu::Features::ALL)
}

/// The same with some of the ECU's abilities switched off.
pub fn run_with(spec: EngineSpec, seed: u64, script: Script, features: coldread_ecu::Features) -> RunResult {
    let label = spec.label.clone();
    let n_true = spec.n_cyl;
    let start_c = spec.t_coolant0 - 273.15;
    let shuffled = spec.out_load[0] != hidden_engine::Load::Injector(0);
    let disp = spec.displacement();
    let symmetric_true = spec.symmetric_360();
    let full_cyl_mg = disp / spec.n_cyl as f64 * spec.p_amb / (287.0 * spec.t_amb) * 1.0e6;
    let load = Load::for_engine(&spec);
    let mut rig = Rig::new(spec, seed);
    rig.ecu.features = features;
    let dt = 50.0e-6;
    let mut t_wires = None;
    let mut first_burn = None;
    let mut running = None;
    let mut confirmed = None;
    let mut futures = None;

    // Phase A: wake and start.
    loop {
        rig.tick();
        trace(&rig);
        let t = rig.time_s();
        let e = &rig.ecu;
        if t_wires.is_none() && e.phase != Phase::Electrical {
            t_wires = Some(t);
        }
        if let Some(c0) = rig.crank_started_us {
            let since = t - c0 as f64 * 1.0e-6;
            if first_burn.is_none() && rig.engine.truth().counters.burns > 0 {
                first_burn = Some(since);
            }
            if running.is_none() && e.phase == Phase::Running {
                running = Some(since);
            }
        }
        if confirmed.is_none() && e.confirmed {
            confirmed = Some(t);
        }
        if futures.is_none() && e.mode == ControlMode::Futures {
            futures = Some(t);
        }
        if e.phase == Phase::Refused {
            break;
        }
        // Died and the person has turned the key three times: give up.
        if e.phase == Phase::Stopped && !rig.human.cranking && rig.crank_attempts >= 3 && rig.engine.rpm() < 20.0 {
            break;
        }
        if futures.map_or(false, |tf| t > tf + 6.0) || t > script.settle_cap_s {
            break;
        }
    }

    let mut idle = Stat::default();
    let mut idle_lam = Stat::default();
    let mut part_all = Stat::default();
    let mut part = [Stat::default(), Stat::default(), Stat::default()];
    let mut wot = [Stat::default(), Stat::default(), Stat::default(), Stat::default()];
    let alive = |rig: &Rig| rig.ecu.phase == Phase::Running;
    let span = |rig: &mut Rig, secs: f64, mut each: Option<&mut dyn FnMut(&Rig, f64)>, gear: bool, confirmed: &mut Option<f64>, futures: &mut Option<f64>| {
        let n = (secs / dt) as u64;
        for k in 0..n {
            load.apply(rig, gear);
            rig.tick();
            trace(rig);
            if confirmed.is_none() && rig.ecu.confirmed {
                *confirmed = Some(rig.time_s());
            }
            if futures.is_none() && rig.ecu.mode == ControlMode::Futures {
                *futures = Some(rig.time_s());
            }
            if k % 200 == 0 {
                if let Some(f) = each.as_deref_mut() {
                    f(rig, k as f64 * dt);
                }
            }
        }
    };

    // What the ECU was aiming for while idling (it chooses its own idle speed).
    let idle_goal = rig.ecu.idle_now as f64;
    if alive(&rig) {
        // Idle quality over five seconds.
        span(&mut rig, 5.0, Some(&mut |r: &Rig, _| {
            let t = r.engine.truth();
            idle.add(t.rpm);
            idle_lam.add(t.lambda_exh);
        }), false, &mut confirmed, &mut futures);
    }
    if script.drive && alive(&rig) {
        rig.human.pedal = 0.3;
        span(&mut rig, 8.0, Some(&mut |r: &Rig, at| {
            part_all.add(r.engine.truth().lambda_exh.min(2.0));
            if at > 5.0 {
                let t = r.engine.truth();
                part[0].add(t.torque_ind - t.torque_fric);
                part[1].add(t.rpm);
                part[2].add(t.lambda_exh);
            }
        }), true, &mut confirmed, &mut futures);
        rig.human.pedal = 1.0;
        span(&mut rig, 7.0, Some(&mut |r: &Rig, at| {
            if at > 4.5 {
                let t = r.engine.truth();
                wot[0].add(t.torque_ind - t.torque_fric);
                wot[1].add(t.rpm);
                wot[2].add(t.lambda_exh);
                wot[3].add(r.ecu.adv_sent as f64);
            }
        }), true, &mut confirmed, &mut futures);
        rig.human.pedal = 0.0;
        span(&mut rig, 6.0, None, true, &mut confirmed, &mut futures);
        span(&mut rig, 3.0, None, false, &mut confirmed, &mut futures);
    }

    let mut survived_loss = None;
    let v = judge(&rig);
    let t = rig.engine.truth();
    if script.lose_pressure && rig.ecu.phase == Phase::Running {
        if let Some(a) = (0..coldread_wire::N_AN).find(|&a| rig.engine.spec().an_src[a] == hidden_engine::AnSrc::Map) {
            let mut r = rig.clone();
            r.auto_key = false;
            r.human.pulled_an |= 1 << a;
            r.run(6.0);
            survived_loss = Some(r.ecu.phase == Phase::Running);
        }
    }
    let mut wires = [0u32; 3];
    for w in v.out.iter().chain(v.an.iter()).chain(v.din.iter()) {
        match w {
            Wire::Correct => wires[0] += 1,
            Wire::Wrong => wires[1] += 1,
            Wire::Unknown => wires[2] += 1,
        }
    }
    let c = t.counters;
    let st = rig.ecu.futures.stats;
    let m = rig.ecu.methods;
    let tr = rig.safety.trips;
    let worst = v.tdc_err.iter().fold(0.0f64, |a, b| if b.abs() > a.abs() { *b } else { a });
    RunResult {
        seed,
        label,
        n_cyl: n_true,
        start_c,
        shuffled,
        outcome: v.outcome,
        refusal: format!("{:?}", rig.ecu.refusal),
        what_is_wrong: v.what_is_wrong.clone(),
        t_wires,
        crank_to_first_burn: first_burn,
        crank_to_running: running,
        crank_attempts: rig.crank_attempts,
        key_to_confirmed: confirmed,
        key_to_futures: futures,
        tdc_worst: worst,
        tdc_sigma: v.tdc_sigma,
        tdc_within: v.tdc_within_claim,
        wires,
        idle_target: idle_goal,
        idle_rpm: idle.mean(),
        idle_rpm_sd: idle.sd(),
        idle_lambda: idle_lam.mean(),
        part_torque: part[0].mean(),
        part_rpm: part[1].mean(),
        part_lambda: part[2].mean(),
        part_lambda_sd: part_all.sd(),
        wot_torque: wot[0].mean(),
        wot_rpm: wot[1].mean(),
        wot_lambda: wot[2].mean(),
        wot_adv: wot[3].mean(),
        burns: c.burns,
        misfires: c.misfires,
        knock_events: c.knock_events,
        knock_heavy: c.knock_heavy,
        backfires: c.backfires,
        early_fires: c.early_fires,
        reversals: c.reversals,
        kickbacks: c.kickbacks,
        overrev_ticks: c.overrev_ticks,
        coil_over_ticks: c.coil_over_ticks,
        probe_sparks: c.probe_sparks,
        decisions: st.decisions,
        truncated: st.truncated,
        missed: st.fallbacks,
        max_cycles: st.max_cycles,
        budget: rig.ecu.futures.budget_cycles,
        model_rejects: rig.ecu.model_rejects,
        safety_cuts: tr.held_cuts + tr.coil_on_time + tr.injector_on_time + tr.rev_limit + tr.watchdog + tr.crank_lost + tr.overheat + tr.knock,
        methods: [m.crank_rhythm, m.cam, m.map_pulses, m.spark_gap, m.test_fire],
        symmetric_true,
        air_wot_ratio: if rig.ecu.model.air.updates > 0 { rig.ecu.model.air_wot(3.0) as f64 / full_cyl_mg } else { f64::NAN },
        mbt_windows: rig.ecu.mbt_windows,
        mbt_dropped: rig.ecu.mbt_dropped,
        engine_s: rig.time_s(),
        survived_loss,
    }
}

fn opt(x: Option<f64>) -> String {
    x.map_or("null".into(), num)
}

pub fn outcome_name(o: Outcome) -> &'static str {
    match o {
        Outcome::Correct => "correct",
        Outcome::Wrong => "wrong",
        Outcome::Refused => "refused",
        Outcome::Unfinished => "unfinished",
    }
}

impl RunResult {
    pub fn json(&self) -> String {
        obj(&[
            ("seed", num(self.seed as f64)),
            ("label", esc(&self.label)),
            ("n_cyl", num(self.n_cyl as f64)),
            ("start_c", num(self.start_c)),
            ("shuffled", self.shuffled.to_string()),
            ("outcome", esc(outcome_name(self.outcome))),
            ("refusal", esc(&self.refusal)),
            ("what_is_wrong", arr(&self.what_is_wrong, |s| esc(s))),
            ("t_wires", opt(self.t_wires)),
            ("crank_to_first_burn", opt(self.crank_to_first_burn)),
            ("crank_to_running", opt(self.crank_to_running)),
            ("crank_attempts", num(self.crank_attempts as f64)),
            ("key_to_confirmed", opt(self.key_to_confirmed)),
            ("key_to_futures", opt(self.key_to_futures)),
            ("tdc_worst", num(self.tdc_worst)),
            ("tdc_sigma", num(self.tdc_sigma)),
            ("tdc_within", self.tdc_within.to_string()),
            ("wires_correct", num(self.wires[0] as f64)),
            ("wires_wrong", num(self.wires[1] as f64)),
            ("wires_unknown", num(self.wires[2] as f64)),
            ("idle_target", num(self.idle_target)),
            ("idle_rpm", num(self.idle_rpm)),
            ("idle_rpm_sd", num(self.idle_rpm_sd)),
            ("idle_lambda", num(self.idle_lambda)),
            ("part_torque", num(self.part_torque)),
            ("part_rpm", num(self.part_rpm)),
            ("part_lambda", num(self.part_lambda)),
            ("part_lambda_sd", num(self.part_lambda_sd)),
            ("wot_torque", num(self.wot_torque)),
            ("wot_rpm", num(self.wot_rpm)),
            ("wot_lambda", num(self.wot_lambda)),
            ("wot_adv", num(self.wot_adv)),
            ("burns", num(self.burns as f64)),
            ("misfires", num(self.misfires as f64)),
            ("knock_events", num(self.knock_events as f64)),
            ("knock_heavy", num(self.knock_heavy as f64)),
            ("backfires", num(self.backfires as f64)),
            ("early_fires", num(self.early_fires as f64)),
            ("reversals", num(self.reversals as f64)),
            ("kickbacks", num(self.kickbacks as f64)),
            ("overrev_ticks", num(self.overrev_ticks as f64)),
            ("coil_over_ticks", num(self.coil_over_ticks as f64)),
            ("probe_sparks", num(self.probe_sparks as f64)),
            ("decisions", num(self.decisions as f64)),
            ("truncated", num(self.truncated as f64)),
            ("missed", num(self.missed as f64)),
            ("max_cycles", num(self.max_cycles as f64)),
            ("budget", num(self.budget as f64)),
            ("model_rejects", num(self.model_rejects as f64)),
            ("safety_cuts", num(self.safety_cuts as f64)),
            ("m360_crank", self.methods[0].to_string()),
            ("m360_cam", self.methods[1].to_string()),
            ("m360_map", self.methods[2].to_string()),
            ("m360_spark", self.methods[3].to_string()),
            ("m360_fire", self.methods[4].to_string()),
            ("symmetric_true", self.symmetric_true.to_string()),
            ("air_wot_ratio", num(self.air_wot_ratio)),
            ("mbt_windows", num(self.mbt_windows as f64)),
            ("mbt_dropped", num(self.mbt_dropped as f64)),
            ("engine_s", num(self.engine_s)),
            ("survived_loss", self.survived_loss.map_or("null".into(), |s| num(s as u8 as f64))),
        ])
    }
}
