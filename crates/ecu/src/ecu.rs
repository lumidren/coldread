//! The ECU: wake-up order, then running.
//!
//! Wake-up never skips a step, and each step can refuse:
//!
//! 1. `Electrical`: feel the wires (`probe.rs`). Engine still.
//! 2. `Turning`: the starter turns the engine with no fuel and no spark. Learn the
//!    trigger wheel (`crank.rs`), then cylinder count and TDC (`rhythm.rs`). Find
//!    the manifold pressure pin by what it does.
//! 3. `Phasing`: the 360-degree problem. Every coil is fired in air at every TDC
//!    slot; the shortest spark marks that coil's compression stroke.
//! 4. `FirstFire`: one injector, a small pulse that grows, sparks held after TDC by
//!    more than the stated TDC uncertainty. The slot that answers is that injector's cylinder.
//! 5. `Starting` then `Running`: all cylinders fuelled; every remaining output is
//!    confirmed by disturbing it and watching which slot answers.
//! 6. Idle, then outward: the model fills in and the futures engine takes over.

use crate::blackbox::{Belief, BlackBox, Outcome as BbOutcome, Record};
use crate::crank::{Crank, CrankFault, CrankState, Tooth};
use crate::doctor::{Doctor, Firing};
use crate::futures::{Decision, Futures, Goal};
use crate::math::sq;
use crate::model::{mixture_torque, psi, Action, KnockBelief, Model, State};
use crate::probe::{AnClass, AnRole, Probe};
use crate::rhythm::{Found, Rhythm, RhythmError, MAX_CYL};
use crate::told::{pins, Told};
use coldread_wire::{hw, EcuIn, EcuOut, Micros, OutCmd, OutMode, NEVER, N_AN, N_DIN, N_OUT};
use libm::{expf, fabsf, logf, powf, sqrtf};

/// First spark is refused if three standard deviations of TDC uncertainty exceed this.
pub const FIRST_FIRE_MAX_3SIGMA: f32 = 16.0;
/// Coarse bins of the manifold pressure profile over 720 degrees.
const MAP_BINS: usize = 48;
const NONE: u8 = 255;
/// The wall-film correction may move a pulse no further than this from the plain one. The film
/// is a guess on an unknown engine, and a wrong guess must not be able to stall it.
const FILM_LO: f32 = 0.6;
const FILM_HI: f32 = 2.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Phase {
    Electrical,
    WaitCrank,
    Turning,
    Phasing,
    FirstFire,
    Starting,
    Running,
    /// Engine stopped after having run or turned. Waiting for the starter.
    Stopped,
    Refused,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Refusal {
    None,
    NoBenchLink,
    NoThrottle,
    NoInjector,
    NoCoil,
    LowZInjector,
    CountMismatch,
    WheelNoReference,
    WheelInconsistent,
    WheelTooCoarse,
    NoRhythm,
    TdcUncertain,
    NoMap,
    PhaseUnclear,
    NoFire,
}

impl Refusal {
    /// Why it stopped, in plain words.
    pub fn words(&self) -> &'static str {
        match self {
            Refusal::None => "",
            Refusal::NoBenchLink => "My outputs are locked. The bench-enable link is not fitted, so I will not drive anything.",
            Refusal::NoThrottle => "I moved the throttle motor and no input followed it. I need an electronic throttle with a position sensor to run an engine.",
            Refusal::NoInjector => "I found no injector on any output.",
            Refusal::NoCoil => "I found no ignition coil on any output. A coil with its own igniter looks like an open wire to me and I cannot drive it.",
            Refusal::LowZInjector => "An injector measures only a few ohms. That is not the injector I was supplied with, so the flow rate I was told is wrong for it and my driver would overheat it.",
            Refusal::CountMismatch => "The number of injectors, coils and compressions do not agree. I will not guess which cylinder has what.",
            Refusal::WheelNoReference => "The crank wheel has teeth but no gap. Nothing marks a position, so I cannot know where the crank is.",
            Refusal::WheelInconsistent => "The crank signal does not repeat from one turn to the next. I cannot learn this wheel.",
            Refusal::WheelTooCoarse => "There are too few teeth between one compression and the next to place top dead centre.",
            Refusal::NoRhythm => "I watched the crank while it turned and could not find a compression rhythm I trust.",
            Refusal::TdcUncertain => "I know top dead centre only roughly. A first spark could land before it and kick the engine backwards, so I will not fire.",
            Refusal::NoMap => "No input behaved like intake manifold pressure while the engine turned. I need that sensor to meter fuel.",
            Refusal::PhaseUnclear => "I fired each coil in air at every dead centre and could not tell which one is its compression stroke.",
            Refusal::NoFire => "I gave one cylinder fuel and spark, more each turn, and nothing burned. Check fuel pressure and the plugs.",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ControlMode {
    /// Plain feedback loops, used for the first seconds while the model is empty.
    Bootstrap,
    /// The futures engine on the learned model.
    Futures,
}

/// Switches that turn one ability off, so that its worth can be measured. All on in use.
/// None of them touches the safety core.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Features {
    /// Plan with the futures engine. Off: plain feedback loops for good.
    pub futures: bool,
    /// Let the internal engine stand in for a lost pressure sensor.
    pub stand_in: bool,
    /// Read the starter from battery sag when looking for top dead centre.
    pub battery_sag: bool,
    /// Account for fuel on the port wall.
    pub wall_film: bool,
    /// Look for best-torque timing by dithering the spark.
    pub spark_search: bool,
    /// Keep a belief about knock and stay under it. Off: only react after the fact.
    pub knock_belief: bool,
}

impl Features {
    pub const ALL: Features = Features { futures: true, stand_in: true, battery_sag: true, wall_film: true, spark_search: true, knock_belief: true };
}

/// Why a running engine was stopped.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum StopReason {
    None,
    /// It slowed down and died.
    Stalled,
    /// The crank signal vanished at speed. There is no trustworthy substitute, so: engine off.
    CrankLost,
    /// Manifold pressure vanished before the internal engine knew enough to stand in for it.
    PressureUntaught,
}

/// Sensors that have gone quiet, and what is standing in for them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Lost {
    /// Manifold pressure: the internal engine's own pressure is used.
    pub pressure: bool,
    /// Every throttle position track: the motor is let go and the spring holds a known rest position.
    pub throttle: bool,
    /// Mixture: the last trim is kept.
    pub mixture: bool,
    /// Every knock sensor: spark is held back and quiet is no longer taken as proof of safety.
    pub knock: bool,
    /// The hottest thermistor: a running engine is taken to be as hot as it last was.
    pub temperature: bool,
}

