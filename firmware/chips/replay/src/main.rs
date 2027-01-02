//! The ECU and the safety core, built for a Cortex-M7, fed with pin frames that were recorded on the PC.
//! Runs in QEMU (machine mps2-an500). `scripts/arm_check.py` records, runs and compares.
//!
//! QEMU is told to spend one virtual nanosecond on every instruction. The system timer runs at
//! 25 MHz, so one count is 40 instructions. These are instructions, not cycles: nothing here says
//! how long the real chip takes.
#![no_std]
#![no_main]

use coldread_ecu::{Ecu, Told};
use coldread_safety::Safety;
use coldread_wire::{EcuIn, EcuOut, ECU_IN_BYTES, ECU_OUT_BYTES};
use core::arch::{asm, global_asm};
use core::fmt::Write;
use core::ptr::{addr_of, addr_of_mut, read_volatile, write_volatile};

global_asm!(
    ".section .vectors, \"a\"",
    ".word _stack_top",
    ".word reset",
    ".rept 14",
    ".word fault",
    ".endr",
    ".text",
    ".thumb_func",
    ".global reset",
    "reset:",
    "ldr r0, =0xE000ED88", // let the program use the floating-point unit
    "ldr r1, [r0]",
    "orr r1, r1, #0xF00000",
    "str r1, [r0]",
    "dsb",
    "isb",
    "b {start}",
    ".thumb_func",
    ".global fault",
    "fault:",
    "b {fault}",
    start = sym start,
    fault = sym fault_rust,
);

extern "C" {
    static mut _bss: u32;
    static mut _ebss: u32;
    static mut _data: u32;
    static mut _edata: u32;
    static _data_load: u32;
}

/// A request to the emulator (Arm semihosting).
fn host(op: u32, arg: *const u32) -> i32 {
    let mut r0 = op;
    unsafe { asm!("bkpt 0xAB", inout("r0") r0, in("r1") arg) };
    r0 as i32
}

struct Console;
impl Write for Console {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        for b in s.bytes() {
            host(0x03, &b as *const u8 as *const u32);
        }
        Ok(())
    }
}

fn open(name: &[u8]) -> i32 {
    let a = [name.as_ptr() as u32, 1, name.len() as u32 - 1];
    host(0x01, a.as_ptr())
}

/// Bytes that were read.
fn read(file: i32, buf: &mut [u8]) -> usize {
    let a = [file as u32, buf.as_mut_ptr() as u32, buf.len() as u32];
    buf.len() - host(0x06, a.as_ptr()).max(0) as usize
}

fn exit(code: u32) -> ! {
    let a = [0x20026u32, code];
    host(0x20, a.as_ptr());
    loop {}
}

#[panic_handler]
fn panic(p: &core::panic::PanicInfo) -> ! {
    let _ = writeln!(Console, "panic {p}");
    exit(3)
}

extern "C" fn fault_rust() -> ! {
    let _ = writeln!(Console, "fault");
    exit(4)
}

const SYST_CSR: *mut u32 = 0xE000_E010 as *mut u32;
const SYST_RVR: *mut u32 = 0xE000_E014 as *mut u32;
const SYST_CVR: *mut u32 = 0xE000_E018 as *mut u32;
/// Timer counts since `from`, 40 instructions each.
fn since(from: u32) -> u32 {
    from.wrapping_sub(unsafe { read_volatile(SYST_CVR) }) & 0xFF_FFFF
}

static mut ECU: Option<Ecu> = None;
const FRAMES: usize = 512;
static mut BLOCK: [u8; FRAMES * ECU_IN_BYTES] = [0; FRAMES * ECU_IN_BYTES];
const PAINT: u32 = 0xC01D_4EAD;

fn hash(h: u64, bytes: &[u8]) -> u64 {
    bytes.iter().fold(h, |h, b| (h ^ *b as u64).wrapping_mul(0x0000_0100_0000_01B3))
}

/// How often a step took less than 1, 2, 4 ... thousand instructions.
const BINS: usize = 20;

