//! DOUBLE's side of the desk rig, and the referee.
//!
//!   desk [development engine number] [seconds]
//!
//! Starts COLDREAD's firmware as a separate process and plays the engine to it over a socket that
//! carries pin frames and nothing else. Then runs the same engine with both halves in one process
//! and compares a hash of every frame. If they match, the socket is all the two ever shared.
use coldread_desk::{receive, send, Hash, Key};
use coldread_rig::{judge, told_for, Harness, Noise, Rig};
use coldread_wire::{EcuOut, ECU_IN_BYTES, ECU_OUT_BYTES};
use engines_dev::{dev_engine, Level, Options};
use hidden_engine::{Engine, Human};
use std::net::TcpListener;
use std::process::Command;

fn main() -> std::io::Result<()> {
    let a: Vec<f64> = std::env::args().skip(1).filter_map(|x| x.parse().ok()).collect();
    let seed = a.first().copied().unwrap_or(2.0) as u64;
    let ticks = (a.get(1).copied().unwrap_or(25.0) / 50.0e-6) as u64;
    let spec = dev_engine(seed, Options { level: Level::Two, start_c: 85.0 });
    let told = told_for(&spec);

    let listener = TcpListener::bind("127.0.0.1:0")?;
    let port = listener.local_addr()?.port();
    let fw = std::env::current_exe()?.with_file_name(format!("coldread-fw{}", std::env::consts::EXE_SUFFIX));
    let mut child = Command::new(fw).args([port as f32, told.afr_stoich, told.lhv, told.rev_ceiling, told.inj_flow].map(|x| format!("{x:?}"))).spawn()?;
    let (mut wire, _) = listener.accept()?;
    wire.set_nodelay(true)?;

    let (mut engine, mut harness, mut human, mut key, mut split) = (Engine::new(spec.clone(), seed), Harness::new(seed, Noise::default()), Human::default(), Key::default(), Hash::default());
    let t0 = std::time::Instant::now();
    let mut t_us = 0;
    let mut out = [0u8; ECU_IN_BYTES];
    for _ in 0..ticks {
        let b = receive::<ECU_OUT_BYTES>(&mut wire)?;
        split.add(&b);
        let cmd = harness.to_engine(&EcuOut::decode(&b).expect("a well-formed frame"));
        human.cranking = key.cranking(t_us, engine.rpm());
        let raw = engine.step(&cmd, &human);
        t_us = raw.t;
        harness.to_ecu(&raw).encode(&mut out);
        split.add(&out);
        send(&mut wire, &out)?;
    }
    let _ = receive::<ECU_OUT_BYTES>(&mut wire);
    drop(wire);
    child.wait()?;
    let wall = t0.elapsed().as_secs_f64();

    let (mut rig, mut key, mut joined) = (Rig::new(spec, seed), Key::default(), Hash::default());
    rig.auto_key = false;
    let mut buf = [0u8; ECU_OUT_BYTES];
    for _ in 0..ticks {
        rig.human.cranking = key.cranking(rig.last_in.t, rig.engine.rpm());
        rig.tick();
        rig.last_out.encode(&mut buf);
        joined.add(&buf);
        rig.last_in.encode(&mut out);
        joined.add(&out);
    }
    println!("DOUBLE played:     {}", rig.engine.spec().label);
    println!("Judged:            {:?}", judge(&rig).outcome);
    println!("Two processes {:016x}, one process {:016x}, {} frames each way, {:.0} s of engine in {:.0} s", split.0, joined.0, ticks, ticks as f64 * 50.0e-6, wall);
    if split.0 != joined.0 {
        println!("DIFFERENT: something other than the wires connects the two halves");
        std::process::exit(1);
    }
    println!("identical");
    Ok(())
}