/// How the 360-degree problem could be settled on this engine, method by method.
#[derive(Clone, Copy, Debug, Default)]
pub struct Methods360 {
    /// The compression rhythm itself differs between the two turns.
    pub crank_rhythm: bool,
    /// A digital input pulses once per cycle at a steady angle.
    pub cam: bool,
    /// Manifold pressure pulses differ between the two turns.
    pub map_pulses: bool,
    /// Spark duration in air singled out a compression stroke for every coil.
    pub spark_gap: bool,
    /// A fuelled test firing answered in the expected slot.
    pub test_fire: bool,
    /// Margin of the spark-gap decision: second-shortest over shortest spark, worst coil.
    pub spark_ratio: f32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Probe2 {
    Idle,
    Settle,
    Cut,
    Recover,
}

#[derive(Clone)]
pub struct Ecu {
    pub told: Told,
    pub features: Features,
    pub phase: Phase,
    pub refusal: Refusal,
    pub mode: ControlMode,
    pub crank: Crank,
    pub rhythm: Rhythm,
    pub probe: Probe,
    pub found: Option<Found>,
    pub model: Model,
    pub futures: Futures,
    pub blackbox: BlackBox,
    pub methods: Methods360,
    now: Micros,
    ticks: u64,
    // Analogue.
    pub an_f: [f32; N_AN],
    an_s: [f32; N_AN],
    pub vb_f: f32,
    v_sum: f32,
    v_n: f32,
    map_sum: f32,
    map_n: f32,
    vb_rest: f32,
    crank_sum: [f32; N_AN],
    crank_min: [f32; N_AN],
    crank_max: [f32; N_AN],
    crank_n: f32,
    crank_vb: f32,
    crank_vb_min: f32,
    crank_vb_max: f32,
    // Roles.
    pub map_pin: u8,
    pub tps_pin: [u8; 2],
    /// Milliseconds for which the two throttle tracks have disagreed.
    tps_apart: u16,
    pub pedal_pin: [u8; 4],
    ped_span: [f32; 4],
    ped_ratio: f32,
    pub temp_pin: [u8; 2],
    pub cam_din: u8,
    pub role_conf_map: f32,
    cam_edges: [u16; N_DIN],
    cam_sx: [f32; N_DIN],
    cam_sy: [f32; N_DIN],
    cam_cycle0: u64,
    // Frame.
    pub n_cyl: usize,
    /// Firing TDC of each slot, in slots from the start of the ECU's 720-degree frame.
    pub slot_x: [f64; MAX_CYL],
    pub cyc_len: f64,
    pub sigma_tdc: f32,
    pub symmetric: bool,
    rhythm_tries: u16,
    rhythm_last_cycles: u16,
    ev_cycle: u64,
    ev_slot: usize,
    e_prev: f32,
    have_prev: bool,
    pub ev_count: u64,
    e_mean: f32,
    pub w_last: [f32; MAX_CYL],
    w_avg: [f32; MAX_CYL],
    w_base: [f32; MAX_CYL],
    w_base_sq: [f32; MAX_CYL],
    w_base_n: [f32; MAX_CYL],
    // Outputs.
    jobs: [OutCmd; N_OUT],
    armed_x: [f64; N_OUT],
    pub dwell_us: [f32; N_OUT],
    trip_seq: [u8; N_OUT],
    trip_at_arm: [u8; N_OUT],
    fly_seq: [u8; N_OUT],
    pub fly_avg: [f32; N_OUT],
    /// Output that drives the coil and the injector of each slot. 255 = not known yet.
    pub coil_of: [u8; MAX_CYL],
    pub inj_of: [u8; MAX_CYL],
    pub coil_conf: [f32; MAX_CYL],
    pub inj_conf: [f32; MAX_CYL],
    fire_cycle: [u64; MAX_CYL],
    inj_cycle: [u64; MAX_CYL],
    batch_cycle: u64,
    relays_on: bool,
    // Phasing.
    ph_sum: [[f32; MAX_CYL]; MAX_CYL],
    ph_n: [[f32; MAX_CYL]; MAX_CYL],
    ph_slot_of: [usize; MAX_CYL],
    ph_ev_cycle: u64,
    ph_ev_slot: usize,
    ph_cycles: u16,
    map_prof: [f32; MAP_BINS],
    map_prof_n: [f32; MAP_BINS],
    // First fire.
    ff_pw: f32,
    ff_cycles: u16,
    ff_hits: [u8; MAX_CYL],
    ff_hit_this_cycle: bool,
    pub late_deg: f32,
    // Running.
    pub pw_us: f32,
    /// Fuel per cylinder per volt of manifold pressure, mg/V. The one-number air model used until the real one has data.
    pub fuel_per_volt: f32,
    fpv_start: f32,
    ev_map: [f32; MAX_CYL],
    /// Manifold volts when each slot's intake closed, and that slot's next closing, in cycles.
    fill_v: [f32; MAX_CYL],
    fill_cycle: [u64; MAX_CYL],
    /// First fire: fuel on the port wall of the one fuelled cylinder, and the charge it was
    /// given when it first lit, mg.
    ff_film: f32,
    ff_charge: f32,
    ff_lit: f32,
    mix_t: Micros,
    pub adv_base: f32,
    pub adv_sent: f32,
    pub lam_target: f32,
    pub thr_target: f32,
    /// Throttle opening that steady idle has been needing.
    pub thr_idle: f32,
    pub thr_duty: f32,
    thr_int: f32,
    thr_prev: f32,
    pub thr_pos: f32,
    pub lam_meas: f32,
    pub wb_ok: bool,
    pub trim: f32,
    film: f32,
    run_events: u64,
    start_events: u32,
    lp_v: f32,
    lp_u: f32,
    lp_n: f32,
    steady: u16,
    cyc_sum: [f32; 3],
    cyc_lo: f32,
    cyc_hi: f32,
    cyc_k: u16,
    cyc_n: f32,
    map_cycle: f32,
    map_swing: f32,
    dither_sign: f32,
    dither_cnt: u16,
    mb_s: [f32; 6],
    mb_b: [f32; 3],
    mb_ww: f32,
    mb_n: f32,
    mb_a: f32,
    mb_ref: f32,
    mb_t0: Micros,
    /// Best-torque windows used, and windows dropped as saying nothing.
    pub mbt_windows: u32,
    pub mbt_dropped: u32,
    feat_x0: [f32; MAX_CYL],
    feat_adv: [f32; MAX_CYL],
    kn_peak: f32,
    kn_floor: f32,
    pub knock_retard: f32,
    pub knocks_heard: u32,
    pub fuel_cut: bool,
    inj_cut: u8,
    feat_x: [f32; MAX_CYL],
    feat_n: [f32; MAX_CYL],
    feat_k: [[f32; 4]; MAX_CYL],
    feat_seq: [u64; MAX_CYL],
    feat_ok: [bool; MAX_CYL],
    feat_pred: [f32; MAX_CYL],
    pub last_decision: Option<Decision>,
    pub last_goal_idle: bool,
    pub idle_rpm: f32,
    /// Added to the idle speed because the engine stumbled at the lower one.
    pub idle_raise: f32,
    /// The idle speed being aimed for right now.
    pub idle_now: f32,
    stumbles: u8,
    smooth_run: u32,
    v_prev_ev: f32,
    t_prev_ev: Micros,
    // Output confirmation by disturbance.
    conf_state: Probe2,
    conf_idx: usize,
    conf_cnt: u16,
    conf_ref: [f32; MAX_CYL],
    conf_acc: [f32; MAX_CYL],
    conf_n: f32,
    conf_min: [f32; MAX_CYL],
    conf_sd: f32,
    conf_x: f32,
    conf_nn: f32,
    conf_done: u32,
    pub confirmed: bool,
    // What one cylinder's fuel is worth and what friction costs, measured by the fuel-cut tests.
    tq_g: f32,
    tq_f: f32,
    tq_nn: f32,
    tq_k: f32,
    pub tq_ready: bool,
    x_lp: f32,
    // Means over a steady stretch, so that each stretch teaches the model once.
    win_n: f32,
    win_v: f32,
    win_nn: f32,
    win_u: f32,
    win_air: f32,
    win_air_n: f32,
    /// Times the futures engine was taken off duty because its model disagreed with the mixture sensor.
    pub model_rejects: u32,
    pub lost: Lost,
    pub doctor: Doctor,
    /// The air and throttle models as they were when the doctor began to watch.
    doc_air: [f32; 4],
    doc_thr: [f32; 3],
    doc_quiet: bool,
    kept_n: usize,
    pub stop_reason: StopReason,
    /// Manifold pressure as the internal engine sees it, sensor volts. Runs all the time.
    pub v_hat: f32,
    map_bad: u16,
    map_good: u16,
    kn_alive: Micros,
    kn_seen: bool,
    wb_seen: bool,
    hot_pin: u8,
    t_hot: f32,
    t_known: bool,
    /// What the hand-over to the futures engine is still waiting for, one bit per condition:
    /// air model taught, throttle model taught, torque weighed, gain positive, outputs confirmed,
    /// idling, steady, model agrees with the mixture sensor.
    pub ready_flags: u8,
    bad_trim: u16,
    cut_t: Micros,
    off_t: Micros,
}

fn ntc_celsius(r: f32) -> f32 {
    // The common automotive sender family: about 2.2 kOhm at 25 C. The real curve is not
    // identifiable without a reference temperature; see docs/identifiability.md.
    1.0 / (1.0 / 298.15 + logf((r / 2200.0).max(1.0e-3)) / 3500.0) - 273.15
}

impl Ecu {
    pub fn new(told: Told) -> Ecu {
        Ecu {
            told,
            features: Features::ALL,
            phase: Phase::Electrical,
            refusal: Refusal::None,
            mode: ControlMode::Bootstrap,
            crank: Crank::new(),
            rhythm: Rhythm::new(),
            probe: Probe::new(),
            found: None,
            model: Model::new(4, told.afr_stoich, 4.0),
            futures: Futures::new(Futures::budget_for(8, told.rev_ceiling)),
            blackbox: BlackBox::new(),
            methods: Methods360::default(),
            now: 0,
            ticks: 0,
            an_f: [0.0; N_AN],
            an_s: [0.0; N_AN],
            vb_f: 12.0,
            v_sum: 0.0,
            v_n: 0.0,
            map_sum: 0.0,
            map_n: 0.0,
            vb_rest: 12.6,
            crank_sum: [0.0; N_AN],
            crank_min: [9.0; N_AN],
            crank_max: [0.0; N_AN],
            crank_n: 0.0,
            crank_vb: 0.0,
            crank_vb_min: 99.0,
            crank_vb_max: 0.0,
            map_pin: NONE,
            tps_pin: [NONE; 2],
            tps_apart: 0,
            pedal_pin: [NONE; 4],
            ped_span: [0.0; 4],
            ped_ratio: 0.0,
            temp_pin: [NONE; 2],
            cam_din: NONE,
            role_conf_map: 0.0,
            cam_edges: [0; N_DIN],
            cam_sx: [0.0; N_DIN],
            cam_sy: [0.0; N_DIN],
            cam_cycle0: 0,
            n_cyl: 0,
            slot_x: [0.0; MAX_CYL],
            cyc_len: 0.0,
            sigma_tdc: 0.0,
            symmetric: false,
            rhythm_tries: 0,
            rhythm_last_cycles: 0,
            ev_cycle: 0,
            ev_slot: 0,
            e_prev: 0.0,
            have_prev: false,
            ev_count: 0,
            e_mean: 0.0,
            w_last: [0.0; MAX_CYL],
            w_avg: [0.0; MAX_CYL],
            w_base: [0.0; MAX_CYL],
            w_base_sq: [0.0; MAX_CYL],
            w_base_n: [0.0; MAX_CYL],
            jobs: [OutCmd::OFF; N_OUT],
            armed_x: [0.0; N_OUT],
            dwell_us: [3000.0; N_OUT],
            trip_seq: [0; N_OUT],
            trip_at_arm: [0; N_OUT],
            fly_seq: [0; N_OUT],
            fly_avg: [0.0; N_OUT],
            coil_of: [NONE; MAX_CYL],
            inj_of: [NONE; MAX_CYL],
            coil_conf: [0.0; MAX_CYL],
            inj_conf: [0.0; MAX_CYL],
            fire_cycle: [0; MAX_CYL],
            inj_cycle: [0; MAX_CYL],
            batch_cycle: 0,
            relays_on: false,
            ph_sum: [[0.0; MAX_CYL]; MAX_CYL],
            ph_n: [[0.0; MAX_CYL]; MAX_CYL],
            ph_slot_of: [0; MAX_CYL],
            ph_ev_cycle: 0,
            ph_ev_slot: 0,
            ph_cycles: 0,
            map_prof: [0.0; MAP_BINS],
            map_prof_n: [0.0; MAP_BINS],
            ff_pw: 0.0,
            ff_cycles: 0,
            ff_hits: [0; MAX_CYL],
            ff_hit_this_cycle: false,
            late_deg: 10.0,
            pw_us: 0.0,
            fuel_per_volt: 0.0,
            fpv_start: 0.0,
            ev_map: [0.0; MAX_CYL],
            fill_v: [0.0; MAX_CYL],
            fill_cycle: [0; MAX_CYL],
            ff_film: 0.0,
            ff_charge: 0.0,
            ff_lit: 0.0,
            mix_t: 0,
            adv_base: -10.0,
            adv_sent: -10.0,
            lam_target: 1.0,
            thr_target: 0.04,
            thr_idle: 0.0,
            thr_duty: 0.0,
            thr_int: 0.0,
            thr_prev: 0.0,
            thr_pos: 0.0,
            lam_meas: 1.0,
            wb_ok: false,
            trim: 1.0,
            film: 0.0,
            run_events: 0,
            start_events: 0,
            lp_v: 0.0,
            lp_u: 0.0,
            lp_n: 0.0,
            steady: 0,
            cyc_sum: [0.0; 3],
            cyc_lo: 9.0,
            cyc_hi: 0.0,
            cyc_k: 0,
            cyc_n: 0.0,
            map_cycle: 0.0,
            map_swing: 0.0,
            dither_sign: 1.0,
            dither_cnt: 0,
            mb_s: [0.0; 6],
            mb_b: [0.0; 3],
            mb_ww: 0.0,
            mb_n: 0.0,
            mb_a: 0.0,
            mb_ref: 0.0,
            mb_t0: 0,
            mbt_windows: 0,
            mbt_dropped: 0,
            feat_x0: [0.0; MAX_CYL],
            feat_adv: [0.0; MAX_CYL],
            kn_peak: 0.0,
            kn_floor: 0.05,
            knock_retard: 0.0,
            knocks_heard: 0,
            fuel_cut: false,
            inj_cut: NONE,
            feat_x: [0.0; MAX_CYL],
            feat_n: [0.0; MAX_CYL],
            feat_k: [[0.0; 4]; MAX_CYL],
            feat_seq: [u64::MAX; MAX_CYL],
            feat_ok: [false; MAX_CYL],
            feat_pred: [0.0; MAX_CYL],
            last_decision: None,
            last_goal_idle: true,
            idle_rpm: 900.0,
            idle_raise: 0.0,
            idle_now: 900.0,
            stumbles: 0,
            smooth_run: 0,
            v_prev_ev: 0.0,
            t_prev_ev: 0,
            conf_state: Probe2::Idle,
            conf_idx: 0,
            conf_cnt: 0,
            conf_ref: [0.0; MAX_CYL],
            conf_acc: [0.0; MAX_CYL],
            conf_n: 0.0,
            conf_min: [0.0; MAX_CYL],
            conf_sd: 0.0,
            conf_x: 0.0,
            conf_nn: 0.0,
            conf_done: 0,
            confirmed: false,
            tq_g: 0.0,
            tq_f: 0.0,
            tq_nn: 0.0,
            tq_k: 0.0,
            tq_ready: false,
            x_lp: 0.0,
            win_n: 0.0,
            win_v: 0.0,
            win_nn: 0.0,
            win_u: 0.0,
            win_air: 0.0,
            win_air_n: 0.0,
            model_rejects: 0,
            lost: Lost { pressure: false, throttle: false, mixture: false, knock: false, temperature: false },
            doctor: Doctor::new(0),
            doc_air: [0.0; 4],
            doc_thr: [0.0; 3],
            doc_quiet: false,
            kept_n: 0,
            stop_reason: StopReason::None,
            v_hat: 0.0,
            map_bad: 0,
            map_good: 0,
            kn_alive: 0,
            kn_seen: false,
            wb_seen: false,
            hot_pin: NONE,
            t_hot: 20.0,
            t_known: false,
            ready_flags: 0,
            bad_trim: 0,
            cut_t: 0,
            off_t: 0,
        }
    }

