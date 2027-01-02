//! What happens to the engine when the processor needs time to think.
//!   cargo run --offline --release -p coldread-rig --example late -- 40 > docs/results/late.json
//!
//! On the PC every step of the ECU is instant. On the chip a few steps take much longer than the 50 us between two
//! frames of pins. The firmware then goes on collecting frames, and the ECU works through them late. Here the same
//! thing is done in simulation: a step costs instructions (counted by scripts/arm_check.py on an emulated Cortex-M7),
//! an instruction costs clock cycles (not known, so several guesses are tried), and the answers arrive that much later.
//! The safety core is another processor: it is never late, and it sees the ECU go silent.
//! Development engines, simulated.
use coldread_ecu::{Ecu, Phase};
use coldread_rig::{judge, told_for, Harness, Noise, Outcome, Rig};
use coldread_safety::Safety;
use coldread_wire::{EcuIn, EcuOut};
use engines_dev::{dev_engine, Level, Options};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

/// Instructions, rounded up from what arm_check.py saw: the mean of an ordinary step, the longest decision, and the one
/// step that works out the layout of the engine, by the number of cylinders.
const STEP: f64 = 3_500.0;
const DECISION: f64 = 200_000.0;
const LAYOUT: [f64; 9] = [0.0, 8.0e6, 12.0e6, 22.0e6, 22.0e6, 42.0e6, 60.0e6, 80.0e6, 100.0e6];
const CLOCK_MHZ: f64 = 600.0;

struct Run {
    outcome: Outcome,
    tdc_worst: f64,
    started_s: f64,
    deepest: usize,
    watchdog: u32,
    misfires: u64,
    kickbacks: u64,
    alive: bool,
}

/// `per` is clock cycles per instruction. Zero means no delay at all.
fn run(seed: u64, per: f64) -> Run {
    let spec = dev_engine(seed, Options { level: Level::Three, start_c: 20.0 });
    let (told, layout) = (told_for(&spec), LAYOUT[spec.n_cyl]);
    // The rig keeps the engine, the key and the judge. Its own ECU is moved out, and the finished one is put back.
    let mut rig = Rig::new(spec, seed);
    rig.harness = Harness::new(seed, Noise::default());
    let (mut ecu, mut safety) = (Box::new(Ecu::new(told)), Safety::new(told.rev_ceiling));
    let mut waiting: VecDeque<EcuIn> = VecDeque::new();
    let (mut asked, mut coming) = (EcuOut::SILENT, None::<(f64, EcuOut, u32)>);
    let (mut free_at, mut deepest, mut started) = (0.0f64, 0usize, f64::NAN);
    let (mut cranking, mut tries, mut carried, mut still, mut crank_from) = (false, 0, 0u32, 0u32, 0.0);
    let mut token = 0u32;
    for k in 0..(50.0 / 50.0e-6) as u64 {
        let now = k as f64 * 50.0;
        waiting.push_back(rig.last_in);
        // Everything the ECU can finish before the next frame.
        loop {
            if let Some((done, out, t)) = coming {
                if done > now + 50.0 && per > 0.0 {
                    break;
                }
                asked = out;
                token = t;
                coming = None;
            }
            let Some(pins) = waiting.pop_front() else { break };
            let (phase, decisions) = (ecu.phase, ecu.futures.stats.decisions);
            let out = ecu.step(&pins);
            let mut cost = STEP;
            if phase == Phase::Turning && ecu.phase != Phase::Turning {
                cost = layout;
            } else if ecu.futures.stats.decisions != decisions {
                cost = DECISION;
            }
            free_at = free_at.max(now) + cost * per / CLOCK_MHZ;
            coming = Some((free_at, out, ecu.heartbeat()));
        }
        deepest = deepest.max(waiting.len());
        safety.kick(token);
        let cmd = safety.gate(&rig.last_in, &asked);
        let to_engine = rig.harness.to_engine(&cmd);
        rig.human.cranking = cranking;
        rig.human.pedal = if ecu.phase == Phase::Running && now > 35.0e6 { 0.5 } else { 0.0 };
        let raw = rig.engine.step(&to_engine, &rig.human);
        rig.last_in = rig.harness.to_ecu(&raw);
        // The person with the key: lets go when the engine has caught, tries again after a stall, three times in all.
        let rpm = rig.engine.rpm();
        if cranking {
            carried = if rpm > 480.0 { carried + 1 } else { 0 };
            cranking = carried <= 6000 && now - crank_from <= 20.0e6;
        } else {
            still = if ecu.phase == Phase::Stopped && rpm < 20.0 { still + 1 } else { 0 };
            if (tries == 0 && ecu.phase == Phase::WaitCrank) || (tries > 0 && tries < 3 && still > 20_000) {
                cranking = true;
                tries += 1;
                (crank_from, carried, still) = (now, 0, 0);
            }
        }
        if started.is_nan() && ecu.phase == Phase::Running {
            started = now * 1.0e-6;
        }
        if ecu.phase == Phase::Refused {
            break;
        }
    }
    rig.ecu = *ecu;
    let v = judge(&rig);
    let c = rig.engine.truth().counters;
    Run {
        outcome: v.outcome,
        tdc_worst: v.tdc_err.iter().fold(0.0f64, |a, b| a.max(b.abs())),
        started_s: started,
        deepest,
        watchdog: safety.trips.watchdog,
        misfires: c.misfires,
        kickbacks: c.kickbacks,
        alive: rig.ecu.phase == Phase::Running,
    }
}

