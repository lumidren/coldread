//! COLDREAD's side of the desk rig. It is given four numbers and a socket that carries pins.
//! It cannot name an engine: this program does not know that `hidden-engine` exists.
//!
//!   coldread-fw <port> <afr> <lhv> <rev ceiling> <injector flow kg/s>
use coldread_desk::{receive, send};
use coldread_ecu::{Ecu, Told};
use coldread_safety::Safety;
use coldread_wire::{EcuIn, EcuOut, ECU_IN_BYTES, ECU_OUT_BYTES};
use std::net::TcpStream;

fn main() -> std::io::Result<()> {
    let a: Vec<f32> = std::env::args().skip(1).filter_map(|x| x.parse().ok()).collect();
    let [port, afr, lhv, ceiling, flow] = a[..] else { panic!("coldread-fw <port> <afr> <lhv> <rev ceiling> <injector flow>") };
    let mut wire = TcpStream::connect(("127.0.0.1", port as u16))?;
    wire.set_nodelay(true)?;
    let mut ecu = Box::new(Ecu::new(Told { afr_stoich: afr, lhv, rev_ceiling: ceiling, inj_flow: flow }));
    let mut safety = Safety::new(ceiling);
    let mut pins = EcuIn::QUIET;
    let mut buf = [0u8; ECU_OUT_BYTES];
    loop {
        let asked: EcuOut = ecu.step(&pins);
        safety.kick(ecu.heartbeat());
        safety.gate(&pins, &asked).encode(&mut buf);
        send(&mut wire, &buf)?;
        // The other side hanging up is how a session ends.
        let Ok(b) = receive::<ECU_IN_BYTES>(&mut wire) else { break };
        let Some(p) = EcuIn::decode(&b) else { break };
        pins = p;
    }
    let n = ecu.n_cyl;
    println!("COLDREAD believes: {:?}, {} cylinders, wheel {}-{}, coils {:?}, injectors {:?}, confirmed {}", ecu.phase, n, ecu.crank.slots, ecu.crank.missing, &ecu.coil_of[..n], &ecu.inj_of[..n], ecu.confirmed);
    Ok(())
}