    pub fn rpm(&self) -> f32 {
        self.crank.rpm()
    }
    /// How each analogue pin moved against the battery during the last cranking, for diagnosis:
    /// (battery mean ratio, battery swing), then per pin (mean ratio, swing).
    pub fn cranking_ratios(&self) -> ((f32, f32), [(f32, f32); N_AN]) {
        let n = self.crank_n.max(1.0);
        let mut out = [(0.0, 0.0); N_AN];
        for a in 0..N_AN {
            let rest = self.probe.wiring.an[a].v_rest.max(1.0e-3);
            out[a] = (self.crank_sum[a] / n / rest, (self.crank_max[a] - self.crank_min[a]) / rest);
        }
        (((self.crank_vb / n) / self.vb_rest.max(1.0), (self.crank_vb_max - self.crank_vb_min) / self.vb_rest.max(1.0)), out)
    }
    /// Changes every tick. The safety core opens every output if it stops changing.
    pub fn heartbeat(&self) -> u32 {
        self.ticks as u32
    }
    pub fn wiring(&self) -> &crate::probe::Wiring {
        &self.probe.wiring
    }
    fn refuse(&mut self, why: Refusal) {
        self.phase = Phase::Refused;
        self.refusal = why;
        self.jobs = [OutCmd::OFF; N_OUT];
        self.relays_on = false;
    }
    /// Driver demand, 0 to 1, from whatever inputs behave like a pedal.
    ///
    /// Candidates are the potentiometer-like inputs that did not follow the throttle and do not
    /// follow the battery. The one that has moved most is the main track. Full travel is not
    /// knowable until the pedal has been floored once: until then 3.5 V of travel is assumed.
    /// A second track is checked against the main one through the ratio of their movements;
    /// if they stop agreeing, the lower demand wins.
    pub fn pedal(&self) -> f32 {
        let mut d = [0.0f32; 4];
        let mut alive = [false; 4];
        for (k, &p) in self.pedal_pin.iter().enumerate() {
            if p == NONE {
                continue;
            }
            let v = self.an_f[p as usize];
            if v < 0.08 || v > 4.92 {
                continue; // unplugged or shorted
            }
            d[k] = (v - self.probe.wiring.an[p as usize].lo).max(0.0);
            alive[k] = true;
        }
        let (main, other) = self.pedal_tracks();
        let span = self.ped_span[main].max(3.5);
        let from_main = (d[main] / span).clamp(0.0, 1.0);
        let from_other = if self.ped_ratio > 0.0 { (d[other] / (self.ped_ratio * span).max(0.3)).clamp(0.0, 1.0) } else { 0.0 };
        match (alive[main], other != main && alive[other] && self.ped_ratio > 0.0) {
            (true, true) => {
                if fabsf(d[other] - self.ped_ratio * d[main]) > 0.3 {
                    from_main.min(from_other)
                } else {
                    from_main
                }
            }
            (true, false) => from_main,
            (false, true) => from_other,
            (false, false) => 0.0,
        }
    }
    /// The track that has moved most, and the one that has moved second most.
    fn pedal_tracks(&self) -> (usize, usize) {
        let mut main = 0;
        for k in 1..4 {
            if self.ped_span[k] > self.ped_span[main] {
                main = k;
            }
        }
        let mut other = main;
        let mut best = 0.0;
        for k in 0..4 {
            if k != main && self.ped_span[k] > best {
                best = self.ped_span[k];
                other = k;
            }
        }
        (main, other)
    }
    fn pedal_learn(&mut self) {
        let mut d = [0.0f32; 4];
        for (k, &p) in self.pedal_pin.iter().enumerate() {
            if p != NONE {
                let v = self.an_s[p as usize];
                if v > 0.08 && v < 4.92 {
                    d[k] = (v - self.probe.wiring.an[p as usize].lo).max(0.0);
                    if d[k] > self.ped_span[k] {
                        self.ped_span[k] = d[k];
                    }
                }
            }
        }
        let (main, other) = self.pedal_tracks();
        // The ratio is learned only while both tracks hold still. A plug being pulled looks, for
        // a few milliseconds, like a track moving on its own.
        let still = |k: usize| {
            let p = self.pedal_pin[k];
            p != NONE && fabsf(self.an_f[p as usize] - self.an_s[p as usize]) < 0.03
        };
        if other != main && d[main] > 0.4 && d[other] > 0.05 && still(main) && still(other) {
            let r = d[other] / d[main];
            self.ped_ratio = if self.ped_ratio == 0.0 { r } else { self.ped_ratio + 0.01 * (r - self.ped_ratio) };
        }
    }
    /// Hottest and coldest thermistor reading, Celsius. None if no sender is connected.
    pub fn temps(&self) -> Option<(f32, f32)> {
        let mut hot: Option<f32> = None;
        let mut cold: Option<f32> = None;
        for &p in &self.temp_pin {
            if p == NONE {
                continue;
            }
            let v = self.an_s[p as usize];
            if !(0.03..=4.9).contains(&v) {
                continue;
            }
            let r = hw::PULLUP_OHM * v / (hw::VREF - v);
            let t = ntc_celsius(r);
            hot = Some(hot.map_or(t, |h| h.max(t)));
            cold = Some(cold.map_or(t, |c| c.min(t)));
        }
        match (hot, cold) {
            (Some(h), Some(c)) => Some((h, c)),
            _ => None,
        }
    }
    /// 0 when warm, 1 at 20 C and below. If no sender works, assume cold: it is the safe side for starting.
    fn coldness(&self) -> f32 {
        if self.t_known {
            ((70.0 - self.t_hot) / 50.0).clamp(0.0, 1.0)
        } else if self.run_events > 4000 {
            0.0
        } else {
            0.6
        }
    }
    /// Keep the engine temperature, every millisecond. The hotter of two senders is the engine.
    /// If that sender goes quiet while the engine runs, the last value stands: a running engine
    /// does not cool down. An engine also cannot cool faster than about 2 C per second, which
    /// keeps the few milliseconds in which a pulled plug reads "colder and colder" out of it.
    fn temperature_loop(&mut self) {
        let mut best = (f32::MIN, NONE);
        let mut hot_ok = false;
        for &p in &self.temp_pin {
            if p == NONE {
                continue;
            }
            let v = self.an_s[p as usize];
            if !(0.03..=4.9).contains(&v) {
                continue;
            }
            hot_ok |= p == self.hot_pin;
            let t = ntc_celsius(hw::PULLUP_OHM * v / (hw::VREF - v));
            if t > best.0 {
                best = (t, p);
            }
        }
        if best.1 == NONE || (self.hot_pin != NONE && !hot_ok) {
            self.lost.temperature = self.t_known;
            if self.phase != Phase::Running && best.1 != NONE {
                // Engine at rest: what is left is the best there is.
                self.t_hot = best.0;
                self.t_known = true;
            }
            return;
        }
        self.lost.temperature = false;
        self.hot_pin = best.1;
        self.t_hot = if self.t_known { best.0.max(self.t_hot - 0.002) } else { best.0 };
        self.t_known = true;
    }
    /// Correct the one-number air model from the mixture sensor, then wait.
    ///
    /// What the sensor reads now was injected several cycles ago: the charge has to be drawn in,
    /// burned, pushed out and carried down the pipe. Correcting on every firing would go on
    /// correcting an error that is already fixed, and run the engine lean until it dies. So: one
    /// step, sized by the reading, then nothing until the gas it changed has had time to arrive.
    fn mixture_step(&mut self, target: f32, rpm: f32) {
        if !self.wb_ok || self.fuel_cut {
            return;
        }
        let wait_s = 4.0 * 120.0 / rpm.max(200.0) + 0.25;
        if (self.now.saturating_sub(self.mix_t)) as f32 * 1.0e-6 < wait_s {
            return;
        }
        self.mix_t = self.now;
        let r = (self.lam_meas / target).clamp(0.6, 1.5);
        let far = fabsf(r - 1.0) > 0.12;
        self.fuel_per_volt *= powf(r, if far { 0.7 } else { 0.35 });
        if self.fpv_start > 0.0 {
            self.fuel_per_volt = self.fuel_per_volt.clamp(0.3 * self.fpv_start, 2.5 * self.fpv_start);
        }
    }
    /// Share of injected fuel that lands on the port wall. More when the engine is cold.
    fn film_x(&self) -> f32 {
        self.model.film_x * (1.0 + 0.5 * self.coldness())
    }
    /// How long that film takes to evaporate, seconds. Petrol dries off a cold port several
    /// times slower than off a warm one.
    fn film_tau(&self) -> f32 {
        self.model.film_tau * (1.0 + 2.0 * self.coldness())
    }
    /// Pulse width that puts `want` mg of fuel into the cylinder. Part of every pulse lands on
    /// the port wall, and part of what is already there evaporates into this charge.
    fn pulse_for(&self, want: f32, rpm: f32) -> f32 {
        let k_ev = 1.0 - expf(-(120.0 / rpm.max(100.0)) / self.film_tau());
        // Only once the model has the controls. During a start the film is a guess on top of a
        // guess, and measured on the development engines it made starts worse.
        if !self.features.wall_film || self.mode != ControlMode::Futures {
            return (self.dead_time_us() + want / self.told.inj_flow).clamp(self.dead_time_us() + 150.0, pins::INJ_MAX_ON_US as f32);
        }
        let inject = ((want - self.film * k_ev) / (1.0 - self.film_x())).clamp(FILM_LO * want, FILM_HI * want);
        (self.dead_time_us() + inject / self.told.inj_flow).clamp(self.dead_time_us() + 150.0, pins::INJ_MAX_ON_US as f32)
    }
    /// A name for the cylinder in this firing slot that survives a restart: the number of the coil
    /// that fires it.
    pub fn cyl_id(&self, slot: usize) -> usize {
        let w = &self.probe.wiring;
        let o = self.coil_of[slot];
        (0..w.n_coil as usize).find(|&ci| w.coil[ci] == o).unwrap_or(slot)
    }
    /// Tell the doctor about one firing.
    fn consult(&mut self, prev: usize, w: f32, n: f32, map_v: f32, u: f32, fuel_mg: f32, quiet: bool, wobble: bool) {
        self.doc_quiet = quiet && !wobble;
        if quiet && self.doctor.fresh() {
            self.doc_air = self.model.air.w;
            self.doc_thr = self.model.thr.w;
        }
        let x = Model::air_x(map_v, n);
        let mut air_then = 0.0;
        for i in 0..4 {
            air_then += self.doc_air[i] * x[i];
        }
        let thr_then = (self.doc_thr[0] + self.doc_thr[1] * u + self.doc_thr[2] * u * u) * psi(self.model.pressure_ratio(map_v, n));
        let an = &self.probe.wiring.an;
        let tracks = match self.tps_pin {
            [a, b] if a != NONE && b != NONE => an[a as usize].frac(self.an_f[a as usize]) - an[b as usize].frac(self.an_f[b as usize]),
            _ => f32::NAN,
        };
        self.doctor.on_firing(&Firing {
            slot: self.cyl_id(prev),
            last: prev + 1 == self.n_cyl,
            work: w,
            worth: self.model.tq.w[0] * self.feat_x0[prev],
            fuel_mg,
            air_implied: self.lam_meas * self.told.afr_stoich * fuel_mg,
            air_then,
            flow_then: air_then * self.n_cyl as f32 * n * (1000.0 / 120.0),
            throttle_then: thr_then,
            speed: n,
            tracks,
            quiet,
            wobble,
        });
    }
    /// Manifold pressure that filled the cylinders over the last cycle. With one to three
    /// cylinders the pressure swings far within each cycle, and what counts is its value when
    /// each cylinder's own intake closes; with more, the average is the same thing.
    fn map_mean(&self) -> f32 {
        let n = self.n_cyl.max(1);
        if n <= 3 && !self.lost.pressure && self.fill_v[..n].iter().all(|&v| v > 0.0) {
            return self.fill_v[..n].iter().sum::<f32>() / n as f32;
        }
        self.ev_map[..n].iter().sum::<f32>() / n as f32
    }
    fn dead_time_us(&self) -> f32 {
        550.0 + 70.0 * (14.0 - self.vb_f).clamp(-2.0, 6.0)
    }
    fn map_v(&self) -> f32 {
        if self.lost.pressure {
            self.v_hat
        } else if self.map_pin != NONE {
            self.an_f[self.map_pin as usize]
        } else {
            0.0
        }
    }

    // -----------------------------------------------------------------------
    // One tick
    // -----------------------------------------------------------------------

    pub fn step(&mut self, inp: &EcuIn) -> EcuOut {
        self.now = inp.t;
        self.ticks += 1;
        let first = self.ticks == 1;
        for a in 0..N_AN {
            if first {
                self.an_f[a] = inp.an_v[a];
                self.an_s[a] = inp.an_v[a];
            }
            self.an_f[a] += (inp.an_v[a] - self.an_f[a]) * 0.05;
            self.an_s[a] += (inp.an_v[a] - self.an_s[a]) * 0.002;
        }
        self.vb_f += (inp.vbatt - self.vb_f) * if first { 1.0 } else { 0.05 };
        self.v_sum += inp.vbatt;
        self.v_n += 1.0;
        if self.map_pin != NONE {
            // A live sensor never sits on either rail. An unplugged input is pulled to ground.
            let v = inp.an_v[self.map_pin as usize];
            if (0.05..4.95).contains(&v) {
                self.map_sum += v;
                self.map_n += 1.0;
                self.map_bad = 0;
                self.map_good = self.map_good.saturating_add(1);
                if self.map_good > 4_000 {
                    self.lost.pressure = false;
                }
            } else {
                self.map_good = 0;
                self.map_bad = self.map_bad.saturating_add(1);
                if self.map_bad > 20 {
                    self.lost.pressure = true;
                }
            }
        }
        let kn = inp.knock[0].max(inp.knock[1]);
        if kn > 0.005 {
            // Even a quiet engine makes some noise. Silence means no sensor.
            self.kn_alive = inp.t;
            self.kn_seen = true;
        }
        self.lost.knock = self.kn_seen && inp.t.saturating_sub(self.kn_alive) > 300_000;
        self.wb_seen |= inp.wb_ready;
        self.lost.mixture = self.wb_seen && !inp.wb_ready;
        self.kn_peak = self.kn_peak.max(kn);
        self.kn_floor += (kn - self.kn_floor) * 0.0005;
        self.wb_ok = inp.wb_ready;
        if inp.wb_ready {
            let l = inp.wb_v / hw::WB_V_PER_LAMBDA + hw::WB_LAMBDA_AT_0V;
            self.lam_meas += (l - self.lam_meas) * 0.02;
        }

        let mut out = EcuOut::SILENT;
        if self.phase == Phase::Electrical {
            if !inp.bench_link && self.ticks > 400 {
                self.refuse(Refusal::NoBenchLink);
                return out;
            }
            self.probe.step(inp, &mut out);
            if self.probe.done() {
                self.after_probe();
            }
            return out;
        }

        self.crank.tick(self.now);
        for k in 0..inp.n_crank as usize {
            if let Some(tooth) = self.crank.on_edge(inp.crank_edges[k]) {
                self.on_tooth(tooth);
            }
        }
        // Digital inputs: anything that pulses once per cycle at a steady angle is a cam sensor.
        if self.crank.synced() && self.cyc_len > 0.0 {
            for d in 0..N_DIN {
                if inp.din_rise[d] != NEVER {
                    let x = self.crank.pos_at(inp.din_rise[d]);
                    let a = (libm::fmod(x, self.cyc_len) / self.cyc_len) as f32 * core::f32::consts::TAU;
                    self.cam_edges[d] = self.cam_edges[d].saturating_add(1);
                    self.cam_sx[d] += libm::cosf(a);
                    self.cam_sy[d] += libm::sinf(a);
                }
            }
        }
        // Coil current and flyback captures.
        let w = &self.probe.wiring;
        for ci in 0..w.n_coil as usize {
            let o = w.coil[ci] as usize;
            if inp.out_trip_seq[o] != self.trip_seq[o] {
                self.trip_seq[o] = inp.out_trip_seq[o];
                let want = inp.out_trip_us[o] as f32 + 120.0;
                self.dwell_us[o] += 0.5 * (want - self.dwell_us[o]);
                self.dwell_us[o] = self.dwell_us[o].clamp(600.0, pins::COIL_MAX_ON_US as f32);
            }
            if inp.out_fly_seq[o] != self.fly_seq[o] {
                self.fly_seq[o] = inp.out_fly_seq[o];
                let fly = inp.out_fly_us[o] as f32;
                if self.phase == Phase::Phasing {
                    let s = self.ph_slot_of[ci];
                    self.ph_sum[ci][s] += fly;
                    self.ph_n[ci][s] += 1.0;
                } else {
                    self.fly_avg[o] += 0.05 * (fly - self.fly_avg[o]);
                    if self.doc_quiet {
                        self.doctor.on_spark(ci, fly);
                    }
                }
            }
        }

        match self.phase {
            Phase::WaitCrank | Phase::Stopped => {
                // Follow the resting battery, but not into the dip the starter makes before the
                // crank sensor has seen its first tooth.
                if fabsf(inp.vbatt - self.vb_rest) < 0.25 {
                    self.vb_rest += (inp.vbatt - self.vb_rest) * 0.001;
                }
                if self.crank.state != CrankState::Still {
                    self.begin_turning();
                }
            }
            Phase::Turning => self.turning_tick(),
            Phase::Phasing | Phase::FirstFire | Phase::Starting | Phase::Running => {
                if !self.crank.synced() {
                    // Lost crank signal with no trustworthy substitute means engine off.
                    let last_rpm = sqrtf(2.0 * self.e_mean.max(0.0)) * 9.549_297;
                    self.stop(if last_rpm > 500.0 { StopReason::CrankLost } else { StopReason::Stalled });
                }
            }
            _ => {}
        }

        if self.ticks % 20 == 0 {
            self.throttle_loop();
            self.pedal_learn();
            self.temperature_loop();
        }

        // Clear finished jobs, then hand the rest to the pins.
        for o in 0..N_OUT {
            if self.jobs[o].mode == OutMode::Drive && self.jobs[o].off_at != NEVER && self.now > self.jobs[o].off_at + 200 {
                // A coil that never reached its target current needs a longer dwell next time.
                if self.trip_at_arm[o] == self.trip_seq[o] && self.jobs[o].trip_ma > 0 {
                    self.dwell_us[o] = (self.dwell_us[o] * 1.12).min(pins::COIL_MAX_ON_US as f32);
                }
                self.jobs[o] = OutCmd::OFF;
            }
            out.out[o] = self.jobs[o];
        }
        if self.relays_on {
            for o in 0..N_OUT {
                if self.probe.wiring.relays & (1 << o) != 0 {
                    out.out[o] = OutCmd::drive(1, NEVER);
                }
            }
        }
        out.etb_duty = if self.phase == Phase::Refused { 0.0 } else { self.thr_duty };
        out.pullups = self.probe.wiring.pullups;
        out
    }

