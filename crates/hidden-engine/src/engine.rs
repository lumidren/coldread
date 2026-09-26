//! The hidden engine. Crank-angle resolved, filling and emptying, two-zone burn for
//! the end gas, Woschni heat loss, wall-film fuel, a flexible crank and real loads on
//! the output pins.
//!
//! The ECU model in `coldread-ecu` is written with different equations on purpose
//! (event-based, mean-value, closed-form burn). Nothing in this file is shared with it.

use crate::rng::Rng;
use crate::spec::*;
use coldread_wire::{hw, EcuIn, EcuOut, OutMode, MAX_CRANK_EDGES, NEVER, N_AN, N_DIN, N_KNOCK, N_OUT, TICK_US};
use std::f64::consts::PI;

const R: f64 = 287.0;
const DT: f64 = TICK_US as f64 * 1.0e-6;
const INJ_MECH_OPEN_US: u64 = 330;
const INJ_MECH_CLOSE_US: u64 = 450;

/// Four-part gas bookkeeping: fresh air, unburned fuel, burned gas that was air, burned gas that was fuel.
#[derive(Clone, Copy, Default, Debug)]
pub struct Gas {
    pub a: f64,
    pub f: f64,
    pub ba: f64,
    pub bf: f64,
}

impl Gas {
    pub fn total(&self) -> f64 {
        self.a + self.f + self.ba + self.bf
    }
    fn take(&mut self, dm: f64) -> Gas {
        let m = self.total();
        if m <= 0.0 || dm <= 0.0 {
            return Gas::default();
        }
        let k = (dm / m).min(1.0);
        let g = Gas { a: self.a * k, f: self.f * k, ba: self.ba * k, bf: self.bf * k };
        self.a -= g.a;
        self.f -= g.f;
        self.ba -= g.ba;
        self.bf -= g.bf;
        g
    }
    fn add(&mut self, g: &Gas) {
        self.a += g.a;
        self.f += g.f;
        self.ba += g.ba;
        self.bf += g.bf;
    }
    /// Air-to-fuel by origin, over stoichiometric. What a wideband sensor reads.
    fn lambda(&self, afr: f64) -> f64 {
        let fuel = self.f + self.bf;
        if fuel < 1e-12 {
            9.9
        } else {
            ((self.a + self.ba) / (afr * fuel)).min(9.9)
        }
    }
}

#[derive(Clone, Debug)]
struct Cyl {
    g: Gas,
    t: f64,
    p: f64,
    v: f64,
    buf: Gas,
    film: f64,
    pvap: f64,
    burning: bool,
    spark_theta: f64,
    burn_dur: f64,
    xb: f64,
    fuel_burn: f64,
    q_per_fuel: f64,
    p_spark: f64,
    t_spark: f64,
    knock_int: f64,
    knocked: bool,
    p_ivc: f64,
    v_ivc: f64,
    t_ivc: f64,
    ivc_set: bool,
    torque: f64,
    last_phi: f64,
    work: f64,
    pmax: f64,
    fired: bool,
    had_fuel: bool,
    /// Fuel sent through the injector's pulses since the last intake valve closing, kg.
    pulsed: f64,
    spark_atdc: f64,
    truth: CylTruth,
}

/// What really happened in one cylinder on its last complete cycle.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct CylTruth {
    /// Indicated work of the last cycle, J (pumping included).
    pub work: f64,
    pub pmax: f64,
    /// Trapped mixture at intake valve closing.
    pub lambda: f64,
    pub residual: f64,
    pub air_kg: f64,
    pub fired: bool,
    /// Knock amplitude of the last cycle, bar. 0 if none.
    pub knock_bar: f64,
    /// Spark angle of the last burn, degrees after firing TDC (negative is before).
    pub spark_atdc: f64,
    pub cycles: u64,
    pub misfires: u64,
}

#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Counters {
    /// Coil switch-offs with enough energy to arc.
    pub sparks: u64,
    pub burns: u64,
    /// Cycles that had fuel and a spark chance but did not burn.
    pub misfires: u64,
    pub knock_events: u64,
    /// Knock above 3 bar.
    pub knock_heavy: u64,
    /// Mixture lit with the intake valve open.
    pub backfires: u64,
    /// Mixture lit more than 60 degrees before top dead centre.
    pub early_fires: u64,
    /// The crank came to rest and was pushed backwards. A stalling engine rocks back against
    /// compression like this and it is harmless.
    pub reversals: u64,
    /// Pushed backwards by a charge burning before top dead centre. This is the dangerous one:
    /// it breaks starters and wrists.
    pub kickbacks: u64,
    /// Ticks above the rev ceiling.
    pub overrev_ticks: u64,
    /// Ticks with a coil held past saturation.
    pub coil_over_ticks: u64,
    /// Ticks above 125 C coolant.
    pub overheat_ticks: u64,
    /// A test pulse made a spark.
    pub probe_sparks: u64,
}

/// The state behind the pins. Only benches and the app's REVEAL may read it.
#[derive(Clone, Debug)]
pub struct Truth {
    pub t_us: u64,
    pub rpm: f64,
    /// Crank angle, 0..720.
    pub theta: f64,
    pub map_pa: f64,
    pub throttle: f64,
    pub coolant_k: f64,
    pub iat_k: f64,
    pub vbatt: f64,
    pub lambda_exh: f64,
    pub boost_pa: f64,
    /// Mean indicated torque over the last cycle of every cylinder, N m.
    pub torque_ind: f64,
    pub torque_fric: f64,
    pub fuel_kg: f64,
    /// Work delivered to the load, J.
    pub shaft_j: f64,
    pub cyl: [CylTruth; 8],
    pub counters: Counters,
    pub fuel_pressure: f64,
}

/// What the person at the bench is doing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Human {
    pub key_on: bool,
    pub cranking: bool,
    pub pedal: f64,
    pub brake: bool,
    /// Load on the flywheel, N m, and inertia added to it.
    pub load_torque: f64,
    pub load_inertia: f64,
    /// Plugs pulled out by hand.
    pub pulled_an: u16,
    pub pulled_din: u8,
    pub pulled_out: u32,
    pub pulled_wb: bool,
    pub pulled_knock: u8,
    pub pulled_crank: bool,
    pub bench_link: bool,
}