unsafe extern "C" fn start() -> ! {
    let mut p = addr_of_mut!(_bss);
    while p < addr_of_mut!(_ebss) {
        write_volatile(p, 0);
        p = p.add(1);
    }
    let (mut p, mut q) = (addr_of_mut!(_data), addr_of!(_data_load));
    while p < addr_of_mut!(_edata) {
        write_volatile(p, read_volatile(q));
        p = p.add(1);
        q = q.add(1);
    }
    // Paint the free memory below the stack, to see later how deep it went.
    let here = &p as *const _ as u32;
    let floor = (addr_of!(_ebss) as u32 + 3) & !3;
    let mut a = here - 256;
    while a > floor && a > here - 1_000_000 {
        write_volatile(a as *mut u32, PAINT);
        a -= 4;
    }
    let bottom = a + 4;
    main(here, bottom)
}

#[inline(never)]
fn main(top: u32, bottom: u32) -> ! {
    unsafe {
        write_volatile(SYST_RVR, 0xFF_FFFF);
        write_volatile(SYST_CVR, 0);
        write_volatile(SYST_CSR, 5);
    }
    let file = open(b"frames.bin\0");
    if file < 0 {
        let _ = writeln!(Console, "no frames.bin");
        exit(2);
    }
    let mut head = [0u8; 16];
    read(file, &mut head);
    let f = |k: usize| f32::from_le_bytes([head[4 * k], head[4 * k + 1], head[4 * k + 2], head[4 * k + 3]]);
    let told = Told { afr_stoich: f(0), lhv: f(1), rev_ceiling: f(2), inj_flow: f(3) };
    let ecu = unsafe { (*addr_of_mut!(ECU)).insert(Ecu::new(told)) };
    let mut safety = Safety::new(told.rev_ceiling);
    let block = unsafe { &mut *addr_of_mut!(BLOCK) };
    let (mut h, mut n) = (0xCBF2_9CE4_8422_2325u64, 0u64);
    let mut out = [0u8; ECU_OUT_BYTES];
    let (mut bins, mut total, mut worst, mut worst_at, mut safety_worst) = ([0u32; BINS], 0u64, 0u32, 0u64, 0u32);
    let mut long = [(0u32, 0u64); 8];
    loop {
        let got = read(file, block) / ECU_IN_BYTES;
        for k in 0..got {
            let Some(pins) = EcuIn::decode(&block[k * ECU_IN_BYTES..(k + 1) * ECU_IN_BYTES]) else { exit(5) };
            let t = unsafe { read_volatile(SYST_CVR) };
            let asked: EcuOut = ecu.step(&pins);
            let a = since(t);
            safety.kick(ecu.heartbeat());
            let t = unsafe { read_volatile(SYST_CVR) };
            let gated = safety.gate(&pins, &asked);
            safety_worst = safety_worst.max(since(t));
            gated.encode(&mut out);
            h = hash(h, &out);
            total += a as u64;
            let mut b = 0;
            while b < BINS - 1 && (a as u64 * 40) >= 1000u64 << b {
                b += 1;
            }
            bins[b] += 1;
            if a > worst {
                worst = a;
                worst_at = n;
            }
            if a > long[7].0 {
                long[7] = (a, n);
                long.sort_unstable_by(|x, y| y.0.cmp(&x.0));
            }
            n += 1;
        }
        if got < FRAMES {
            break;
        }
    }
    let mut deep = bottom;
    while deep < top && unsafe { read_volatile(deep as *const u32) } == PAINT {
        deep += 4;
    }
    let _ = write!(Console, "{{\"hash\":\"{h:016x}\",\"frames\":{n},\"ecu_bytes\":{},\"safety_bytes\":{},\"stack_bytes\":{},\"mean_instructions\":{},\"worst_instructions\":{},\"worst_at\":{worst_at},\"safety_worst_instructions\":{},\"under_thousands\":[",
        core::mem::size_of::<Ecu>(), core::mem::size_of::<Safety>(), top - deep, total * 40 / n.max(1), worst as u64 * 40, safety_worst * 40);
    for (k, b) in bins.iter().enumerate() {
        let _ = write!(Console, "{}{b}", if k > 0 { "," } else { "" });
    }
    let _ = write!(Console, "],\"longest\":[");
    for (k, (a, at)) in long.iter().enumerate() {
        let _ = write!(Console, "{}[{},{at}]", if k > 0 { "," } else { "" }, *a as u64 * 40);
    }
    let _ = writeln!(Console, "]}}");
    exit(0)
}