    fn after_probe(&mut self) {
        let w = &mut self.probe.wiring;
        if !w.etb.ok {
            return self.refuse(Refusal::NoThrottle);
        }
        if w.n_lowz > 0 {
            return self.refuse(Refusal::LowZInjector);
        }
        if w.n_inj == 0 {
            return self.refuse(Refusal::NoInjector);
        }
        if w.n_coil == 0 {
            return self.refuse(Refusal::NoCoil);
        }
        if w.n_inj != w.n_coil {
            return self.refuse(Refusal::CountMismatch);
        }
        self.tps_pin = w.etb.pins;
        let (mut np, mut nt) = (0, 0);
        for a in 0..N_AN {
            let p = &mut w.an[a];
            match p.class {
                AnClass::Pot if p.role == AnRole::Unknown => {
                    // Did not follow the throttle: a pedal track until shown otherwise.
                    p.role = AnRole::Pedal;
                    p.conf = 0.5;
                    p.lo = p.v_rest;
                    p.hi = p.v_rest + 3.0;
                    if np < 4 {
                        self.pedal_pin[np] = a as u8;
                        np += 1;
                    }
                }
                AnClass::Thermistor => {
                    if nt < 2 {
                        self.temp_pin[nt] = a as u8;
                        nt += 1;
                    }
                }
                _ => {}
            }
        }
        // A coil's dwell from its own resistance and inductance.
        for ci in 0..w.n_coil as usize {
            let o = w.coil[ci] as usize;
            let (r, l) = (w.out[o].r.max(0.05), w.out[o].l.max(1.0e-4));
            let x = pins::COIL_TARGET_A * r / 11.0;
            let t = if x < 0.95 { -(l / r) * logf(1.0 - x) } else { 0.006 };
            self.dwell_us[o] = (t * 1.0e6 + 250.0).clamp(1200.0, pins::COIL_MAX_ON_US as f32);
        }
        self.vb_rest = self.vb_f;
        // One of the relays is the fuel pump. The others are harmless to switch on.
        self.relays_on = true;
        self.thr_target = 0.04;
        self.phase = Phase::WaitCrank;
    }

    fn begin_turning(&mut self) {
        self.phase = Phase::Turning;
        self.relays_on = true;
        self.thr_target = 0.04;
        self.n_cyl = 0;
        self.found = None;
        self.rhythm_tries = 0;
        self.rhythm_last_cycles = 0;
        self.rhythm = Rhythm::new();
        self.rhythm.use_sag = self.features.battery_sag;
        self.crank_sum = [0.0; N_AN];
        self.crank_min = [9.0; N_AN];
        self.crank_max = [0.0; N_AN];
        self.crank_n = 0.0;
        self.crank_vb = 0.0;
        self.crank_vb_min = 99.0;
        self.crank_vb_max = 0.0;
        self.cam_edges = [0; N_DIN];
        self.cam_sx = [0.0; N_DIN];
        self.cam_sy = [0.0; N_DIN];
        self.have_prev = false;
        self.coil_of = [NONE; MAX_CYL];
        self.inj_of = [NONE; MAX_CYL];
        self.mode = ControlMode::Bootstrap;
        self.confirmed = false;
        self.conf_done = 0;
        self.tq_ready = false;
        self.tq_g = 0.0;
        self.tq_f = 0.0;
        self.tq_nn = 0.0;
        self.tq_k = 0.0;
        self.win_n = 0.0;
        self.conf_state = Probe2::Idle;
        self.fuel_cut = false;
        self.inj_cut = NONE;
        self.run_events = 0;
        self.start_events = 0;
        self.methods = Methods360::default();
    }

    fn stop(&mut self, why: StopReason) {
        self.stop_reason = why;
        self.mode = ControlMode::Bootstrap;
        self.last_decision = None;
        self.doc_quiet = false;
        self.jobs = [OutCmd::OFF; N_OUT];
        self.phase = Phase::Stopped;
        self.n_cyl = 0;
        self.thr_target = 0.04;
    }

    fn turning_tick(&mut self) {
        match self.crank.fault {
            CrankFault::NoReference => return self.refuse(Refusal::WheelNoReference),
            CrankFault::Inconsistent | CrankFault::TooFine => return self.refuse(Refusal::WheelInconsistent),
            CrankFault::None => {}
        }
        if self.crank.state == CrankState::Still {
            self.phase = Phase::Stopped;
            return;
        }
        if self.crank.synced() {
            for a in 0..N_AN {
                self.crank_sum[a] += self.an_f[a];
                self.crank_min[a] = self.crank_min[a].min(self.an_f[a]);
                self.crank_max[a] = self.crank_max[a].max(self.an_f[a]);
            }
            self.crank_vb += self.vb_f;
            self.crank_vb_min = self.crank_vb_min.min(self.vb_f);
            self.crank_vb_max = self.crank_vb_max.max(self.vb_f);
            self.crank_n += 1.0;
        }
        let cyc = self.rhythm.cycles;
        if cyc >= 3 && cyc != self.rhythm_last_cycles {
            self.rhythm_last_cycles = cyc;
            match self.rhythm.solve(3) {
                Ok(f) => {
                    if 3.0 * f.sigma_deg <= FIRST_FIRE_MAX_3SIGMA {
                        self.adopt(f);
                    } else if cyc >= 12 {
                        self.found = Some(f);
                        self.refuse(Refusal::TdcUncertain);
                    }
                }
                Err(RhythmError::NotReady) => {}
                Err(e) => {
                    self.rhythm_tries += 1;
                    if cyc >= 10 {
                        self.refuse(match e {
                            RhythmError::TooCoarse => Refusal::WheelTooCoarse,
                            _ => Refusal::NoRhythm,
                        });
                    }
                }
            }
        }
    }

    /// The compression rhythm has been read. Set up the engine frame and move on to the 360-degree problem.
    fn adopt(&mut self, f: Found) {
        let n = f.n as usize;
        let w = &self.probe.wiring;
        if n != w.n_coil as usize || n != w.n_inj as usize {
            self.found = Some(f);
            return self.refuse(Refusal::CountMismatch);
        }
        // Which input is manifold pressure? The powered sensor that fell when the engine began to breathe.
        let mut best = (0.0f32, NONE);
        let mut second = 0.0f32;
        let ratio_vb = (self.crank_vb / self.crank_n.max(1.0)) / self.vb_rest.max(1.0);
        // The battery ripples with every compression while the starter works. A pin whose mean and
        // whose ripple both keep the battery's proportions is a wire to the battery, not a sensor.
        let swing_vb = (self.crank_vb_max - self.crank_vb_min) / self.vb_rest.max(1.0);
        let mut follows_batt = [false; N_AN];
        for a in 0..N_AN {
            let pin = &self.probe.wiring.an[a];
            if pin.v_rest < 0.5 {
                continue;
            }
            let mean = self.crank_sum[a] / self.crank_n.max(1.0);
            let swing = (self.crank_max[a] - self.crank_min[a]) / pin.v_rest;
            follows_batt[a] = swing_vb > 0.01 && fabsf(mean / pin.v_rest - ratio_vb) < 0.02 && fabsf(swing - swing_vb) < 0.35 * swing_vb;
        }
        for a in 0..N_AN {
            let pin = &self.probe.wiring.an[a];
            if pin.role != AnRole::Unknown && pin.role != AnRole::Pedal {
                continue;
            }
            let mean = self.crank_sum[a] / self.crank_n.max(1.0);
            let drop = pin.v_rest - mean;
            let follows = follows_batt[a];
            if follows {
                continue;
            }
            if pin.class == AnClass::Active && drop > best.0 {
                second = best.0;
                best = (drop, a as u8);
            } else if pin.class == AnClass::Active && drop > second {
                second = drop;
            }
        }
        let wm = &mut self.probe.wiring;
        for a in 0..N_AN {
            let mean = self.crank_sum[a] / self.crank_n.max(1.0);
            let pin = &mut wm.an[a];
            let follows = follows_batt[a];
            if follows && matches!(pin.role, AnRole::Unknown | AnRole::Pedal) && matches!(pin.class, AnClass::Pot | AnClass::Active) {
                pin.role = AnRole::Battery;
                pin.conf = 0.9;
                for p in self.pedal_pin.iter_mut() {
                    if *p == a as u8 {
                        *p = NONE;
                    }
                }
            } else if pin.class == AnClass::Active && pin.role == AnRole::Unknown && mean - pin.v_rest > 0.15 {
                pin.role = AnRole::Rising;
                pin.conf = 0.8;
            }
        }
        if self.lost.pressure {
            // The wire that carried it is dead, and a start cannot be metered from a guess.
            self.found = Some(f);
            return self.refuse(Refusal::NoMap);
        }
        if self.map_pin != NONE && wm.an[self.map_pin as usize].role == AnRole::Map {
            // Already found on an earlier cranking in this key cycle. Wires do not move by themselves.
            best = (1.0, self.map_pin);
        } else if best.1 == NONE || best.0 < 0.12 {
            self.found = Some(f);
            return self.refuse(Refusal::NoMap);
        } else {
            self.role_conf_map = (1.0 - second / best.0).clamp(0.0, 1.0) * ((best.0 - 0.12) / 0.2).clamp(0.3, 1.0);
        }
        self.map_pin = best.1;
        {
            let pin = &mut wm.an[best.1 as usize];
            pin.role = AnRole::Map;
            pin.conf = self.role_conf_map;
        }
        let v_baro = wm.an[best.1 as usize].v_rest;

        let pitch = self.crank.pitch() as f64;
        self.n_cyl = n;
        self.cyc_len = 2.0 * self.crank.slots as f64;
        for s in 0..n {
            self.slot_x[s] = f.tdc[s] as f64 / pitch;
        }
        self.sigma_tdc = f.sigma_deg;
        self.symmetric = f.symmetric;
        self.methods.crank_rhythm = !f.symmetric;
        self.late_deg = (3.0 * f.sigma_deg + 2.0).max(8.0);
        self.found = Some(f);
        let cyc_now = (self.crank.abs_slot as f64 / self.cyc_len) as u64;
        self.ev_cycle = cyc_now + 1;
        self.ev_slot = 0;
        self.have_prev = false;
        self.ph_ev_cycle = cyc_now + 1;
        self.ph_ev_slot = 0;
        self.ph_cycles = 0;
        self.ph_sum = [[0.0; MAX_CYL]; MAX_CYL];
        self.ph_n = [[0.0; MAX_CYL]; MAX_CYL];
        self.w_base = [0.0; MAX_CYL];
        self.w_base_sq = [0.0; MAX_CYL];
        self.w_base_n = [0.0; MAX_CYL];
        self.map_prof = [0.0; MAP_BINS];
        self.map_prof_n = [0.0; MAP_BINS];
        self.cam_cycle0 = cyc_now;
        self.cam_edges = [0; N_DIN];
        self.cam_sx = [0.0; N_DIN];
        self.cam_sy = [0.0; N_DIN];
        // The same engine as last time: keep what was learned about it. The model still has to
        // agree with the mixture sensor again before it is given the controls.
        if self.kept_n == n && self.model.air.updates >= 4 {
            self.model.drag = 0.0;
            self.phase = Phase::Phasing;
            return;
        }
        self.kept_n = n;
        self.doctor = Doctor::new(n);
        self.model = Model::new(n, self.told.afr_stoich, v_baro);
        self.futures = Futures::new(Futures::budget_for(n, self.told.rev_ceiling));
        // Shapes the first guesses of the model from what COLDREAD was told: injectors are sized
        // to the engine, so their flow and the rev ceiling bound the air one cylinder can take.
        let air_cap = self.told.inj_flow * 1.0e6 * 0.8 * (120.0 / self.told.rev_ceiling) * self.told.afr_stoich * 0.85;
        let a_full = air_cap * n as f32 * self.told.rev_ceiling / 120.0 / 0.4;
        self.model.thr.set_prior([0.0, 0.15 * a_full, 0.85 * a_full], [sq(0.02 * a_full), sq(0.3 * a_full), sq(0.8 * a_full)]);
        // At idle only one pressure is ever seen, so slope and offset cannot be told apart there.
        // Physics breaks the tie: a pressure sensor reads near zero volts at zero pressure, so the
        // offset is kept small and the slope takes the correction.
        let k = air_cap / v_baro;
        self.model.air.set_prior([0.6 * k, 0.0, 0.0, 0.0], [sq(0.5 * k), sq(0.06 * k), sq(0.05 * air_cap), sq(0.03 * air_cap)]);
        self.model.kappa = v_baro / (n as f32 * air_cap);
        self.idle_rpm = (2400.0 / powf(n as f32, 0.7)).clamp(800.0, 1600.0);
        self.phase = Phase::Phasing;
    }

