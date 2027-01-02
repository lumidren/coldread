//! The frozen ECU and the frozen safety core start hidden engines through the virtual board.
mod bench;
use bench::Bench;
use coldread_rig::{judge, Outcome, Rig};
use engines_dev::{dev_engine, Level, Options};
use hidden_engine::EngineSpec;

fn spec(seed: u64) -> EngineSpec {
    dev_engine(seed, Options { level: Level::Three, start_c: 20.0 })
}

#[test]
fn engines_end_as_they_do_on_ideal_wires() {
    for seed in [0, 4, 9, 15] {
        let mut plain = Rig::new(spec(seed), seed);
        plain.run(25.0);
        let mut b = Bench::new(spec(seed), seed);
        assert_eq!(b.session(25.0), judge(&plain).outcome, "engine {seed}");
        assert_eq!(b.outcome(), Outcome::Correct, "engine {seed}");
        assert_eq!(b.guard.core.trips.watchdog + b.guard.core.trips.coil_on_time, 0);
        assert!(b.guard.stuck.is_none());
    }
}

/// Why the board was changed: with the amplifier resting at ground, one-percent resistors hide what hangs on a wire.
#[test]
fn an_amplifier_that_rests_at_ground_misreads_wires() {
    let misread = |rest_v: f32| {
        (0..6)
            .map(|seed| {
                let mut b = Bench::new(spec(seed), seed);
                b.rest_v = rest_v;
                b.session(1.7);
                b.outcome();
                judge(&b.rig).what_is_wrong.iter().filter(|w| w.starts_with("output")).count()
            })
            .sum::<usize>()
    };
    assert_eq!(misread(1.0), 0);
    assert!(misread(0.0) > 0);
}

/// Until the wire test is over, and until its own count of the teeth agrees three times, the safety core lets nothing work.
#[test]
fn a_dead_clever_half_means_everything_off() {
    let mut b = Bench::new(spec(0), 0);
    assert_eq!(b.session(20.0), Outcome::Correct);
    assert!(b.hands().gate_supply && b.hands().permissions != 0);
    b.frozen = true;
    for _ in 0..45 {
        b.tick();
    }
    assert_eq!((b.hands().gate_supply, b.hands().permissions), (false, 0));
}

#[test]
fn a_switch_that_failed_closed_drops_the_main_relay() {
    let mut b = Bench::new(spec(0), 0);
    b.session(20.0);
    assert!(b.hands().relay && b.guard.stuck.is_none());
    b.welded = Some((6, 1.2));
    for _ in 0..250 {
        b.tick();
    }
    assert_eq!(b.guard.stuck, Some(6));
    assert!(!b.hands().relay && !b.hands().gate_supply);
    b.welded = None;
    b.tick();
    assert!(!b.hands().relay, "it stays off until the power is taken away");
}