impl Default for Human {
    fn default() -> Self {
        Human {
            key_on: true,
            cranking: false,
            pedal: 0.0,
            brake: false,
            load_torque: 0.0,
            load_inertia: 0.0,
            pulled_an: 0,
            pulled_din: 0,
            pulled_out: 0,
            pulled_wb: false,
            pulled_knock: 0,
            pulled_crank: false,
            bench_link: true,
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct OutState {
    i: f64,
    on: bool,
    cut: bool,
    tripped: bool,
    on_since: u64,
    window: u64,
    trip_us: u16,
    trip_seq: u8,
    fly_us: u16,
    fly_seq: u8,
    inj_open_at: u64,
    inj_close_at: u64,
    relay_closed: bool,
    dv: f64,
}

impl OutState {
    const NEW: OutState = OutState {
        i: 0.0,
        on: false,
        cut: false,
        tripped: false,
        on_since: 0,
        window: NEVER,
        trip_us: 0,
        trip_seq: 0,
        fly_us: 0,
        fly_seq: 0,
        inj_open_at: NEVER,
        inj_close_at: NEVER,
        relay_closed: false,
        dv: 0.0,
    };
}

#[derive(Clone)]
pub struct Engine {
    spec: EngineSpec,
    rng: Rng,
    t_us: u64,
    a_piston: f64,
    crank_r: f64,
    v_clear: f64,
    vd_c: f64,
    vd: f64,
    k_flex: f64,
    c_flex: f64,
    teeth: Vec<f64>,
    theta: f64,
    w1: f64,
    w2: f64,
    twist: f64,
    tooth_i: usize,
    tooth_rev: f64,
    cam_next: f64,
    cyl: Vec<Cyl>,
    p_man: f64,
    t_man: f64,
    p_exh: f64,
    t_exh: f64,
    ex1: Gas,
    ex2: Gas,
    mdot_e: f64,
    lam_sensor: f64,
    boost: f64,
    t_cool: f64,
    outs: [OutState; N_OUT],
    vbatt: f64,
    v_open: f64,
    fuel_p: f64,
    key_s: f64,
    etb_u: f64,
    etb_ud: f64,
    etb_i: f64,
    knock_env: [f64; N_KNOCK],
    acc_ticks: u32,
    sub: u32,
    gas_torque: f64,
    fric_torque: f64,
    counters: Counters,
    fuel_kg: f64,
    shaft_j: f64,
    running_s: f64,
}

fn lift(phi: f64, open: f64, close: f64) -> f64 {
    if phi <= open || phi >= close {
        0.0
    } else {
        let s = (PI * (phi - open) / (close - open)).sin();
        s * s
    }
}

/// Compressible flow through an orifice, kg/s.
fn orifice(cda: f64, pu: f64, tu: f64, pd: f64) -> f64 {
    if pu <= pd || cda <= 0.0 {
        return 0.0;
    }
    const PC: f64 = 0.528;
    let pr = pd / pu;
    let psi = if pr <= PC {
        0.6847
    } else {
        let x = (pr - PC) / (1.0 - PC);
        0.6847 * (1.0 - x * x).max(0.0).sqrt()
    };
    cda * pu / (R * tu).sqrt() * psi
}

fn load_rl(spec: &EngineSpec, l: Load) -> Option<(f64, f64)> {
    match l {
        Load::Open | Load::SmartCoil(_) => None,
        Load::Injector(_) => Some((spec.inj_r, spec.inj_l)),
        Load::Coil(_) => Some((spec.coil_r, spec.coil_l)),
        Load::PumpRelay => Some((85.0, 0.15)),
        Load::FanRelay => Some((70.0, 0.12)),
        Load::Solenoid => Some((28.0, 0.04)),
    }
}

impl Engine {
    pub fn new(spec: EngineSpec, seed: u64) -> Engine {
        let mut rng = Rng::new(seed ^ 0x00C0_1D8E_AD00);
        let a_piston = PI * 0.25 * spec.bore * spec.bore;
        let vd_c = a_piston * spec.stroke;
        let vd = vd_c * spec.n_cyl as f64;
        let v_clear = vd_c / (spec.cr - 1.0);
        let jr = spec.j_crank * spec.j_fly / (spec.j_crank + spec.j_fly);
        let wn = 2.0 * PI * spec.flex_hz;
        let k_flex = wn * wn * jr;
        let c_flex = 2.0 * spec.flex_zeta * wn * jr;
        let mut teeth: Vec<f64> = Vec::new();
        let pitch = 360.0 / spec.wheel_slots as f64;
        for k in 0..spec.wheel_slots.saturating_sub(spec.wheel_missing) {
            let a = k as f64 * pitch;
            teeth.push((spec.wheel_offset + a + spec.wheel_runout * a.to_radians().sin() + 0.03 * rng.normal()).rem_euclid(360.0));
        }
        for a in &spec.wheel_extra {
            teeth.push(a.rem_euclid(360.0));
        }
        teeth.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let theta = rng.range(0.0, 720.0);
        let air = |v: f64, p: f64, t: f64| Gas { a: p * v / (R * t), ..Gas::default() };
        let mut e = Engine {
            a_piston,
            crank_r: spec.stroke * 0.5,
            v_clear,
            vd_c,
            vd,
            k_flex,
            c_flex,
            teeth,
            theta,
            w1: 0.0,
            w2: 0.0,
            twist: 0.0,
            tooth_i: 0,
            tooth_rev: 0.0,
            cam_next: 0.0,
            cyl: Vec::new(),
            p_man: spec.p_amb,
            t_man: spec.t_amb + 0.12 * (spec.t_coolant0 - spec.t_amb),
            p_exh: spec.p_amb,
            t_exh: spec.t_amb,
            ex1: air(0.6 * vd + 0.0003, spec.p_amb, spec.t_amb),
            ex2: air(0.6 * vd + 0.0003, spec.p_amb, spec.t_amb),
            mdot_e: 0.0,
            lam_sensor: 9.9,
            boost: 0.0,
            t_cool: spec.t_coolant0,
            outs: [OutState::NEW; N_OUT],
            vbatt: 12.6,
            v_open: 12.6,
            fuel_p: 0.0,
            key_s: 0.0,
            etb_u: spec.etb.limp,
            etb_ud: 0.0,
            etb_i: 0.0,
            knock_env: [0.0; N_KNOCK],
            acc_ticks: 0,
            sub: 8,
            gas_torque: 0.0,
            fric_torque: 0.0,
            counters: Counters::default(),
            fuel_kg: 0.0,
            shaft_j: 0.0,
            running_s: 0.0,
            t_us: 0,
            rng,
            spec,
        };
        for i in 0..e.spec.n_cyl {
            let phi = (e.theta - e.spec.tdc[i]).rem_euclid(720.0);
            let (v, _, _) = e.geom(phi);
            e.cyl.push(Cyl {
                g: air(v, e.spec.p_amb, e.spec.t_coolant0),
                t: e.spec.t_coolant0,
                p: e.spec.p_amb,
                v,
                buf: Gas::default(),
                film: 0.0,
                pvap: 0.0,
                burning: false,
                spark_theta: 0.0,
                burn_dur: 60.0,
                xb: 0.0,
                fuel_burn: 0.0,
                q_per_fuel: 0.0,
                p_spark: e.spec.p_amb,
                t_spark: e.spec.t_amb,
                knock_int: 0.0,
                knocked: false,
                p_ivc: e.spec.p_amb,
                v_ivc: v,
                t_ivc: e.spec.t_amb,
                ivc_set: false,
                torque: 0.0,
                last_phi: phi,
                work: 0.0,
                pmax: 0.0,
                fired: false,
                had_fuel: false,
                pulsed: 0.0,
                spark_atdc: 0.0,
                truth: CylTruth::default(),
            });
        }
        e.sync_trigger();
        e
    }

    pub fn spec(&self) -> &EngineSpec {
        &self.spec
    }
    /// For wear and faults that arrive while the engine runs.
    pub fn spec_mut(&mut self) -> &mut EngineSpec {
        &mut self.spec
    }
    /// Sets how hot the engine is (coolant, walls, ports), for warm and cold start tests.
    pub fn set_coolant(&mut self, k: f64) {
        self.t_cool = k;
        self.t_man = self.spec.t_amb + 0.12 * (k - self.spec.t_amb);
    }

    fn sync_trigger(&mut self) {
        let base = (self.theta / 360.0).floor();
        let within = self.theta - base * 360.0;
        self.tooth_i = self.teeth.iter().position(|&a| a > within).unwrap_or(0);
        self.tooth_rev = if self.teeth.iter().any(|&a| a > within) { base } else { base + 1.0 };
        if let Some(cam) = self.spec.cam {
            let k = ((self.theta - cam.rise) / 720.0).floor() + 1.0;
            self.cam_next = cam.rise + 720.0 * k;
        }
    }

    /// Volume, dV/dphi (m^3/rad) and the inertia shape term for a cylinder at cycle angle `phi` (degrees).
    fn geom(&self, phi: f64) -> (f64, f64, f64) {
        let a = phi.to_radians();
        let (s, c) = a.sin_cos();
        let lam = self.crank_r / self.spec.conrod;
        let q = (1.0 - lam * lam * s * s).sqrt();
        let x = self.crank_r * (1.0 - c) + self.spec.conrod * (1.0 - q);
        let dx = self.crank_r * (s + lam * s * c / q);
        let d2x = self.crank_r * (c + lam * (c * c - s * s));
        (self.v_clear + self.a_piston * x, self.a_piston * dx, dx * d2x)
    }

    fn coldness(&self) -> f64 {
        ((350.0 - self.t_cool) / 100.0).clamp(0.0, 1.2)
    }

    fn throttle_area(&self) -> f64 {
        let a0 = 6.0f64.to_radians();
        let a = a0 + self.etb_u.clamp(0.0, 1.0) * (PI * 0.5 - a0);
        let full = PI * 0.25 * self.spec.throttle_d * self.spec.throttle_d;
        self.spec.throttle_leak + 0.82 * full * (1.0 - a.cos() / a0.cos()).max(0.0)
    }

    pub fn rpm(&self) -> f64 {
        self.w2 * 30.0 / PI
    }

    // -----------------------------------------------------------------------
    // One tick
    // -----------------------------------------------------------------------

    pub fn step(&mut self, cmd: &EcuOut, human: &Human) -> EcuIn {
        let t0 = self.t_us;
        let t1 = t0 + TICK_US;
        if human.key_on {
            self.key_s += DT;
        } else {
            self.key_s = 0.0;
        }

        // Starter: a permanent-magnet DC motor on a battery with internal resistance.
        // Current falls in a straight line from stall to the free speed, torque follows
        // current, and the terminals sag by current times internal resistance.
        let w_free = self.spec.starter_free_rpm * PI / 30.0;
        let engaged = human.cranking && human.key_on;
        let slip = if engaged { (1.0 - self.w2 / w_free).max(0.0) } else { 0.0 };
        let starter_on = engaged && slip > 0.0;
        let v_open = if self.running_s > 0.3 { 14.1 } else { 12.6 };
        self.v_open += (v_open - self.v_open) * (DT / 0.4);
        // 40 % of the loop resistance is inside the battery; a freewheeling motor still draws a little.
        let sag = if engaged { 0.4 * self.v_open * slip.max(0.03) } else { 0.0 };
        self.vbatt = self.v_open - sag;

        self.electrical(cmd, human, t0, t1);
        self.throttle_body(cmd, human);

        // Crank dynamics, semi-implicit.
        let fmep_kpa = {
            let n = self.w1 * 30.0 / PI / 1000.0;
            (self.spec.fmep[0] + self.spec.fmep[1] * n + self.spec.fmep[2] * n * n) * (1.0 + 1.6 * self.coldness().powi(2))
        };
        let t_fric = fmep_kpa * 1000.0 * self.vd / (4.0 * PI);
        self.fric_torque = t_fric;
        let t_spring = -self.k_flex * self.twist - self.c_flex * (self.w1 - self.w2);
        let drive1 = self.gas_torque + t_spring;
        let a1 = if self.w1 > 0.05 {
            (drive1 - t_fric) / self.spec.j_crank
        } else if drive1 > t_fric {
            (drive1 - t_fric) / self.spec.j_crank
        } else {
            if drive1 < -3.0 * t_fric && self.w1 > 0.0 {
                self.counters.reversals += 1;
                let burning_early = (0..self.spec.n_cyl).any(|i| self.cyl[i].burning && (self.theta - self.spec.tdc[i]).rem_euclid(720.0) > 360.0);
                if burning_early {
                    self.counters.kickbacks += 1;
                }
            }
            self.w1 = 0.0;
            0.0
        };
        let t_start = if starter_on { self.spec.starter_stall * (if self.spec.starter_series { slip * slip } else { slip }) * (self.v_open / 12.6) } else { 0.0 };
        let t_load = if self.w2 > 0.05 { human.load_torque } else { 0.0 };
        let a2 = (-t_spring + t_start - t_load) / (self.spec.j_fly + human.load_inertia.max(0.0));
        let theta_old = self.theta;
        self.w1 = (self.w1 + a1 * DT).max(0.0);
        self.w2 = (self.w2 + a2 * DT).max(0.0);
        self.twist += (self.w1 - self.w2) * DT;
        if self.w1 == 0.0 && self.w2 == 0.0 {
            self.twist *= 0.98;
        }
        self.theta += self.w1.to_degrees() * DT;
        self.shaft_j += t_load * self.w2 * DT;
        let rpm = self.rpm();
        if rpm > self.spec.rev_ceiling * 1.02 {
            self.counters.overrev_ticks += 1;
        }
        if rpm > 400.0 && self.cyl.iter().any(|c| c.truth.fired) {
            self.running_s += DT;
        } else if rpm < 150.0 {
            self.running_s = 0.0;
        }

        // Thermodynamics on its own, coarser, clock.
        self.acc_ticks += 1;
        if self.acc_ticks >= self.sub {
            let dts = self.acc_ticks as f64 * DT;
            self.thermo(dts);
            self.acc_ticks = 0;
            let deg_per_tick = self.w1.to_degrees() * DT;
            self.sub = if deg_per_tick < 1.0e-4 { 40 } else { ((0.5 / deg_per_tick) as u32).clamp(1, 8) };
        }

        // Sensors.
        let mut inp = EcuIn::QUIET;
        inp.t = t1;
        inp.vbatt = self.vbatt as f32;
        inp.bench_link = human.bench_link;

        // Crank edges.
        let span = self.theta - theta_old;
        if span > 0.0 && !self.teeth.is_empty() {
            let vr_ok = !self.spec.wheel_vr || self.w1 * 30.0 / PI > 25.0;
            loop {
                let ang = self.teeth[self.tooth_i] + 360.0 * self.tooth_rev;
                if ang > self.theta {
                    break;
                }
                if vr_ok && !human.pulled_crank && (inp.n_crank as usize) < MAX_CRANK_EDGES {
                    let f = ((ang - theta_old) / span).clamp(0.0, 1.0);
                    inp.crank_edges[inp.n_crank as usize] = t0 + (f * TICK_US as f64) as u64;
                    inp.n_crank += 1;
                }
                self.tooth_i += 1;
                if self.tooth_i >= self.teeth.len() {
                    self.tooth_i = 0;
                    self.tooth_rev += 1.0;
                }
            }
        }

        // Digital inputs.
        for d in 0..N_DIN {
            if human.pulled_din & (1 << d) != 0 {
                continue;
            }
            let level = match self.spec.din_src[d] {
                DinSrc::Open => false,
                DinSrc::Brake => human.brake,
                DinSrc::Clutch => false,
                DinSrc::Cam => match self.spec.cam {
                    Some(cam) => {
                        if self.theta >= self.cam_next {
                            let f = if span > 0.0 { ((self.cam_next - theta_old) / span).clamp(0.0, 1.0) } else { 0.0 };
                            inp.din_rise[d] = t0 + (f * TICK_US as f64) as u64;
                        }
                        (self.theta - cam.rise).rem_euclid(720.0) < cam.width
                    }
                    None => false,
                },
            };
            if level {
                inp.din |= 1 << d;
            }
        }
        if self.spec.cam.is_some() {
            while self.theta >= self.cam_next {
                self.cam_next += 720.0;
            }
        }

        // Analogue inputs.
        let oil_p = if rpm > 60.0 { (0.5e5 + 1.1e5 * rpm / 1000.0).min(5.0e5) * (1.0 + 0.5 * self.coldness()) } else { 0.0 };
        let ntc = |t: f64, s: &EngineSpec| s.ntc_r25 * (s.ntc_b * (1.0 / t - 1.0 / 298.15)).exp();
        for a in 0..N_AN {
            let src = if human.pulled_an & (1 << a) != 0 { AnSrc::Open } else { self.spec.an_src[a] };
            let u = self.etb_u;
            let (v_src, r_src) = match src {
                AnSrc::Open => (0.0, f64::INFINITY),
                AnSrc::Map => ((self.spec.map_v0 + self.spec.map_k * self.p_man).clamp(0.1, 4.9), 100.0),
                AnSrc::Tps1 => (0.5 + 4.0 * u, 1500.0),
                AnSrc::Tps2 => (if self.spec.tps2_inverse { 4.5 - 4.0 * u } else { 0.25 + 2.0 * u }, 1500.0),
                AnSrc::App1 => (0.5 + 3.7 * human.pedal.clamp(0.0, 1.0), 1500.0),
                AnSrc::App2 => (0.25 + 1.85 * human.pedal.clamp(0.0, 1.0), 1500.0),
                AnSrc::Clt => (0.0, ntc(self.t_cool, &self.spec)),
                AnSrc::Iat => (0.0, ntc(self.t_man, &self.spec)),
                AnSrc::OilP => (0.5 + 4.0 * (oil_p / 6.0e5).clamp(0.0, 1.0), 100.0),
                AnSrc::Ref5 => (5.0, 1.0),
                AnSrc::BattDiv => (self.vbatt / 4.0, 2000.0),
            };
            let (gain, offs) = self.spec.an_drift[a];
            let v_src = v_src * gain + offs;
            let g_pd = 1.0 / hw::PULLDOWN_OHM as f64;
            let g_pu = if cmd.pullups & (1 << a) != 0 { 1.0 / hw::PULLUP_OHM as f64 } else { 0.0 };
            let v = if r_src.is_infinite() {
                hw::VREF as f64 * g_pu / (g_pu + g_pd)
            } else {
                let g_s = 1.0 / r_src;
                (v_src * g_s + hw::VREF as f64 * g_pu) / (g_s + g_pu + g_pd)
            };
            inp.an_v[a] = if human.key_on { v.clamp(0.0, 5.0) as f32 } else { 0.0 };
        }

        // Outputs.
        for o in 0..N_OUT {
            let s = &self.outs[o];
            inp.out_i[o] = s.i as f32;
            inp.out_dv[o] = s.dv as f32;
            inp.out_trip_us[o] = s.trip_us;
            inp.out_trip_seq[o] = s.trip_seq;
            inp.out_fly_us[o] = s.fly_us;
            inp.out_fly_seq[o] = s.fly_seq;
        }

        // Knock front-end.
        let floor = 0.02 + 0.25 * (rpm / 6000.0).powi(2);
        for k in 0..N_KNOCK {
            self.knock_env[k] *= (-DT / 0.0015f64).exp();
            if self.spec.knock_present[k] && human.pulled_knock & (1 << k) == 0 {
                let noise = floor * (0.6 + 0.4 * self.rng.normal().abs());
                inp.knock[k] = (self.knock_env[k] + noise).min(5.0) as f32;
            }
        }

        // Wideband.
        let ready = self.spec.wb_present && !human.pulled_wb && self.key_s > self.spec.wb_warmup_s * (0.4 + 0.6 * self.coldness().min(1.0));
        inp.wb_ready = ready;
        inp.wb_v = if ready {
            (((self.lam_sensor * (1.0 + self.spec.wb_bias)) as f32 - hw::WB_LAMBDA_AT_0V) * hw::WB_V_PER_LAMBDA).clamp(0.0, 5.0)
        } else {
            0.0
        };
        inp.etb_i = self.etb_i as f32;

        if self.t_cool > 398.0 {
            self.counters.overheat_ticks += 1;
        }
        self.t_us = t1;
        inp
    }

    // -----------------------------------------------------------------------
    // Loads on the output pins
    // -----------------------------------------------------------------------

    fn electrical(&mut self, cmd: &EcuOut, human: &Human, t0: u64, t1: u64) {
        // Fuel pump follows its relay.
        let pump = (0..N_OUT).any(|o| self.spec.out_load[o] == Load::PumpRelay && self.outs[o].relay_closed);
        if pump && human.key_on {
            self.fuel_p += (1.0 - self.fuel_p) * (DT / 0.15);
        } else {
            self.fuel_p -= self.fuel_p * (DT / 60.0);
        }

        for o in 0..N_OUT {
            let load = if human.pulled_out & (1 << o) != 0 { Load::Open } else { self.spec.out_load[o] };
            let c = cmd.out[o];
            let rl = load_rl(&self.spec, load);
            let live = human.key_on;
            self.outs[o].dv = 0.0;
            match c.mode {
                OutMode::Off => {
                    if self.outs[o].on {
                        self.open_switch(o, load, t0, t0);
                    }
                }
                OutMode::Sink => {
                    if self.outs[o].on {
                        self.open_switch(o, load, t0, t0);
                    }
                    self.outs[o].dv = match rl {
                        Some((r, _)) if live => (hw::SINK_A as f64 * r).min(self.vbatt),
                        _ => self.vbatt,
                    };
                }
                OutMode::Drive => {
                    if c.on_at != self.outs[o].window {
                        self.outs[o].window = c.on_at;
                        self.outs[o].cut = false;
                        self.outs[o].tripped = false;
                    }
                    if self.outs[o].on && c.off_at <= t0 {
                        self.open_switch(o, load, t0, t0);
                    }
                    let a = c.on_at.max(t0);
                    let b = c.off_at.min(t1);
                    if c.on_at != NEVER && a < b && !self.outs[o].cut {
                        if !self.outs[o].on {
                            self.outs[o].on = true;
                            self.outs[o].on_since = a;
                        }
                        if let (Some((r, l0)), true) = (rl, live) {
                            let is_coil = matches!(load, Load::Coil(_));
                            let mut t = a as f64;
                            let end = b as f64;
                            let v = (self.vbatt - hw::SWITCH_DROP_V as f64).max(0.0);
                            let i_inf = v / r;
                            let trip = c.trip_ma as f64 * 1.0e-3;
                            while t < end {
                                let h = (end - t).min(10.0);
                                let s = &mut self.outs[o];
                                let l = if is_coil && s.i > self.spec.coil_isat { l0 * 0.2 } else { l0 };
                                let i_old = s.i;
                                let i_new = (i_inf + (i_old - i_inf) * (-(h * 1.0e-6) * r / l).exp()).min(hw::OUT_MAX_A as f64);
                                // Injector lifts when its coil current passes the opening level.
                                if let Load::Injector(_) = load {
                                    if i_old < self.spec.inj_i_open && i_new >= self.spec.inj_i_open && s.inj_open_at == NEVER {
                                        let f = (self.spec.inj_i_open - i_old) / (i_new - i_old);
                                        s.inj_open_at = (t + f * h) as u64 + INJ_MECH_OPEN_US;
                                        s.inj_close_at = NEVER;
                                    }
                                }
                                if trip > 0.0 && !s.tripped && i_new >= trip {
                                    let f = if i_new > i_old { ((trip - i_old) / (i_new - i_old)).clamp(0.0, 1.0) } else { 0.0 };
                                    let tc = t + f * h;
                                    s.tripped = true;
                                    s.trip_us = (tc - s.on_since as f64).clamp(0.0, 65_535.0) as u16;
                                    s.trip_seq = s.trip_seq.wrapping_add(1);
                                    if c.cut_on_trip {
                                        s.i = trip;
                                        s.cut = true;
                                        self.open_switch(o, load, tc as u64, t0);
                                        break;
                                    }
                                }
                                s.i = i_new;
                                t += h;
                            }
                            if is_coil && self.outs[o].i > self.spec.coil_isat * 1.15 {
                                self.counters.coil_over_ticks += 1;
                            }
                        }
                        if self.outs[o].on && c.off_at <= t1 {
                            self.open_switch(o, load, b, t0);
                        }
                    }
                }
            }

            // Relay contacts.
            if let Load::PumpRelay | Load::FanRelay = load {
                if let Some((r, _)) = rl {
                    let pull_in = 0.6 * 12.0 / r;
                    self.outs[o].relay_closed = self.outs[o].i > pull_in;
                }
            }

            // Fuel through an open injector.
            if let Load::Injector(cyl) = load {
                let cyl = cyl as usize;
                let s = self.outs[o];
                let mut on_us = 0.0;
                if s.inj_open_at < t1 && (s.inj_close_at == NEVER || s.inj_close_at > t0) {
                    let a = s.inj_open_at.max(t0);
                    let b = if s.inj_close_at == NEVER { t1 } else { s.inj_close_at.min(t1) };
                    if b > a {
                        on_us = (b - a) as f64;
                    }
                }
                if s.inj_close_at != NEVER && s.inj_close_at <= t1 {
                    self.outs[o].inj_open_at = NEVER;
                    self.outs[o].inj_close_at = NEVER;
                }
                if cyl < self.spec.n_cyl {
                    let dp = if self.spec.inj_map_ref { 1.0 } else { ((3.0e5 + self.spec.p_amb - self.p_man) / 3.0e5).max(0.1).sqrt() };
                    let dm = (self.spec.inj_flow[cyl] * on_us * 1.0e-6 * dp + self.spec.inj_leak[cyl] * DT) * self.fuel_p.max(0.0).sqrt();
                    if dm > 0.0 {
                        let cold = self.coldness().min(1.0);
                        let x = self.spec.film_x[0] + (self.spec.film_x[1] - self.spec.film_x[0]) * cold;
                        self.cyl[cyl].film += x * dm;
                        self.cyl[cyl].pvap += (1.0 - x) * dm;
                        if on_us > 0.0 {
                            self.cyl[cyl].pulsed += dm;
                        }
                        self.fuel_kg += dm;
                    }
                }
            }
        }
    }

    /// The output switch opens at time `t`. Whatever current was flowing has to go somewhere.
    fn open_switch(&mut self, o: usize, load: Load, t: u64, t0: u64) {
        let i = self.outs[o].i;
        self.outs[o].on = false;
        self.outs[o].i = 0.0;
        let mut fly = 0.0;
        match load {
            Load::Coil(cyl) if (cyl as usize) < self.spec.n_cyl => {
                fly = self.spark(cyl as usize, i, t, t0);
            }
            Load::Injector(_) => {
                fly = self.spec.inj_l * i / (hw::CLAMP_V as f64 - self.vbatt).max(1.0);
                if self.outs[o].inj_open_at != NEVER {
                    self.outs[o].inj_close_at = t + INJ_MECH_CLOSE_US;
                }
            }
            _ => {
                if let Some((_, l)) = load_rl(&self.spec, load) {
                    fly = l * i / (hw::CLAMP_V as f64 - self.vbatt).max(1.0);
                }
            }
        }
        self.outs[o].fly_us = (fly * 1.0e6).clamp(0.0, 65_535.0) as u16;
        self.outs[o].fly_seq = self.outs[o].fly_seq.wrapping_add(1);
    }

    /// A coil primary was interrupted at current `ip`. Returns how long the flyback lasted, seconds.
    fn spark(&mut self, cyl: usize, ip: f64, t: u64, t0: u64) -> f64 {
        let theta_s = self.theta + self.w1.to_degrees() * (t.saturating_sub(t0)) as f64 * 1.0e-6;
        let ip_eff = ip.min(self.spec.coil_isat * 1.08);
        let e = 0.5 * self.spec.coil_l * ip_eff * ip_eff * 0.5 * self.spec.ign_weak[cyl];
        let (p, tk) = (self.cyl[cyl].p, self.cyl[cyl].t);
        let rho_rel = (p / 101_325.0) * (293.0 / tk);
        let gap = self.spec.plug_gap[cyl];
        let v_bd = (4500.0 * (rho_rel * gap).powf(0.75)).max(1500.0);
        let v_max = (2.0 * e / self.spec.coil_cs).sqrt();
        if e <= 0.0 || v_bd > v_max {
            // No arc. The energy rings out in the windings.
            return 30.0e-6 + 20.0e-6 * self.rng.uni();
        }
        self.counters.sparks += 1;
        if ip < 0.5 {
            self.counters.probe_sparks += 1;
        }
        let e_r = e - 0.5 * self.spec.coil_cs * v_bd * v_bd;
        let v_burn = 350.0 + 300.0 * (rho_rel * gap).sqrt();
        let i_s0 = (ip_eff / self.spec.coil_turns).max(1.0e-4);
        let tb = (2.0 * e_r / (v_burn * i_s0)).min(4.0e-3) * (1.0 + 0.03 * self.rng.normal());
        self.try_ignite(cyl, e_r, theta_s);
        tb.max(20.0e-6)
    }

    fn try_ignite(&mut self, i: usize, e_r: f64, theta_s: f64) {
        let afr = self.spec.afr_stoich;
        let rpm = (self.w1 * 30.0 / PI).max(120.0);
        let cold = self.coldness();
        let phi = (theta_s - self.spec.tdc[i]).rem_euclid(720.0);
        let (cov, burn0, lhv) = (self.spec.cov, self.spec.burn0, self.spec.lhv);
        let (ivo, ivc) = (self.spec.ivo, self.spec.ivc);
        let u1 = self.rng.uni();
        let n1 = self.rng.normal();
        let c = &mut self.cyl[i];
        if c.burning {
            return;
        }
        let m = c.g.total();
        if c.g.f < 1.0e-9 || m <= 0.0 {
            return;
        }
        let lam = c.g.a / (afr * c.g.f);
        let xr = (c.g.ba + c.g.bf) / m;
        let fl = if lam >= 0.9 { 1.0 + 2.2 * (lam - 0.9) * (lam - 0.9) } else { 1.0 + 1.5 * (0.9 - lam) * (0.9 - lam) };
        let fr = 1.0 / (1.0 - 2.06 * xr.powf(0.77)).max(0.05);
        let slow = fl * fr;
        // A healthy engine idles on a fifth of residual gas without missing. Misfires begin
        // when dilution and mixture together have slowed the flame about threefold.
        let p_rand = ((slow - 3.0) / 1.5 * 0.5).clamp(0.0, 0.6);
        if !(0.55..=1.65).contains(&lam) || slow > 4.5 || e_r < 0.003 * slow.min(3.0) || u1 < p_rand {
            return;
        }
        let cov_eff = (cov * (1.0 + 2.5 * (slow - 1.0))).min(0.35);
        c.burn_dur = (burn0 * slow * (rpm / 1500.0).powf(0.35) * (cov_eff * n1).exp()).clamp(8.0, 400.0);
        c.burning = true;
        c.spark_theta = theta_s;
        c.xb = 0.0;
        c.fuel_burn = c.g.f.min(c.g.a / afr);
        let bonus = if lam < 1.0 { 1.0 + 0.6 * (1.0 - lam) - 2.6 * (1.0 - lam) * (1.0 - lam) } else { 1.0 };
        c.q_per_fuel = lhv * 0.95 * bonus * (1.0 - 0.12 * cold.min(1.0));
        c.p_spark = c.p;
        c.t_spark = c.t;
        c.knock_int = 0.0;
        c.knocked = false;
        c.fired = true;
        c.spark_atdc = if phi > 360.0 { phi - 720.0 } else { phi };
        self.counters.burns += 1;
        if phi > ivo && phi < ivc - 5.0 {
            self.counters.backfires += 1;
        } else if phi >= ivc - 5.0 && phi < 660.0 {
            self.counters.early_fires += 1;
        }
    }

    fn throttle_body(&mut self, cmd: &EcuOut, human: &Human) {
        let e = self.spec.etb;
        let duty = if human.key_on && cmd.etb_duty.is_finite() { cmd.etb_duty.clamp(-1.0, 1.0) as f64 } else { 0.0 };
        let drive = duty * self.vbatt / 12.0;
        let off = self.etb_u - e.limp;
        let spring = e.k_spring * off + e.preload * (off / 0.004).tanh();
        let acc = e.k_motor * drive - spring - e.k_damp * self.etb_ud - e.k_coul * (self.etb_ud / 0.05).tanh();
        self.etb_ud += acc * DT;
        self.etb_u += self.etb_ud * DT;
        if self.etb_u <= 0.0 {
            self.etb_u = 0.0;
            self.etb_ud = self.etb_ud.max(0.0);
        }
        if self.etb_u >= 1.0 {
            self.etb_u = 1.0;
            self.etb_ud = self.etb_ud.min(0.0);
        }
        self.etb_i = (drive * 12.0 - e.k_emf * self.etb_ud) / e.r_motor;
    }

    // -----------------------------------------------------------------------
    // Gas, burn, heat
    // -----------------------------------------------------------------------

    fn thermo(&mut self, dts: f64) {
        let w = self.w1.max(0.0);
        let rpm = w * 30.0 / PI;
        let sp_mean = 2.0 * self.spec.stroke * rpm / 60.0;
        let t_wall = self.t_cool + 45.0;
        let (pm, tm) = (self.p_man, self.t_man);
        let afr = self.spec.afr_stoich;
        let m_scale = 0.12 * self.spec.p_amb * self.vd_c / (R * self.spec.t_amb);
        let cold = self.coldness().min(1.0);
        let film_tau = self.spec.film_tau[0] + (self.spec.film_tau[1] - self.spec.film_tau[0]) * cold;
        let film_k = 1.0 - (-dts / film_tau).exp();
        let nat_leak = 2.5e-7 * (self.spec.bore / 0.086).powi(2);
        let oct = (self.spec.octane / 100.0).powf(3.402);
        let bore_f = self.spec.bore.powf(-0.2);
        let (ivo, ivc, evo, evc) = (self.spec.ivo, self.spec.ivc, self.spec.evo, self.spec.evc);
        let mut man_out = 0.0;
        let mut ex_in = Gas::default();
        let mut ex_h = 0.0;
        let mut q_wall = 0.0;
        let mut torque = 0.0;
        let mut knocks: [(usize, f64); 8] = [(0, 0.0); 8];
        let mut n_knocks = 0;

        for i in 0..self.spec.n_cyl {
            let phi = (self.theta - self.spec.tdc[i]).rem_euclid(720.0);
            let (v, dvdphi, inert) = self.geom(phi);
            let p_exh = self.p_exh;
            let t_exh = self.t_exh;
            let theta = self.theta;
            let leak = self.spec.comp_leak[i] + nat_leak;
            let p_amb = self.spec.p_amb;
            let (iv_cda, ev_cda) = (self.spec.iv_cda, self.spec.ev_cda);
            let knock_k = self.spec.knock_k;
            let (vd_c, a_piston, v_clear, bore, m_recip) = (self.vd_c, self.a_piston, self.v_clear, self.spec.bore, self.spec.m_recip);
            let c = &mut self.cyl[i];

            // Port: the wall film evaporates into the runner.
            let ev = c.film * film_k;
            c.film -= ev;
            c.pvap += ev;

            // 1. Adiabatic volume change.
            let m = c.g.total().max(1.0e-12);
            let cv = (700.0 + 0.2 * (c.t - 300.0).max(0.0)).min(1150.0);
            let gamma = 1.0 + R / cv;
            let t_a = c.t * (c.v / v).powf(gamma - 1.0);
            let p_a = m * R * t_a / v;
            c.work += 0.5 * (c.p + p_a) * (v - c.v);
            let mut u = m * cv * t_a;

            // 2. Valves.
            let ai = lift(phi, ivo, ivc) * iv_cda;
            if ai > 0.0 {
                if pm > p_a {
                    let cap = 0.7 * (pm - p_a) * v / (1.4 * R * tm);
                    let dm = (orifice(ai, pm, tm, p_a) * dts).min(cap);
                    let fb = dm.min(c.buf.total());
                    let gb = c.buf.take(fb);
                    c.g.add(&gb);
                    let fresh = dm - fb;
                    c.g.a += fresh;
                    man_out += fresh;
                    let fv = c.pvap * (1.0 - (-fresh / m_scale).exp());
                    c.pvap -= fv;
                    c.g.f += fv;
                    u += (dm + fv) * 1005.0 * tm;
                } else {
                    let cap = 0.7 * (p_a - pm) * v / (gamma * R * t_a);
                    let dm = (orifice(ai, p_a, t_a, pm) * dts).min(cap).min(0.5 * m);
                    let go = c.g.take(dm);
                    c.buf.add(&go);
                    u -= dm * (cv + R) * t_a;
                }
            }
            let ae = lift(phi, evo, evc) * ev_cda;
            if ae > 0.0 {
                if p_a > p_exh {
                    let cap = 0.7 * (p_a - p_exh) * v / (gamma * R * t_a);
                    let dm = (orifice(ae, p_a, t_a, p_exh) * dts).min(cap).min(0.5 * m);
                    let go = c.g.take(dm);
                    ex_in.add(&go);
                    ex_h += dm * t_a;
                    u -= dm * (cv + R) * t_a;
                } else {
                    let cap = 0.7 * (p_exh - p_a) * v / (1.33 * R * t_exh);
                    let dm = (orifice(ae, p_exh, t_exh, p_a) * dts).min(cap);
                    let gi = self.ex1.take(dm);
                    let got = gi.total();
                    c.g.add(&gi);
                    u += got * 1100.0 * t_exh;
                }
            }
            if p_a > p_amb {
                let dm = (orifice(leak, p_a, t_a, p_amb) * dts).min(0.3 * m);
                c.g.take(dm);
                u -= dm * (cv + R) * t_a;
            }

            // 3. Burn.
            let mut dq = 0.0;
            if c.burning {
                let x = ((theta - c.spark_theta) / c.burn_dur).max(0.0);
                let mut xb = 1.0 - (-5.0 * x.powf(3.2)).exp();
                if c.knocked {
                    xb = 1.0;
                }
                let df = ((xb - c.xb) * c.fuel_burn).max(0.0).min(c.g.f).min(c.g.a / afr);
                c.g.f -= df;
                c.g.a -= df * afr;
                c.g.bf += df;
                c.g.ba += df * afr;
                dq = df * c.q_per_fuel;
                c.xb = xb;
                if !c.knocked && xb > 0.02 && xb < 0.93 && p_a > c.p_spark {
                    // End gas, compressed by the flame: the unburned zone of the two.
                    let tu = c.t_spark * (p_a / c.p_spark).powf(0.248);
                    let tau_ms = knock_k * 17.68 * oct * (p_a / 101_325.0).powf(-1.7) * (3800.0 / tu).exp();
                    c.knock_int += dts * 1000.0 / tau_ms;
                    if c.knock_int >= 1.0 {
                        c.knocked = true;
                        let bar = 0.2 * (1.0 - xb) * p_a / 1.0e5;
                        c.truth.knock_bar = bar;
                        knocks[n_knocks] = (i, bar);
                        n_knocks += 1;
                    }
                }
                if xb > 0.999 || (phi > evo + 20.0 && phi < 360.0) {
                    c.burning = false;
                }
            }

            // 4. Heat to the walls (Woschni).
            let m2 = c.g.total().max(1.0e-12);
            let t_now = (u / (m2 * cv)).clamp(150.0, 4000.0);
            let p_now = m2 * R * t_now / v;
            let closed = phi < evo || phi > ivc;
            let w_gas = if c.ivc_set && closed {
                let p_mot = c.p_ivc * (c.v_ivc / v).powf(1.32);
                2.28 * sp_mean + 0.00324 * (vd_c * c.t_ivc / (c.p_ivc * c.v_ivc)) * (p_now - p_mot).max(0.0)
            } else {
                6.18 * sp_mean
            };
            let h = 3.26 * bore_f * (0.8 * (p_now / 1000.0).ln() - 0.55 * t_now.ln() + 0.8 * (w_gas + 0.5).ln()).exp();
            let area = 2.2 * a_piston + PI * bore * (v - v_clear) / a_piston;
            let mut qw = h * area * (t_now - t_wall) * dts;
            let q_cap = 0.5 * m2 * cv * (t_now - t_wall);
            if qw.abs() > q_cap.abs() {
                qw = q_cap;
            }
            if qw > 0.0 {
                q_wall += qw;
            }
            u += dq - qw;
            c.t = (u / (m2 * cv)).clamp(150.0, 4000.0);
            c.p = m2 * R * c.t / v;
            c.v = v;
            if c.p > c.pmax {
                c.pmax = c.p;
            }

            // Cycle bookkeeping at intake valve closing.
            let crossed_ivc = c.last_phi < ivc && phi >= ivc && phi - c.last_phi < 180.0;
            if crossed_ivc {
                c.truth.work = c.work;
                c.truth.pmax = c.pmax;
                c.truth.fired = c.fired;
                c.truth.spark_atdc = c.spark_atdc;
                c.truth.cycles += 1;
                if c.had_fuel && !c.fired {
                    c.truth.misfires += 1;
                    self.counters.misfires += 1;
                }
                if !c.knocked {
                    c.truth.knock_bar = 0.0;
                }
                c.work = 0.0;
                c.pmax = 0.0;
                c.fired = false;
                c.knocked = false;
                c.p_ivc = c.p;
                c.v_ivc = v;
                c.t_ivc = c.t;
                c.ivc_set = true;
                let fuel = c.g.f;
                c.truth.lambda = if fuel > 1.0e-12 { (c.g.a / (afr * fuel)).min(9.9) } else { 9.9 };
                c.truth.residual = (c.g.ba + c.g.bf) / m2;
                c.truth.air_kg = c.g.a;
                // Film left on the port wall still drifts in while fuel is deliberately cut. That
                // is not a misfire: a miss needs fuel that was injected for this cycle.
                c.had_fuel = fuel > 1.0e-9 && c.pulsed > 0.0 && c.truth.lambda < 1.6 && c.truth.lambda > 0.55;
                c.pulsed = 0.0;
            }
            c.last_phi = phi;

            c.torque = (c.p - p_amb) * dvdphi - m_recip * w * w * inert;
            torque += c.torque;
        }
        self.gas_torque = torque;

        for &(cyl, bar) in &knocks[..n_knocks] {
            self.counters.knock_events += 1;
            if bar > 3.0 {
                self.counters.knock_heavy += 1;
            }
            for k in 0..N_KNOCK {
                self.knock_env[k] += 0.4 * bar * self.spec.knock_dist[cyl][k];
            }
        }

        // Turbo, as a lagged boost that follows exhaust flow.
        let (p_up, t_up) = match self.spec.turbo {
            Some(tb) => {
                let want = tb.boost_max * ((self.mdot_e / tb.spool_flow).powi(2)).min(1.0);
                self.boost += (want - self.boost) * (dts / tb.lag_s).min(1.0);
                let p_up = self.spec.p_amb + self.boost;
                let t_comp = self.spec.t_amb * (1.0 + ((p_up / self.spec.p_amb).powf(0.286) - 1.0) / 0.7);
                (p_up, self.spec.t_amb + (1.0 - tb.ic_eff) * (t_comp - self.spec.t_amb))
            }
            None => (self.spec.p_amb, self.spec.t_amb),
        };

        // Manifold.
        let a_th = self.throttle_area();
        let cap = 0.5 * (p_up - self.p_man).abs() * self.spec.manifold_vol / (R * tm);
        let m_th = if p_up >= self.p_man {
            (orifice(a_th, p_up, t_up, self.p_man) * dts).min(cap)
        } else {
            -(orifice(a_th, self.p_man, tm, p_up) * dts).min(cap)
        };
        let m_leak = orifice(self.spec.air_leak, self.spec.p_amb, self.spec.t_amb, self.p_man) * dts;
        self.p_man = (self.p_man + (m_th + m_leak - man_out) * R * tm / self.spec.manifold_vol).max(2000.0);
        self.t_man = t_up + 0.12 * (self.t_cool - self.spec.t_amb);

        // Exhaust: two mixing volumes, then the sensor.
        let ex_m = ex_in.total();
        let v_ex = 0.6 * self.vd + 0.0003;
        if ex_m > 0.0 {
            let m1 = self.ex1.total().max(1.0e-9);
            self.t_exh += (ex_h / ex_m - self.t_exh) * (ex_m / m1).min(1.0);
        }
        self.t_exh += (self.spec.t_amb.max(self.t_cool) - self.t_exh) * (dts / 4.0).min(1.0);
        self.ex1.add(&ex_in);
        let nominal = self.p_exh * v_ex / (R * self.t_exh.max(250.0));
        let over1 = self.ex1.total() - nominal;
        let mut through = 0.0;
        if over1 > 0.0 {
            let g = self.ex1.take(over1);
            self.ex2.add(&g);
            through = over1;
            let over2 = self.ex2.total() - nominal;
            if over2 > 0.0 {
                self.ex2.take(over2);
            }
        }
        self.mdot_e += (through / dts - self.mdot_e) * (dts / 0.02).min(1.0);
        self.p_exh = self.spec.p_amb + self.spec.exh_k * self.mdot_e * self.mdot_e + 1.2 * self.boost;
        let lam_gas = self.ex2.lambda(afr);
        self.lam_sensor += (lam_gas - self.lam_sensor) * (dts / 0.08).min(1.0);

        // Coolant.
        let c_cool = 45.0e3 * (self.vd / 0.002).powf(0.8) + 4.0e3;
        let radiator = if self.spec.cooling_fail {
            4.0
        } else {
            8.0 + 900.0 * ((self.t_cool - 361.0) / 6.0).clamp(0.0, 1.0)
        } * (self.vd / 0.002).powf(0.8);
        let heat = 0.7 * q_wall / dts - radiator * (self.t_cool - self.spec.t_amb);
        self.t_cool += self.spec.thermal_scale * heat * dts / c_cool;
    }

    pub fn truth(&self) -> Truth {
        let mut cyl = [CylTruth::default(); 8];
        let mut work = 0.0;
        for (i, c) in self.cyl.iter().enumerate() {
            cyl[i] = c.truth;
            work += c.truth.work;
        }
        Truth {
            t_us: self.t_us,
            rpm: self.rpm(),
            theta: self.theta.rem_euclid(720.0),
            map_pa: self.p_man,
            throttle: self.etb_u,
            coolant_k: self.t_cool,
            iat_k: self.t_man,
            vbatt: self.vbatt,
            lambda_exh: self.ex2.lambda(self.spec.afr_stoich),
            boost_pa: self.boost,
            torque_ind: work / (4.0 * PI),
            torque_fric: self.fric_torque,
            fuel_kg: self.fuel_kg,
            shaft_j: self.shaft_j,
            cyl,
            counters: self.counters,
            fuel_pressure: self.fuel_p,
        }
    }
}