    // -----------------------------------------------------------------------
    // Teeth, events, arming
    // -----------------------------------------------------------------------

    fn on_tooth(&mut self, tooth: Tooth) {
        let vmean = self.v_sum / self.v_n.max(1.0);
        self.v_sum = 0.0;
        self.v_n = 0.0;
        if self.phase == Phase::Turning {
            if self.rhythm.cycles == 0 && self.rhythm_tries == 0 && self.rhythm_last_cycles == 0 {
                // First tooth after the wheel was learned.
                self.rhythm.reset(self.crank.slots);
                self.rhythm_last_cycles = 1;
            }
            self.rhythm.on_tooth(self.crank.abs_slot, tooth.span, tooth.omega, vmean);
        }
        if self.n_cyl == 0 {
            return;
        }
        if self.phase == Phase::Phasing && self.map_pin != NONE {
            let b = (libm::fmod(self.crank.abs_slot as f64, self.cyc_len) / self.cyc_len * MAP_BINS as f64) as usize;
            let b = b.min(MAP_BINS - 1);
            self.map_prof[b] += self.an_f[self.map_pin as usize];
            self.map_prof_n[b] += 1.0;
        }
        if self.n_cyl <= 3 && self.map_pin != NONE {
            // Intake valves close a little after bottom dead centre: about 560 degrees after firing.
            let pos = self.crank.abs_slot as f64;
            for s in 0..self.n_cyl {
                let x = self.slot_x[s] + 560.0 / self.crank.pitch() as f64;
                let c = ((pos - x) / self.cyc_len).max(0.0) as u64;
                if c != self.fill_cycle[s] {
                    self.fill_cycle[s] = c;
                    self.fill_v[s] = self.an_f[self.map_pin as usize];
                }
            }
        }
        self.events();
        self.arm();
    }

    fn events(&mut self) {
        for _ in 0..4 {
            let x = self.ev_cycle as f64 * self.cyc_len + self.slot_x[self.ev_slot];
            let pos = self.crank.abs_slot as f64;
            if pos > x + 0.75 * self.cyc_len {
                // Fell far behind (a resync): start again from here.
                self.ev_cycle = (pos / self.cyc_len) as u64 + 1;
                self.ev_slot = 0;
                self.have_prev = false;
                return;
            }
            // At speed, time the crank over a wider span around TDC: single tooth periods are too
            // short for the timer. While cranking the window stays one tooth wide.
            let half_deg = if self.phase == Phase::Running { (self.crank.rpm() / 300.0).clamp(0.0, 15.0) } else { 0.0 };
            let half = (half_deg / self.crank.pitch().max(1.0)) as f64;
            let Some(wm) = self.crank.omega_mean(x, half) else {
                return;
            };
            let e = 0.5 * wm * wm;
            self.on_event(e);
            self.ev_slot += 1;
            if self.ev_slot >= self.n_cyl {
                self.ev_slot = 0;
                self.ev_cycle += 1;
                self.on_cycle();
            }
        }
    }

    fn arm(&mut self) {
        if !self.crank.synced() {
            return;
        }
        let now = self.now as f64;
        let pos = self.crank.abs_slot as f64;
        let usps = self.crank.us_per_slot as f64;
        let pitch = self.crank.pitch() as f64;
        // Arm as late as possible: only what must start before the next tooth can arrive. While the
        // starter turns the engine its speed swings by a third inside one compression, so anything
        // scheduled further ahead would land at the wrong angle.
        let next_span = if self.crank.tooth + 1 >= self.crank.teeth { self.crank.missing as f64 + 1.0 } else { 1.0 };
        let look = (next_span + 0.3) * usps;
        let n = self.n_cyl;
        let trip = (pins::COIL_TARGET_A * 1000.0) as u16;

        // Refine the firing instant of coils already charging.
        let n_coil = self.probe.wiring.n_coil as usize;
        for ci in 0..n_coil {
            let o = self.probe.wiring.coil[ci] as usize;
            if self.jobs[o].mode == OutMode::Drive && (self.jobs[o].off_at as f64) > now + 150.0 {
                // Follow the angle, but never let that stretch or starve the coil: the dwell
                // stays within 85 % to 115 % of what was planned.
                let on = self.jobs[o].on_at as f64;
                let d = self.dwell_us[o] as f64;
                let t = self.crank.time_of(self.armed_x[o]).clamp(on + 0.85 * d, on + 1.15 * d);
                if t > now + 60.0 {
                    self.jobs[o].off_at = t as u64;
                }
            }
        }

        if self.phase == Phase::Phasing {
            // Every coil, at every dead-centre slot, in air.
            let x = self.ph_ev_cycle as f64 * self.cyc_len + self.slot_x[self.ph_ev_slot];
            let t_sp = self.crank.time_of(x);
            let mut longest = 0.0f32;
            for ci in 0..n_coil {
                longest = longest.max(self.dwell_us[self.probe.wiring.coil[ci] as usize]);
            }
            if t_sp - longest as f64 <= now + look {
                if t_sp > now + 300.0 {
                    for ci in 0..n_coil {
                        let o = self.probe.wiring.coil[ci] as usize;
                        if self.jobs[o].mode != OutMode::Off {
                            continue;
                        }
                        let on = (t_sp - self.dwell_us[o] as f64).max(now + 60.0);
                        self.jobs[o] = OutCmd { mode: OutMode::Drive, on_at: on as u64, off_at: t_sp as u64, trip_ma: trip, cut_on_trip: false };
                        self.armed_x[o] = x;
                        self.trip_at_arm[o] = self.trip_seq[o];
                        self.ph_slot_of[ci] = self.ph_ev_slot;
                    }
                }
                self.ph_ev_slot += 1;
                if self.ph_ev_slot >= n {
                    self.ph_ev_slot = 0;
                    self.ph_ev_cycle += 1;
                }
            }
            return;
        }
        if !matches!(self.phase, Phase::FirstFire | Phase::Starting | Phase::Running) {
            return;
        }

        // Sparks.
        for s in 0..n {
            let o = self.coil_of[s] as usize;
            if o >= N_OUT {
                continue;
            }
            let x_tdc = self.fire_cycle[s] as f64 * self.cyc_len + self.slot_x[s];
            let adv = self.adv_for(s);
            let x_sp = x_tdc - adv as f64 / pitch;
            let t_sp = self.crank.time_of(x_sp);
            // Only a spark whose own moment has gone by is given up. (A spark placed after TDC
            // is still ahead when TDC has passed.)
            if pos > x_sp + 0.25 {
                self.fire_cycle[s] += 1;
                continue;
            }
            let t_on = t_sp - self.dwell_us[o] as f64;
            if t_on <= now + look {
                if self.jobs[o].mode == OutMode::Off && t_sp > now + 200.0 {
                    self.jobs[o] = OutCmd { mode: OutMode::Drive, on_at: t_on.max(now + 60.0) as u64, off_at: t_sp as u64, trip_ma: trip, cut_on_trip: false };
                    self.armed_x[o] = x_sp;
                    self.trip_at_arm[o] = self.trip_seq[o];
                    self.note_firing(s, adv);
                }
                self.fire_cycle[s] += 1;
            }
        }

        // Fuel.
        let cyc_us = self.cyc_len * usps;
        let pw_cap = (pins::INJ_MAX_ON_US as f64).min(0.85 * cyc_us);
        let eoi = 300.0 / pitch;
        for s in 0..n {
            let o = self.inj_of[s] as usize;
            if o >= N_OUT {
                continue;
            }
            let x_eoi = self.inj_cycle[s] as f64 * self.cyc_len + self.slot_x[s] + eoi;
            if pos > x_eoi {
                self.inj_cycle[s] += 1;
                continue;
            }
            let dead = self.dead_time_us();
            let gain = self.doctor.fuel_gain(self.cyl_id(s));
            let pw = ((dead + (self.pw_us - dead) * gain) as f64).min(pw_cap);
            let t_on = self.crank.time_of(x_eoi) - pw;
            if t_on <= now + look {
                let cut = self.fuel_cut || self.inj_cut == o as u8 || self.phase == Phase::FirstFire && self.ff_done_for(s);
                if pw > 100.0 && !cut && self.jobs[o].mode == OutMode::Off {
                    let on = t_on.max(now + 60.0);
                    self.jobs[o] = OutCmd::drive(on as u64, (on + pw) as u64);
                }
                self.inj_cycle[s] += 1;
            }
        }
        // Injectors whose cylinder is not known yet all fire together, once per cycle.
        let x_b = self.batch_cycle as f64 * self.cyc_len + self.slot_x[0] + eoi;
        if pos > x_b {
            self.batch_cycle += 1;
        } else {
            let pw = (if self.phase == Phase::FirstFire { self.ff_pw } else { self.pw_us } as f64).min(pw_cap);
            let t_on = self.crank.time_of(x_b) - pw;
            if t_on <= now + look {
                let n_inj = self.probe.wiring.n_inj as usize;
                for ii in 0..n_inj {
                    let o = self.probe.wiring.inj[ii];
                    if self.inj_of[..n].contains(&o) {
                        continue;
                    }
                    // In first fire only one injector is given fuel.
                    if self.phase == Phase::FirstFire && ii != 0 {
                        continue;
                    }
                    let cut = self.fuel_cut || self.inj_cut == o;
                    if pw > 100.0 && !cut && self.jobs[o as usize].mode == OutMode::Off {
                        let on = t_on.max(now + 60.0);
                        self.jobs[o as usize] = OutCmd::drive(on as u64, (on + pw) as u64);
                    }
                }
                self.batch_cycle += 1;
            }
        }
    }

    fn ff_done_for(&self, _s: usize) -> bool {
        false
    }

    /// Spark advance for this slot's next firing, degrees before TDC.
    fn adv_for(&self, s: usize) -> f32 {
        match self.phase {
            Phase::FirstFire => -self.late_deg,
            _ => {
                let mut a = self.adv_sent;
                if self.conf_state == Probe2::Cut && self.conf_idx >= self.n_cyl && self.conf_idx - self.n_cyl == s {
                    // Coil check: hold this one slot's spark very late and see that this slot answers.
                    a = -18.0;
                }
                a
            }
        }
    }

    /// Remember what was asked of a firing, so that what comes back can teach the model.
    fn note_firing(&mut self, s: usize, adv: f32) {
        if self.phase != Phase::Running {
            self.feat_ok[s] = false;
            return;
        }
        let n = self.rpm() / 1000.0;
        let v = self.lp_v_now();
        let air = self.model.air_mg(v, n);
        let load = (air / self.model.air_wot(n)).clamp(0.0, 1.5);
        let adv_rel = adv - self.model.mbt_adv(n, load);
        let eta = (1.0 - self.model.k_spark * sq(adv_rel)).max(0.0);
        let fuelled = !self.fuel_cut;
        self.feat_x0[s] = if fuelled { air / self.told.afr_stoich * mixture_torque(self.lam_target) } else { 0.0 };
        self.feat_adv[s] = adv;
        self.feat_x[s] = self.feat_x0[s] * eta;
        self.feat_n[s] = n;
        self.feat_k[s] = KnockBelief::x(adv - Model::adv_ref(n, load), load, n);
        self.feat_ok[s] = true;
        self.feat_pred[s] = self.model.tq.w[0] * self.feat_x[s] - self.model.tq.w[1] - self.model.tq.w[2] * n - self.model.drag;
    }

    fn lp_v_now(&self) -> f32 {
        self.map_v()
    }

    // -----------------------------------------------------------------------
    // What each firing interval teaches
    // -----------------------------------------------------------------------

    fn on_event(&mut self, e: f32) {
        let n = self.n_cyl;
        let s = self.ev_slot;
        let prev = (s + n - 1) % n;
        let map_v = if self.map_n > 0.0 { self.map_sum / self.map_n } else { self.map_v() };
        self.map_sum = 0.0;
        self.map_n = 0.0;
        self.ev_map[s] = map_v;
        let kn = self.kn_peak;
        self.kn_peak = 0.0;
        self.e_mean += (e - self.e_mean) * if self.e_mean == 0.0 { 1.0 } else { 0.1 };
        if self.have_prev {
            let w = e - self.e_prev;
            self.w_last[prev] = w;
            match self.phase {
                Phase::Phasing => {
                    self.w_base[prev] += w;
                    self.w_base_sq[prev] += w * w;
                    self.w_base_n[prev] += 1.0;
                }
                Phase::FirstFire => self.first_fire_event(prev, w),
                Phase::Starting | Phase::Running => self.run_event(prev, w, e, map_v, kn),
                _ => {}
            }
        }
        self.e_prev = e;
        self.have_prev = true;
        self.ev_count += 1;
    }

