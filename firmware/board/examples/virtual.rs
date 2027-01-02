//! Starts development engines through the virtual board and, next to it, through ideal wires.
//!   cargo run --offline --release -p coldread-board --example virtual -- 60 > docs/results/board.json
#[path = "../tests/bench/mod.rs"]
mod bench;
use bench::Bench;
use coldread_ecu::Phase;
use coldread_rig::{judge, Outcome, Rig};
use engines_dev::{dev_engine, Level, Options};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

fn main() {
    let n: u64 = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(60);
    let (next, done) = (AtomicU64::new(0), Mutex::new(Vec::new()));
    std::thread::scope(|s| {
        for _ in 0..4 {
            s.spawn(|| loop {
                let seed = next.fetch_add(1, Ordering::Relaxed);
                if seed >= n {
                    break;
                }
                let spec = dev_engine(seed, Options { level: Level::Three, start_c: 20.0 });
                let label = spec.label.clone();
                let mut plain = Rig::new(spec.clone(), seed);
                while plain.time_s() < 40.0 && plain.ecu.phase != Phase::Refused {
                    plain.tick();
                }
                let mut b = Bench::new(spec, seed);
                let through = b.session(40.0);
                let wrong: Vec<String> = { b.outcome(); judge(&b.rig).what_is_wrong };
                done.lock().unwrap().push((seed, label, judge(&plain).outcome, through, b.drive.runaways, b.drive.rests, b.longest_frame, b.guard.core.trips, format!("{:?} {wrong:?}", b.ecu.refusal)));
            });
        }
    });
    let mut all = done.into_inner().unwrap();
    all.sort_by_key(|x| x.0);
    for a in &all {
        if a.2 != a.3 || a.4 > 0 || a.5 > 0 {
            eprintln!("{} {}: ideal wires {:?}, board {:?}, runaways {}, rests {}, {:?} {}", a.0, a.1, a.2, a.3, a.4, a.5, a.7, a.8);
        }
    }
    let count = |f: &dyn Fn(&Outcome) -> bool, board: bool| all.iter().filter(|a| f(if board { &a.3 } else { &a.2 })).count();
    let row = |board: bool| format!("{{\"correct\":{},\"wrong\":{},\"refused\":{},\"unfinished\":{}}}", count(&|o| *o == Outcome::Correct, board), count(&|o| *o == Outcome::Wrong, board), count(&|o| *o == Outcome::Refused, board), count(&|o| *o == Outcome::Unfinished, board));
    println!("{{\"command\":\"cargo run --offline --release -p coldread-board --example virtual -- {n}\",\"simulated\":true,\"engines\":{n},\"ideal_wires\":{},\"through_the_board\":{},\"ended_differently\":{},\"runaway_cuts\":{},\"rests\":{},\"longest_frame_bytes\":{}}}",
        row(false), row(true), all.iter().filter(|a| a.2 != a.3).count(), all.iter().map(|a| a.4).sum::<u32>(), all.iter().map(|a| a.5).sum::<u32>(), all.iter().map(|a| a.6).max().unwrap_or(0));
}
