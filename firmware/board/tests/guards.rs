//! The two guards for coils, and the plain duties of the switch driver.
use coldread_board::drive::{Drive, Event, What, MOST_A, NO_SPARK_REST_US, NO_SPARK_TIMES};
use coldread_board::limits::Limits;
use coldread_wire::{EcuOut, OutCmd, OutMode, N_OUT};

fn coil(on: u64, off: u64) -> EcuOut {
    let mut e = EcuOut::SILENT;
    e.out[2] = OutCmd { mode: OutMode::Drive, on_at: on, off_at: off, trip_ma: 6000, cut_on_trip: false };
    e
}

/// One charge that reaches its current after 2 ms, then a flyback of `fly` microseconds. Returns whether it closed at all.
fn charge(d: &mut Drive, on: u64, fly: u64, events: &mut Vec<Event>) -> bool {
    d.ask(&coil(on, on + 2200));
    let closed = d.run(on) & 4 != 0;
    for t in on..on + 2200 {
        d.seen(t, if closed && t >= on + 2000 { 4 } else { 0 }, 0, |e| events.push(e));
    }
    d.run(on + 2200);
    for t in on + 2200..on + 2300 + fly {
        d.seen(t, 0, if closed && t <= on + 2200 + fly { 4 } else { 0 }, |e| events.push(e));
    }
    closed
}

#[test]
fn switches_move_at_the_named_microsecond() {
    let mut d = Drive::new();
    d.ask(&coil(1000, 3200));
    assert_eq!(d.next(0), 1000);
    assert_eq!(d.run(999), 0);
    assert_eq!(d.run(1000), 4);
    assert_eq!(d.next(1000), 3200);
    assert_eq!(d.run(3199), 4);
    assert_eq!(d.run(3200), 0);
}

#[test]
fn a_test_pulse_ends_when_its_comparator_trips_and_stays_ended() {
    let mut d = Drive::new();
    let mut e = coil(1000, 4000);
    e.out[2].trip_ma = 100;
    e.out[2].cut_on_trip = true;
    d.ask(&e);
    d.run(1000);
    assert!(d.watching());
    let mut got = Vec::new();
    assert!(!d.seen(1040, 0, 0, |e| got.push(e)));
    assert!(d.seen(1041, 4, 0, |e| got.push(e)));
    assert_eq!(d.run(1041), 0);
    assert_eq!(d.run(2000), 0);
    assert_eq!(got, [Event { out: 2, what: What::Trip, us: 41 }]);
}

#[test]
fn a_runaway_current_opens_the_switch_until_the_next_window() {
    let mut d = Drive::new();
    d.ask(&coil(1000, 5000));
    d.run(1000);
    let mut amps = [0.0; N_OUT];
    amps[2] = MOST_A;
    assert!(!d.currents(&amps));
    amps[2] = MOST_A + 0.1;
    assert!(d.currents(&amps));
    assert_eq!(d.run(1500), 0);
    d.ask(&coil(9000, 11_000));
    assert_eq!(d.run(9000), 4);
    assert_eq!(d.runaways, 1);
}

#[test]
fn a_coil_without_a_spark_rests() {
    let (mut d, mut events, mut t) = (Drive::new(), Vec::new(), 1000);
    for _ in 0..NO_SPARK_TIMES {
        assert!(charge(&mut d, t, 90, &mut events));
        t += 20_000;
    }
    assert_eq!(d.rests, 1);
    assert!(!charge(&mut d, t, 90, &mut events), "it must not charge again yet");
    t += NO_SPARK_REST_US;
    assert!(charge(&mut d, t, 1500, &mut events), "then it may try once more");
    assert_eq!(events.iter().filter(|e| e.what == What::Trip).count(), NO_SPARK_TIMES as usize + 1);
}

#[test]
fn a_coil_that_sparks_now_and_then_never_rests() {
    let (mut d, mut events, mut t) = (Drive::new(), Vec::new(), 1000);
    for k in 0..200 {
        assert!(charge(&mut d, t, if k % 5 == 4 { 900 } else { 90 }, &mut events));
        t += 20_000;
    }
    assert_eq!(d.rests, 0);
}

#[test]
fn a_threshold_is_sent_again_until_the_bus_says_yes() {
    let mut l = Limits::new();
    let mut n = 0;
    while let Some(m) = l.next() {
        l.done(&m, n % 3 != 0);
        n += 1;
    }
    assert!(l.settled() && n > N_OUT);
    l.ask(&coil(0, 1));
    let m = l.next().expect("the coil's threshold changed");
    // 6 A give 2.4 V of 3.3 V: 2979 of 4096, left-aligned
    assert_eq!((m.bytes[1] as u16) << 4 | m.bytes[2] as u16 >> 4, 2979);
}