    fn on_cycle(&mut self) {
        match self.phase {
            Phase::Phasing => {
                self.ph_cycles += 1;
                if self.ph_cycles >= 2 {
                    self.decide_phase();
                }
            }
            Phase::FirstFire => {
                self.ff_cycles += 1;
                let inj = (self.ff_pw - self.dead_time_us()).max(0.0) * self.told.inj_flow;
                let k_ev = 1.0 - expf(-(120.0 / self.rpm().max(100.0)) / self.film_tau());
                self.ff_charge = (1.0 - self.film_x()) * inj + self.ff_film * k_ev;
                self.ff_film += self.film_x() * inj - self.ff_film * k_ev;
                if self.ff_lit > 0.0 {
                    // It has lit once: feed what it burned, not what it took to light it.
                    let want = self.fuel_per_volt * self.map_mean();
                    let inject = ((want - self.ff_film * k_ev) / (1.0 - self.film_x())).clamp(0.4 * want, 2.0 * want);
                    self.ff_pw = self.dead_time_us() + inject / self.told.inj_flow;
                    if !self.ff_hit_this_cycle {
                        self.fuel_per_volt *= 1.1;
                    }
                } else if !self.ff_hit_this_cycle {
                    self.ff_pw *= 1.3;
                }
                self.ff_hit_this_cycle = false;
                if self.ff_cycles > 16 || self.ff_pw > 26_000.0 {
                    self.refuse(Refusal::NoFire);
                }
            }
            Phase::Starting | Phase::Running => {
                // Wall film bookkeeping, once per cycle.
                let t_cyc = 120.0 / self.rpm().max(100.0);
                let k_ev = 1.0 - expf(-t_cyc / self.film_tau());
                let inj = if self.fuel_cut { 0.0 } else { ((self.pw_us - self.dead_time_us()).max(0.0)) * self.told.inj_flow };
                self.film += self.film_x() * inj - self.film * k_ev;
                self.film = self.film.max(0.0);
            }
            _ => {}
        }
    }

    /// Step 3: which dead-centre slot is each coil's compression stroke?
    fn decide_phase(&mut self) {
        let n = self.n_cyl;
        let n_coil = self.probe.wiring.n_coil as usize;
        let mut slot_of = [NONE; MAX_CYL];
        let mut taken = [false; MAX_CYL];
        let mut worst_ratio = 0.0f32;
        let mut clear = true;
        for ci in 0..n_coil {
            let mut best = (f32::MAX, 0usize);
            let mut second = f32::MAX;
            for s in 0..n {
                if self.ph_n[ci][s] < 2.0 {
                    clear = false;
                    continue;
                }
                // No arc at all means the gap would not break down: the densest gas there is.
                let m = self.ph_sum[ci][s] / self.ph_n[ci][s];
                let m = if m < 120.0 { 0.0 } else { m };
                if m < best.0 {
                    second = best.0;
                    best = (m, s);
                } else if m < second {
                    second = m;
                }
            }
            let ratio = if second > 0.0 && second < f32::MAX { best.0 / second } else { 1.0 };
            worst_ratio = worst_ratio.max(ratio);
            if n > 1 && ratio > 0.85 {
                clear = false;
            }
            if taken[best.1] {
                clear = false;
            }
            taken[best.1] = true;
            slot_of[ci] = best.1 as u8;
            self.coil_conf[best.1] = if n > 1 { ((0.95 - ratio) / 0.25).clamp(0.0, 0.99) } else { 0.99 };
        }
        if !clear {
            if self.ph_cycles >= 8 {
                self.methods.spark_ratio = worst_ratio;
                self.refuse(Refusal::PhaseUnclear);
            }
            return;
        }
        for ci in 0..n_coil {
            self.coil_of[slot_of[ci] as usize] = self.probe.wiring.coil[ci];
        }
        self.methods.spark_gap = true;
        self.methods.spark_ratio = worst_ratio;
        if let Some(f) = self.found {
            let mut depth = [0.0f32; MAX_CYL];
            for ci in 0..n_coil {
                depth[ci] = f.depth[slot_of[ci] as usize];
            }
            self.doctor.on_crank(&depth, n);
        }

        // The other ways of telling the two turns apart, for the record.
        let cycles = (self.ev_cycle.saturating_sub(self.cam_cycle0)).max(1) as f32;
        for d in 0..N_DIN {
            let k = self.cam_edges[d] as f32;
            if k >= 2.0 && fabsf(k - cycles) <= 1.5 {
                let r = sqrtf(sq(self.cam_sx[d]) + sq(self.cam_sy[d])) / k;
                if r > 0.98 {
                    self.cam_din = d as u8;
                    self.methods.cam = true;
                }
            }
        }
        let mut prof = [0.0f32; MAP_BINS];
        let mut mean = 0.0f32;
        for b in 0..MAP_BINS {
            prof[b] = if self.map_prof_n[b] > 0.0 { self.map_prof[b] / self.map_prof_n[b] } else { 0.0 };
            mean += prof[b] / MAP_BINS as f32;
        }
        let (mut amp, mut asym) = (0.0f32, 0.0f32);
        for b in 0..MAP_BINS / 2 {
            amp += sq(prof[b] - mean) + sq(prof[b + MAP_BINS / 2] - mean);
            asym += sq(prof[b] - prof[b + MAP_BINS / 2]);
        }
        self.methods.map_pulses = amp > 1.0e-4 && asym > 0.3 * amp;

        // Baselines of the unfired engine, per slot.
        for s in 0..n {
            let k = self.w_base_n[s].max(1.0);
            let m = self.w_base[s] / k;
            let var = (self.w_base_sq[s] / k - m * m).max(0.0);
            self.w_base[s] = m;
            self.w_base_sq[s] = sqrtf(var);
        }
        let cyc_now = (self.crank.abs_slot as f64 / self.cyc_len) as u64;
        for s in 0..n {
            self.fire_cycle[s] = cyc_now + 1;
            self.inj_cycle[s] = cyc_now + 1;
        }
        self.batch_cycle = cyc_now + 1;
        // First pulse: a third of what a stoichiometric charge could need if the cylinder were as
        // large as the supplied injector allows. It grows from there.
        let air_cap = self.told.inj_flow * 1.0e6 * 0.8 * (120.0 / self.told.rev_ceiling) * self.told.afr_stoich * 0.85;
        let fill = (self.map_v() / self.model.v_baro).clamp(0.2, 1.0);
        let fuel_mg = 0.35 * air_cap * fill / self.told.afr_stoich;
        self.ff_pw = self.dead_time_us() + fuel_mg / self.told.inj_flow;
        self.ff_cycles = 0;
        self.ff_hits = [0; MAX_CYL];
        self.ff_hit_this_cycle = false;
        self.ff_film = 0.0;
        self.ff_charge = 0.0;
        self.ff_lit = 0.0;
        self.film = 0.0;
        self.phase = Phase::FirstFire;
    }

    /// Step 4: did the one fuelled cylinder answer, and in which slot?
    fn first_fire_event(&mut self, prev: usize, w: f32) {
        let gain = w - self.w_base[prev];
        if gain > (6.0 * self.w_base_sq[prev]).max(0.5 * self.e_mean.min(2000.0)) {
            self.ff_hits[prev] = self.ff_hits[prev].saturating_add(1);
            self.ff_hit_this_cycle = true;
            if self.ff_lit == 0.0 {
                // The charge grew every cycle until it lit. On the development engines the first
                // charge to light is, on average, a little lean of what the air needs. Fuel and
                // pressure are both taken from this very firing: from here on the engine speeds
                // up, the pressure falls, and a pulse sized for cranking would drown it.
                self.ff_lit = self.ff_charge.max(1.0e-4);
                self.fuel_per_volt = 1.15 * self.ff_lit / self.map_mean().max(0.3);
                self.fpv_start = self.fuel_per_volt;
            }
            if self.ff_hits[prev] >= 2 {
                let o = self.probe.wiring.inj[0];
                self.inj_of[prev] = o;
                self.inj_conf[prev] = 0.9;
                self.methods.test_fire = true;
                self.pw_us = self.pulse_for(self.fuel_per_volt * self.map_mean(), self.rpm());
                self.adv_base = -self.late_deg;
                self.adv_sent = self.adv_base;
                self.start_events = 0;
                self.phase = Phase::Starting;
            }
        }
    }

    // -----------------------------------------------------------------------
    // Running
    // -----------------------------------------------------------------------

    /// Manifold pressure for this firing. The internal engine's own pressure runs beside the
    /// sensor all the time and is pulled towards it while the sensor lives. When the sensor
    /// dies, the internal engine carries on alone from exactly where it was.
    fn manifold(&mut self, measured: f32, n: f32, u: f32) -> f32 {
        let dt = (self.now.saturating_sub(self.t_prev_ev)) as f32 * 1.0e-6;
        if self.model.thr.updates >= 3 && self.phase == Phase::Running && dt < 0.5 {
            let lo = self.model.v_zero(n).max(0.05);
            for _ in 0..6 {
                let pr = self.model.pressure_ratio(self.v_hat, n);
                let flow_in = self.model.thr_area(u) * psi(pr);
                let flow_out = self.model.air_mg(self.v_hat, n) * self.n_cyl as f32 * n * (1000.0 / 120.0);
                self.v_hat = (self.v_hat + self.model.kappa * (flow_in - flow_out) * dt / 6.0).clamp(lo, self.model.v_baro);
            }
        }
        if self.lost.pressure {
            self.v_hat
        } else {
            self.v_hat += 0.2 * (measured - self.v_hat);
            measured
        }
    }