fn main() {
    let n: u64 = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(40);
    let guesses = [0.0, 1.0, 1.5, 2.0, 3.0];
    let next = AtomicU64::new(0);
    let done: Mutex<Vec<(u64, usize, Run)>> = Mutex::new(Vec::new());
    std::thread::scope(|s| {
        for _ in 0..4 {
            s.spawn(|| loop {
                let j = next.fetch_add(1, Ordering::Relaxed);
                let (seed, g) = (j / guesses.len() as u64, (j % guesses.len() as u64) as usize);
                if seed >= n {
                    break;
                }
                let r = run(seed, guesses[g]);
                done.lock().unwrap().push((seed, g, r));
            });
        }
    });
    let all = done.into_inner().unwrap();
    let mut rows = Vec::new();
    for (g, per) in guesses.iter().enumerate() {
        let r: Vec<&Run> = all.iter().filter(|x| x.1 == g).map(|x| &x.2).collect();
        let count = |o: Outcome| r.iter().filter(|x| x.outcome == o).count();
        let changed: Vec<String> = {
            let mut v: Vec<u64> = all.iter().filter(|x| x.1 == g && all.iter().any(|y| y.0 == x.0 && y.1 == 0 && y.2.outcome != x.2.outcome)).map(|x| x.0).collect();
            v.sort();
            v.iter().map(|x| x.to_string()).collect()
        };
        let mut starts: Vec<f64> = r.iter().map(|x| x.started_s).filter(|x| x.is_finite()).collect();
        starts.sort_by(|a, b| a.total_cmp(b));
        rows.push(format!(
            "{{\"cycles_per_instruction\":{per:.1},\"correct\":{},\"wrong\":{},\"refused\":{},\"unfinished\":{},\"running_at_the_end\":{},\"median_start_s\":{:.2},\"worst_tdc_deg\":{:.2},\"deepest_queue_frames\":{},\"watchdog_trips\":{},\"misfires\":{},\"kickbacks\":{},\"engines_that_ended_differently\":[{}]}}",
            count(Outcome::Correct), count(Outcome::Wrong), count(Outcome::Refused), r.len() - count(Outcome::Correct) - count(Outcome::Wrong) - count(Outcome::Refused),
            r.iter().filter(|x| x.alive).count(), starts.get(starts.len() / 2).copied().unwrap_or(f64::NAN),
            r.iter().filter(|x| x.outcome == Outcome::Correct).fold(0.0f64, |a, x| a.max(x.tdc_worst)), r.iter().map(|x| x.deepest).max().unwrap_or(0),
            r.iter().map(|x| x.watchdog as u64).sum::<u64>(), r.iter().map(|x| x.misfires).sum::<u64>(), r.iter().map(|x| x.kickbacks).sum::<u64>(), changed.join(",")));
    }
    println!("{{\"command\":\"cargo run --offline --release -p coldread-rig --example late -- {n}\",\"simulated\":true,\"engines\":{n},\"instructions\":{{\"step\":{STEP:.0},\"decision\":{DECISION:.0},\"layout\":{LAYOUT:?}}},\"rows\":[\n{}\n]}}", rows.join(",\n"));
}
