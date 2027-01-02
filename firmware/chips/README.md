# Programs for the real chips

A workspace of its own, because it needs the ARM targets. The main workspace builds without it.

```
rustup target add thumbv7em-none-eabihf thumbv8m.main-none-eabihf
python3 scripts/arm_check.py          # needs qemu-system-arm
```

- `replay`: the ECU and the safety core on an emulated Cortex-M7, fed with pin frames recorded on the PC. Every answer must be the same.

The programs that drive the chips of the board are not here yet. What they will call is in `firmware/board`. See [docs/firmware.md](../../docs/firmware.md).