    fn run_event(&mut self, prev: usize, w: f32, e: f32, map_v: f32, kn: f32) {
        let rpm = self.rpm();
        let n = rpm / 1000.0;
        let nc = self.n_cyl;
        self.w_avg[prev] += (w - self.w_avg[prev]) * 0.1;
        let pedal = self.pedal();
        let cold = self.coldness();
        let u = self.thr_pos;
        let idle_was = self.last_goal_idle;
        let taught = self.model.air.updates >= 4 && self.model.thr.updates >= 3 && self.features.stand_in;
        if self.lost.pressure && !(self.phase == Phase::Running && taught) {
            return self.stop(StopReason::PressureUntaught);
        }
        let map_v = self.manifold(map_v, n, u);

        if self.phase == Phase::Starting {
            self.start_events += 1;
            // Catch: bring timing up from after-TDC as the speed proves the engine is carrying itself.
            self.adv_base = ((rpm - 350.0) / 40.0).clamp(-self.late_deg, 8.0);
            self.adv_sent = self.adv_base;
            // The exhaust is still full of air from cranking, so the mixture reading is not
            // believed until every cylinder has been firing for a few cycles.
            if self.start_events as usize > 6 * nc {
                self.mixture_step(0.95, rpm);
            }
            if rpm > 550.0 {
                self.run_events += 1;
            } else {
                self.run_events = 0;
            }
            self.pw_us = self.pulse_for(self.fuel_per_volt * self.map_mean(), rpm);
            if self.run_events > 12 * nc as u64 {
                self.phase = Phase::Running;
                self.run_events = 0;
                self.lp_v = map_v;
                self.lp_u = u;
                self.lp_n = n;
                self.v_prev_ev = map_v;
                self.t_prev_ev = self.now;
            }
            return;
        }
        self.run_events += 1;

        // --- What just happened, for the firing in slot `prev` ---
        // The loudest sample of plain engine noise in one firing is under twice the mean. Above
        // two and a half times the mean, something rang.
        let thr = 2.5 * self.kn_floor + 0.03;
        let knocked = kn > thr && !self.fuel_cut;
        if knocked {
            self.knocks_heard += 1;
            self.knock_retard = (self.knock_retard + 3.0).min(15.0);
        } else {
            self.knock_retard = (self.knock_retard - 0.02).max(0.0);
        }
        if self.feat_ok[prev] && rpm > 450.0 {
            let x = self.feat_x[prev];
            let nn = self.feat_n[prev];
            // Quiet is only evidence if somebody is listening.
            if !self.lost.knock {
                self.model.knock.observe(&self.feat_k[prev], knocked);
            }
            let resid = w - (self.model.tq.w[0] * x - self.model.tq.w[1] - self.model.tq.w[2] * nn - self.model.drag);
            // What one cylinder's fuel is worth and what friction costs were weighed by the
            // fuel-cut tests, with nothing but the engine on the crank. They are not relearned
            // while running: work is seen as a change of speed, so it is scaled by whatever
            // inertia is attached, and with a gearbox and a car on the crank that scale is not
            // the engine's. Whatever the weighed model cannot explain is carried as an outside
            // load instead, and followed quickly.
            if self.tq_ready {
                let lim = 3.0 * self.model.tq.w[1].max(1.0);
                self.model.drag = (self.model.drag - 0.02 * resid).clamp(-lim, lim);
            }
            self.x_lp += 0.05 * (x - self.x_lp);
            if let Some(rec) = self.blackbox.get_mut(self.feat_seq[prev]) {
                rec.outcome = BbOutcome { known: true, work: w, work_pred: self.feat_pred[prev], knocked, lambda: self.lam_meas };
            }
            // Best-torque search: inside a window, regress each firing's work on its air and on
            // its air times its spark advance. Using each firing's own air and own advance keeps
            // the idle control's throttle and spark moves from being mistaken for the answer.
            // Only with the pedal down: at idle the speed loop moves spark and throttle together,
            // and their effects cannot be told apart from the dither's.
            if x > 0.0 && self.conf_state == Probe2::Idle && !self.last_goal_idle {
                let q = self.feat_x0[prev] * (self.feat_adv[prev] - self.mb_ref);
                self.mb_s[0] += q * q;
                self.mb_s[1] += q;
                self.mb_b[0] += q * w;
                self.mb_b[1] += w;
                self.mb_ww += w * w;
                self.mb_n += 1.0;
                self.mb_a += self.feat_adv[prev];
            }
        }

        // Steady or moving? Judged on whole-cycle means: on an engine with few cylinders or uneven
        // firing, pressure and speed swing inside every cycle while the engine is perfectly steady.
        self.lp_n += (n - self.lp_n) * 0.08;
        self.cyc_sum[0] += map_v;
        self.cyc_sum[1] += u;
        self.cyc_sum[2] += n;
        self.cyc_lo = self.cyc_lo.min(map_v);
        self.cyc_hi = self.cyc_hi.max(map_v);
        self.cyc_k += 1;
        if self.cyc_k as usize >= nc {
            let k = self.cyc_k as f32;
            let (v, uu, nn) = (self.cyc_sum[0] / k, self.cyc_sum[1] / k, self.cyc_sum[2] / k);
            let quiet = fabsf(v - self.lp_v) < 0.05 && fabsf(uu - self.lp_u) < 0.006 && fabsf(nn - self.cyc_n) < 0.03 * self.cyc_n.max(0.3);
            self.steady = if quiet { self.steady.saturating_add(1) } else { 0 };
            self.lp_v += (v - self.lp_v) * 0.3;
            self.lp_u += (uu - self.lp_u) * 0.3;
            self.cyc_n += (nn - self.cyc_n) * 0.3;
            self.map_cycle = v;
            self.map_swing = self.cyc_hi - self.cyc_lo;
            self.cyc_sum = [0.0; 3];
            self.cyc_lo = 9.0;
            self.cyc_hi = 0.0;
            self.cyc_k = 0;
        }
        let steady = self.steady >= 5;
        // Where the manifold pulses hard, fuel is metered on the cycle's mean pressure.
        let map_fuel = if self.map_swing > 0.1 && self.map_cycle > 0.0 { self.map_cycle } else { map_v };
        let map_plain = if nc <= 3 { self.map_mean() } else { map_fuel };

        // Manifold filling rate, from moments when it is moving.
        let dt = (self.now.saturating_sub(self.t_prev_ev)) as f32 * 1.0e-6;
        if dt > 0.0 && fabsf(map_v - self.v_prev_ev) > 0.04 && self.model.air.updates >= 3 && !self.lost.pressure && !self.lost.throttle {
            let pr = self.model.pressure_ratio(map_v, n);
            let flow_in = self.model.thr_area(u) * psi(pr);
            let flow_out = self.model.air_mg(map_v, n) * nc as f32 * n * (1000.0 / 120.0);
            let net = (flow_in - flow_out) * dt;
            if fabsf(net) > 1.0 {
                let k_obs = ((map_v - self.v_prev_ev) / net).clamp(0.0, 20.0 * self.model.kappa);
                self.model.kappa += 0.02 * (k_obs - self.model.kappa);
            }
        }
        self.v_prev_ev = map_v;
        self.t_prev_ev = self.now;

        let fuel_mg = ((self.pw_us - self.dead_time_us()).max(0.0)) * self.told.inj_flow;
        // Nothing is learned from a stand-in: it would only teach the model its own opinion.
        let honest = !self.lost.pressure && !self.lost.throttle;
        if steady && honest && !self.fuel_cut && self.conf_state == Probe2::Idle {
            self.win_n += 1.0;
            self.win_v += map_v;
            self.win_nn += n;
            self.win_u += u;
            if self.wb_ok && (0.7..1.4).contains(&self.lam_meas) && fuel_mg > 0.0 {
                self.win_air += self.lam_meas * self.told.afr_stoich * fuel_mg;
                self.win_air_n += 1.0;
            }
            if self.win_n as usize >= 8 * nc {
                // One lesson per steady stretch: the means, not every noisy firing.
                let (v, nn, uu) = (self.win_v / self.win_n, self.win_nn / self.win_n, self.win_u / self.win_n);
                if self.win_air_n > 0.5 * self.win_n {
                    let air_obs = self.win_air / self.win_air_n;
                    self.model.air.update(&Model::air_x(v, nn), air_obs, sq(0.03 * air_obs));
                }
                if self.model.air.updates >= 3 {
                    let pr = self.model.pressure_ratio(v, nn);
                    if pr < 0.92 {
                        let flow = self.model.air_mg(v, nn) * nc as f32 * nn * (1000.0 / 120.0);
                        let y = flow / psi(pr).max(0.05);
                        self.model.thr.update(&[1.0, uu, uu * uu], y, sq(0.05 * y));
                    }
                }
                self.win_n = 0.0;
                self.win_v = 0.0;
                self.win_nn = 0.0;
                self.win_u = 0.0;
                self.win_air = 0.0;
                self.win_air_n = 0.0;
            }
        } else if !steady {
            self.win_n = 0.0;
            self.win_v = 0.0;
            self.win_nn = 0.0;
            self.win_u = 0.0;
            self.win_air = 0.0;
            self.win_air_n = 0.0;
        }

        // Spark dither: one cycle a little early, the next a little late. A window of at least
        // eight cycles and one second is then solved for how work changes with advance.
        self.dither_cnt += 1;
        if self.dither_cnt as usize % nc == 0 {
            self.dither_sign = -self.dither_sign;
        }
        let window_s = (self.now.saturating_sub(self.mb_t0)) as f32 * 1.0e-6;
        if (self.dither_cnt as usize >= 8 * nc && window_s >= 1.0) || self.dither_cnt >= 600 {
            self.dither_cnt = 0;
            self.mb_t0 = self.now;
            let g = self.model.tq.w[0];
            let k = self.mb_n;
            let den = k * self.mb_s[0] - sq(self.mb_s[1]);
            if k as usize >= 6 * nc && self.tq_ready && g > 0.0 && den > 1.0e-6 {
                // Straight line: work = c + t1 * (air-limited fuel x advance). t1 over the weighed
                // worth of fuel is the relative torque change per degree. With extra inertia on the
                // crank the work looks smaller, so the slope is under-read, never over-read: the
                // sign is right and the step is cautious.
                let t1 = (k * self.mb_b[0] - self.mb_s[1] * self.mb_b[1]) / den;
                let c = (self.mb_b[1] - t1 * self.mb_s[1]) / k;
                let rss = (self.mb_ww - c * self.mb_b[1] - t1 * self.mb_b[0]).max(0.0);
                let s2 = rss / (k - 2.0).max(1.0);
                let var_t1 = s2 * k / den;
                let slope = t1 / g;
                let var_obs = var_t1 / sq(g) / sq(2.0 * self.model.k_spark) + 16.0;
                let a_mean = self.mb_a / k;
                let obs = (a_mean + slope / (2.0 * self.model.k_spark)).clamp(a_mean - 10.0, a_mean + 10.0);
                // A window that says little gets little weight; one that says nothing is dropped.
                if var_obs < 160.0 && self.features.spark_search {
                    let air = self.model.air_mg(map_v, n);
                    let load = (air / self.model.air_wot(n)).clamp(0.0, 1.5);
                    self.model.mbt.update(&[1.0, n, 1.0 - load], obs, var_obs);
                    self.mbt_windows += 1;
                } else {
                    self.mbt_dropped += 1;
                }
            }
            self.mb_s = [0.0; 6];
            self.mb_b = [0.0; 3];
            self.mb_ww = 0.0;
            self.mb_n = 0.0;
            self.mb_a = 0.0;
            self.mb_ref = self.adv_base;
        }

        // --- Limits that do not wait for a plan ---
        let ceiling = self.told.rev_ceiling;
        let deaf = if self.lost.knock { 6.0 } else { 0.0 };
        if rpm > ceiling - 150.0 {
            self.fuel_cut = true;
        } else if self.fuel_cut && rpm < ceiling - 400.0 && !(pedal < 0.02 && rpm > self.idle_rpm + 700.0) {
            self.fuel_cut = false;
        }
        // Overrun: pedal released well above idle, no fuel needed.
        if self.mode == ControlMode::Futures && pedal < 0.02 && rpm > self.idle_rpm + 900.0 {
            self.fuel_cut = true;
        } else if self.fuel_cut && rpm < self.idle_rpm + 350.0 {
            self.fuel_cut = false;
        }

        // The idle speed is chosen, not told (D10). A firing that does far less work than its
        // slot usually does is a stumble. Stumbles raise the idle speed; a long smooth stretch lowers it again.
        if idle_was && !self.fuel_cut && self.conf_state == Probe2::Idle && self.feat_ok[prev] {
            // Before friction has been weighed, the engine's own kinetic energy sets the scale:
            // a firing that takes a tenth of it away instead of adding is a stumble.
            let typical = if self.tq_ready { fabsf(self.model.tq.w[1]).max(1.0) } else { 0.17 * e };
            if w < self.w_avg[prev] - 0.6 * typical {
                self.stumbles += 1;
                self.smooth_run = 0;
                if self.stumbles >= 3 {
                    self.stumbles = 0;
                    self.idle_raise = (self.idle_raise + 60.0).min(500.0);
                }
            } else {
                self.smooth_run += 1;
                if self.smooth_run as usize > 400 * nc {
                    self.smooth_run = 0;
                    self.stumbles = 0;
                    self.idle_raise = (self.idle_raise - 20.0).max(0.0);
                }
            }
        }
        let idle_rpm = self.idle_rpm + 350.0 * cold + self.idle_raise;
        self.idle_now = idle_rpm;
        let idle = pedal < 0.03;
        self.last_goal_idle = idle;

        // --- Decide ---
        if self.mode == ControlMode::Bootstrap {
            // Plain loops until the model has something to stand on.
            let err = (idle_rpm - rpm) / idle_rpm;
            if idle {
                // Air is slow and spark is fast. The throttle creeps towards the idle speed; spark
                // does the quick work. Falling well under the target opens the throttle at once.
                let creep = if err > 0.25 { 0.0025 } else { 0.0005 * err.clamp(-1.0, 1.0) };
                self.thr_target = (self.thr_target + creep + 0.0015 * (self.lp_n - n)).clamp(0.004, 0.25);
            } else {
                self.thr_target = (0.02 + 0.9 * pedal).min(1.0);
            }
            if idle {
                self.adv_base = (10.0 + 30.0 * err.clamp(-0.5, 0.4)).clamp(-5.0, 22.0) - self.knock_retard;
                self.lam_target = 1.0 - 0.1 * cold;
            } else {
                // Driven before the model is ready: the reference timing, held well back, and a
                // rich mixture at full pedal. Crude, safe, and replaced as soon as the model stands.
                let load_guess = (map_v / self.model.v_baro).clamp(0.1, 1.0);
                self.adv_base = (Model::adv_ref(n, load_guess) - 10.0).clamp(0.0, 35.0) - self.knock_retard;
                self.lam_target = if pedal > 0.9 { 0.9 } else { 1.0 - 0.1 * cold };
            }
            self.adv_base -= deaf;
            self.adv_sent = self.adv_base;
            self.mixture_step(self.lam_target, rpm);
            self.pw_us = self.pulse_for(self.fuel_per_volt * map_plain, rpm);
            // The futures engine takes over only when its model has been taught at this point, the
            // fuel-cut tests have put numbers on torque and friction, and the model's air agrees
            // with what the mixture sensor implies right now.
            let air = self.model.air_mg(map_fuel, n).max(1.0e-3);
            let implied = fuel_mg * self.told.afr_stoich * if self.wb_ok { self.lam_meas } else { self.lam_target };
            let agrees = fabsf(air / implied.max(1.0e-3) - 1.0) < 0.12;
            let ready = self.model.air.updates >= 4 && self.model.thr.updates >= 3 && self.tq_ready && self.model.tq.w[0] > 0.0;
            self.ready_flags = (self.model.air.updates >= 4) as u8
                | ((self.model.thr.updates >= 3) as u8) << 1
                | (self.tq_ready as u8) << 2
                | ((self.model.tq.w[0] > 0.0) as u8) << 3
                | (self.confirmed as u8) << 4
                | (idle as u8) << 5
                | (steady as u8) << 6
                | (agrees as u8) << 7;
            if ready && self.features.futures && self.confirmed && idle && steady && agrees {
                self.mode = ControlMode::Futures;
                self.off_t = self.now;
                self.trim = (implied / air).clamp(0.8, 1.25);
                self.bad_trim = 0;
                self.futures.last_safe = Action { throttle: self.thr_target, adv: self.adv_base, lambda: self.lam_target };
            }
        } else {
            let air_wot = self.model.air_wot(n);
            let air_now = self.model.air_mg(map_fuel, n);
            let load = (air_now / air_wot).clamp(0.0, 1.5);
            let mbt = self.model.mbt_adv(n, load);
            let knock_cap = if self.features.knock_belief { Model::adv_ref(n, load) + self.model.knock.limit(load, n, -2.05) } else { 60.0 };
            let goal = Goal {
                idle,
                e_target: 0.5 * sq(idle_rpm * 0.104_719_76),
                air_target: (0.12 + 0.88 * pedal) * air_wot,
                // A floored pedal asks for all the torque there is, and petrol makes its best torque
                // about a tenth rich of stoichiometric. That is chemistry, not a property of this engine.
                lambda_base: if pedal > 0.9 { 0.9 } else { 1.0 - 0.08 * cold },
                lambda_options: 1,
                e_max: 0.5 * sq((ceiling - 100.0) * 0.104_719_76),
                p_knock_max: if self.features.knock_belief { 0.05 } else { 1.0 },
                adv_cap: (mbt + 2.0).min(knock_cap).min(55.0) - self.knock_retard - deaf,
                adv_floor: -10.0,
                reserve: 5.0,
                throttle_step: (0.06 * self.thr_target).max(0.0015),
                horizon: (2 * nc).clamp(4, 12) as u8,
            };
            let hold = Action { throttle: self.thr_target, adv: self.adv_base, lambda: self.lam_target };
            let s = State { e, v: map_v };
            let d = self.futures.plan(&self.model, &s, &hold, &goal);
            // No idle needs more than a third of the throttle. Past that the plan is not believed.
            // And whatever the model says, more pedal means more throttle than idle needs.
            self.thr_target = if pedal > 0.95 {
                1.0
            } else if idle {
                d.action.throttle.min(0.33)
            } else {
                d.action.throttle.max(self.thr_idle + 0.12 * pedal)
            };
            // The plan looks two cycles ahead. Air takes longer than that to pay off, so on its own
            // it would sit and watch the speed sag. Underneath it, the throttle leans slowly
            // towards the speed being asked for, and hard if the engine is about to die.
            if idle && !self.fuel_cut {
                let err = ((idle_rpm - rpm) / idle_rpm).clamp(-0.5, 0.5);
                let lean = if err > 0.25 { 0.0015 } else { 0.02 * self.thr_target.max(0.01) * err };
                self.thr_target = (self.thr_target + lean).clamp(0.0, 0.33);
            }
            if idle && steady && !self.fuel_cut {
                self.thr_idle += 0.02 * (self.thr_target - self.thr_idle);
            }
            // On the overrun, with fuel cut, do not slam the throttle shut: wait at the opening
            // that idle needs, so that there is air in the manifold when the fuel comes back.
            if idle && self.fuel_cut && self.thr_idle > 0.0 {
                self.thr_target = self.thr_idle;
            }
            if self.lost.throttle {
                self.thr_target = self.probe.wiring.etb.limp;
            }
            self.adv_base = d.action.adv;
            self.lam_target = d.action.lambda;
            self.adv_sent = (self.adv_base + 1.5 * self.dither_sign).clamp(goal.adv_floor, goal.adv_cap.max(goal.adv_floor));

            // Fuel from the model's air, trimmed slowly by the wideband if it is there.
            if self.fuel_cut {
                self.cut_t = self.now;
            }
            let believable = self.wb_ok && self.now.saturating_sub(self.cut_t) > 1_000_000;
            let r = self.lam_meas / self.lam_target;
            if believable {
                self.trim = (self.trim * (1.0 + 0.004 * (self.lam_meas - self.lam_target).clamp(-0.2, 0.2))).clamp(0.6, 1.6);
            }
            // A mixture that is plainly wrong for longer than exhaust takes to reach the sensor, or
            // a trim that has to work very hard, both mean the model's air is wrong here. Stand the
            // futures engine down at once, take the fuel the sensor implies, and go back to plain
            // loops until the model agrees with the sensor again.
            if !(believable && !(0.78..=1.3).contains(&r)) {
                self.off_t = self.now;
            }
            let wrong_s = self.now.saturating_sub(self.off_t) as f32 * 1.0e-6;
            self.bad_trim = if !(0.72..=1.38).contains(&self.trim) { self.bad_trim + 1 } else { 0 };
            if wrong_s > 4.0 * 120.0 / rpm.max(200.0) + 0.2 || self.bad_trim as usize > 12 * nc {
                self.mode = ControlMode::Bootstrap;
                self.model_rejects += 1;
                self.fuel_per_volt = fuel_mg * r.clamp(0.5, 1.8) / self.map_mean().max(0.2);
                self.fpv_start = self.fuel_per_volt;
                self.mix_t = self.now;
                self.bad_trim = 0;
            }
            let want = air_now / (self.told.afr_stoich * self.lam_target) * self.trim;
            self.pw_us = self.pulse_for(want, rpm);

            let seq = self.blackbox.push(Record {
                seq: 0,
                t_us: self.now,
                slot: self.ev_slot as u8,
                belief: Belief {
                    rpm,
                    map_v,
                    air_mg: air_now,
                    load,
                    mbt_adv: mbt,
                    knock_cap,
                    air_var: self.model.air.var(&Model::air_x(map_v, n)),
                    lambda_meas: if self.wb_ok { self.lam_meas } else { 0.0 },
                    throttle: u,
                    pedal,
                },
                decision: d,
                adv_sent: self.adv_sent,
                pw_us: self.pw_us,
                outcome: BbOutcome { known: false, work: 0.0, work_pred: 0.0, knocked: false, lambda: 0.0 },
            });
            // This decision is carried out by the firing two slots on.
            let target = (self.ev_slot + 1) % nc;
            self.feat_seq[target] = seq;
            self.last_decision = Some(d);
        }
        // The doctor compares like with like: warm, idling, steady, every sensor alive.
        let quiet = self.mode == ControlMode::Futures && self.confirmed && idle && idle_was && !self.fuel_cut && self.wb_ok && self.lost == Lost::default() && cold < 0.2;
        self.consult(prev, w, n, map_v, u, fuel_mg, quiet, !steady || fabsf(rpm / idle_rpm - 1.0) > 0.06);

        self.confirm_step(prev, w);
    }

