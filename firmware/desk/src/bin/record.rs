//! Writes down every pin frame of one session, so that the same session can be replayed on another processor.
//!
//!   record <development engine number> <seconds> <file> [level 1, 2 or 3]
//!
//! The file starts with the four numbers the ECU is told. Prints a hash of every answer the ECU and the safety core gave.
use coldread_desk::Hash;
use coldread_rig::{told_for, Rig};
use coldread_wire::{ECU_IN_BYTES, ECU_OUT_BYTES};
use engines_dev::{dev_engine, Level, Options};
use std::io::Write;

fn main() -> std::io::Result<()> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let [seed, seconds, file, rest @ ..] = &a[..] else { panic!("record <engine> <seconds> <file> [level]") };
    let seed: u64 = seed.parse().expect("a number");
    let ticks = (seconds.parse::<f64>().expect("seconds") / 50.0e-6) as u64;
    let level = match rest.first().map(|s| s.as_str()) {
        Some("1") => Level::One,
        Some("2") => Level::Two,
        _ => Level::Three,
    };
    let spec = dev_engine(seed, Options { level, start_c: 20.0 });
    let (label, cylinders, told) = (spec.label.clone(), spec.n_cyl, told_for(&spec));
    let mut f = std::io::BufWriter::with_capacity(1 << 20, std::fs::File::create(file)?);
    for x in [told.afr_stoich, told.lhv, told.rev_ceiling, told.inj_flow] {
        f.write_all(&x.to_le_bytes())?;
    }
    let mut rig = Rig::new(spec, seed);
    let (mut h, mut pins, mut out) = (Hash::default(), [0u8; ECU_IN_BYTES], [0u8; ECU_OUT_BYTES]);
    let mut phases = Vec::new();
    for k in 0..ticks {
        rig.last_in.encode(&mut pins);
        f.write_all(&pins)?;
        let running = rig.ecu.phase == coldread_ecu::Phase::Running;
        rig.human.pedal = if running && rig.time_s() > 30.0 { 1.0 } else { 0.0 };
        rig.tick();
        rig.last_out.encode(&mut out);
        h.add(&out);
        let p = format!("{:?}", rig.ecu.phase);
        if phases.last().map_or(true, |(_, q)| *q != p) {
            phases.push((k, p));
        }
    }
    f.flush()?;
    let list: Vec<String> = phases.iter().map(|(k, p)| format!("[{k},\"{p}\"]")).collect();
    println!("{{\"engine\":{seed},\"label\":\"{label}\",\"cylinders\":{cylinders},\"frames\":{ticks},\"hash\":\"{:016x}\",\"phases\":[{}]}}", h.0, list.join(","));
    Ok(())
}