    /// Step 5: confirm every output's cylinder by disturbing it and watching which slot answers.
    /// Injectors are cut for a few cycles; coils are held very late for a few cycles.
    fn confirm_step(&mut self, prev: usize, w: f32) {
        let n = self.n_cyl;
        if self.confirmed {
            return;
        }
        let total = 2 * n; // n injector tests, then n coil tests
        match self.conf_state {
            Probe2::Idle => {
                if self.run_events > 30 * n as u64 && self.pedal() < 0.03 && !self.fuel_cut {
                    self.conf_idx = 0;
                    self.next_conf();
                }
            }
            Probe2::Settle => {
                self.conf_cnt += 1;
                self.conf_ref[prev] += w;
                self.conf_sd += w * w;
                if self.conf_cnt as usize >= 3 * n {
                    let mut m2 = 0.0;
                    for s in 0..n {
                        self.conf_ref[s] /= 3.0;
                        m2 += sq(self.conf_ref[s]) / n as f32;
                    }
                    // Scatter of a firing's work about its slot mean, over the settle cycles.
                    self.conf_sd = sqrtf((self.conf_sd / (3 * n) as f32 - m2).max(0.0));
                    self.conf_min = [f32::MAX; MAX_CYL];
                    let lam = if self.wb_ok { self.lam_meas } else { self.lam_target };
                    let fuel = ((self.pw_us - self.dead_time_us()).max(0.0)) * self.told.inj_flow;
                    self.conf_x = fuel * lam * mixture_torque(lam);
                    self.conf_nn = self.rpm() / 1000.0;
                    self.conf_cnt = 0;
                    self.conf_acc = [0.0; MAX_CYL];
                    self.conf_n = 0.0;
                    self.conf_state = Probe2::Cut;
                    if self.conf_idx < n {
                        self.inj_cut = self.probe.wiring.inj[self.conf_idx];
                    }
                }
            }
            Probe2::Cut => {
                self.conf_cnt += 1;
                self.conf_acc[prev] += w;
                self.conf_min[prev] = self.conf_min[prev].min(w);
                if self.conf_cnt as usize % n == 0 {
                    self.conf_n += 1.0;
                    // Has one slot clearly lost its work?
                    let mut worst = (0.0f32, 0usize);
                    let mut next_worst = 0.0f32;
                    let mut typical = 0.0f32;
                    for s in 0..n {
                        let drop = self.conf_ref[s] - self.conf_acc[s] / self.conf_n;
                        typical += fabsf(self.conf_ref[s] - self.w_base[s]) / n as f32;
                        if drop > worst.0 {
                            next_worst = worst.0;
                            worst = (drop, s);
                        } else if drop > next_worst {
                            next_worst = drop;
                        }
                    }
                    let _ = typical;
                    let noise = 4.0 * self.conf_sd / sqrtf(self.conf_n.max(1.0)) + 5.0;
                    let clear = worst.0 > noise && (n == 1 || worst.0 > 2.0 * next_worst.max(0.0) + 1.0);
                    let cold_patience = 14 + (20.0 * self.coldness()) as u16;
                    if (clear && self.conf_n >= 2.0) || self.conf_n as u16 >= cold_patience {
                        if clear {
                            self.conf_done |= 1 << self.conf_idx;
                            if self.conf_idx < n {
                                // The same test weighs the engine: a firing's work with fuel, minus
                                // without, is what that fuel is worth; without, alone, is friction.
                                let cut = self.conf_min[worst.1];
                                if self.conf_x > 0.0 && cut < f32::MAX {
                                    self.tq_g += (self.conf_ref[worst.1] - cut) / self.conf_x;
                                    self.tq_f += -cut;
                                    self.tq_nn += self.conf_nn;
                                    self.tq_k += 1.0;
                                }
                                let o = self.probe.wiring.inj[self.conf_idx];
                                // Forget any other slot that claimed this injector.
                                for s in 0..n {
                                    if self.inj_of[s] == o && s != worst.1 {
                                        self.inj_of[s] = NONE;
                                    }
                                }
                                if self.inj_of[worst.1] == NONE || self.inj_of[worst.1] == o {
                                    self.inj_of[worst.1] = o;
                                    self.inj_conf[worst.1] = (1.0 - next_worst.max(0.0) / worst.0).clamp(0.5, 0.99);
                                }
                            } else {
                                let s = self.conf_idx - n;
                                if worst.1 == s {
                                    self.coil_conf[s] = self.coil_conf[s].max((1.0 - next_worst.max(0.0) / worst.0).clamp(0.5, 0.99));
                                } else {
                                    self.coil_conf[s] = 0.0;
                                }
                            }
                        }
                        self.inj_cut = NONE;
                        self.conf_cnt = 0;
                        self.conf_state = Probe2::Recover;
                    }
                }
            }
            Probe2::Recover => {
                self.conf_cnt += 1;
                if self.conf_cnt as usize >= 4 * n {
                    self.conf_idx += 1;
                    // Skip tests that already gave a clear answer in an earlier round.
                    while self.conf_idx < total && self.conf_done & (1 << self.conf_idx) != 0 {
                        self.conf_idx += 1;
                    }
                    if self.conf_idx >= total {
                        self.conf_state = Probe2::Idle;
                        self.confirmed = self.inj_of[..n].iter().all(|&o| o != NONE);
                        if self.confirmed && self.tq_k > 0.0 {
                            let g = self.tq_g / self.tq_k;
                            let f = self.tq_f / self.tq_k;
                            let nn = self.tq_nn / self.tq_k;
                            if g > 0.0 && f > 0.0 {
                                // Friction is taken to rise by a fifth per 1000 rpm until overrun shows otherwise.
                                let f0 = f / (1.0 + 0.2 * nn);
                                self.model.tq.set_prior([g, f0, 0.2 * f0], [sq(0.25 * g), sq(0.3 * f0), sq(0.2 * f0)]);
                                self.model.drag = 0.0;
                                self.tq_ready = true;
                            }
                        }
                        if !self.confirmed {
                            // Something did not answer. Go round again for the ones that did not.
                            self.conf_idx = 0;
                            while self.conf_idx < total && self.conf_done & (1 << self.conf_idx) != 0 {
                                self.conf_idx += 1;
                            }
                            if self.conf_idx >= total {
                                // Every test answered, yet an injector has no cylinder: two tests named the same slot.
                                self.conf_done = 0;
                                self.conf_idx = 0;
                            }
                            self.next_conf();
                        }
                    } else {
                        self.next_conf();
                    }
                }
            }
        }
    }

    fn next_conf(&mut self) {
        let n = self.n_cyl;
        // An engine with one cylinder has nothing to tell apart, so its coil test is skipped. Its
        // one fuel-cut test still runs: that is how torque and friction get their numbers.
        if n == 1 && self.conf_idx >= 1 {
            self.conf_idx = 2;
            self.conf_state = Probe2::Recover;
            self.conf_cnt = 0;
            return;
        }
        self.conf_cnt = 0;
        self.conf_ref = [0.0; MAX_CYL];
        self.conf_sd = 0.0;
        self.conf_state = Probe2::Settle;
    }

    // -----------------------------------------------------------------------
    // Throttle position loop, 1 kHz
    // -----------------------------------------------------------------------

    fn throttle_loop(&mut self) {
        let w = &self.probe.wiring;
        let etb = w.etb;
        if !etb.ok || matches!(self.phase, Phase::Refused) {
            self.thr_duty = 0.0;
            return;
        }
        // Use whichever track is alive.
        let mut pos = None;
        for &p in &self.tps_pin {
            if p == NONE {
                continue;
            }
            let v = self.an_f[p as usize];
            if v > 0.08 && v < 4.92 {
                pos = Some(w.an[p as usize].frac(v));
                break;
            }
        }
        // Two live tracks that disagree by more than a tenth of the travel cannot both be right,
        // and nothing says which one is. That is the same as having none.
        {
            let [a, b] = self.tps_pin;
            if a != NONE && b != NONE {
                let (va, vb) = (self.an_f[a as usize], self.an_f[b as usize]);
                let live = |v: f32| v > 0.08 && v < 4.92;
                let apart = live(va) && live(vb) && fabsf(w.an[a as usize].frac(va) - w.an[b as usize].frac(vb)) > 0.10;
                self.tps_apart = if apart { (self.tps_apart + 1).min(1000) } else { self.tps_apart.saturating_sub(1) };
                if self.tps_apart > 100 {
                    pos = None;
                }
            }
        }
        let lost = pos.is_none();
        let target = self.thr_target.clamp(0.0, 1.0);
        let pre = etb.hold0 + etb.hold1 * etb.limp;
        let ff = if target > etb.limp + 0.005 {
            etb.hold0 + etb.hold1 * target
        } else if target < etb.limp - 0.005 {
            -pre + etb.hold1 * (target - etb.limp)
        } else {
            0.0
        };
        match pos {
            Some(u) => {
                let vel = (u - self.thr_prev) * 1000.0;
                self.thr_prev = u;
                self.thr_pos = u;
                let err = target - u;
                // Integrate only close to the target. On a big move the integral would wind up and
                // then hold the plate against its stop long after it should have come off.
                self.thr_int = if fabsf(err) < 0.06 { (self.thr_int + 60.0 * err * 0.001).clamp(-0.4, 0.4) } else { self.thr_int * 0.97 };
                self.thr_duty = (ff + 6.0 * err + self.thr_int - 0.06 * vel).clamp(-1.0, 1.0);
            }
            None => {
                // No position sensor left. Let go: the spring holds the throttle at a rest position
                // that was measured during wake-up, so where it is stays known. Speed is then held
                // by spark and fuel alone, and the pedal cannot open it.
                self.thr_pos = etb.limp;
                self.thr_int = 0.0;
                self.thr_duty = 0.0;
            }
        }
        self.lost.throttle = lost;
    }
}
