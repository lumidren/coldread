# Firmware

**Not finished.** No program for the real chips exists yet, and nothing here has run on one. What exists is the part that can be proved without them.

| Part | State |
|---|---|
| ECU and safety core, built for the chips | builds, and gives the same answers as the PC on an emulated chip |
| Board layer (`firmware/board`): converter counts, shift registers, switches, guards, queue | written, tested against hidden engines |
| Chip layer: clocks, timers, buses, interrupts of the Teensy and the Pico | not written |
| Timing and behaviour on real chips | not known |

## The same answers on ARM

`scripts/arm_check.py` records every pin frame of a session on the PC and plays it to the ARM build on an emulated Cortex-M7 (QEMU). <!--n:arm:engines:d-->9<!--/n--> development engines, <!--n:arm:steps:d-->8,100,000<!--/n--> steps, <!--n:arm:different:d-->0<!--/n--> answers different, compared bit by bit.

It also counts instructions. They are not time:

- an ordinary step: <!--n:arm:mean_instructions_low:d-->2,134<!--/n--> to <!--n:arm:mean_instructions_high:d-->2,880<!--/n--> on average;
- the longest step but one: <!--n:arm:second_longest_instructions:d-->189,560<!--/n-->;
- **one step in every start: up to <!--n:arm:longest_instructions:d-->96,409,040<!--/n-->.** That is where the ECU works out the layout of the engine.

A step has 50 microseconds, which is 30,000 clock cycles. On the PC nobody noticed.

## Living with the long step

The ECU is frozen, so the firmware has to wait for it. The pins go on being read 20,000 times a second and wait in a queue, and the ECU works through them afterwards. Nothing is being fired at that moment: the starter is turning the engine. The safety core hears no heartbeat, opens everything, and lets go again when the ECU is back.

Does the engine still start? <!--n:late:engines:d-->60<!--/n--> development engines, simulated, with the instruction counts above. How many clock cycles one instruction takes is not known. The compiler's model of the chip puts the busiest loops between 1.0 and 1.4, without the memory:

| Cycles per instruction | Correct | Wrong | Refused | Not finished | Longest queue, frames |
|---|---|---|---|---|---|
| no delay | <!--n:late:rows.0.correct:d-->55<!--/n--> | <!--n:late:rows.0.wrong:d-->0<!--/n--> | <!--n:late:rows.0.refused:d-->5<!--/n--> | <!--n:late:rows.0.unfinished:d-->0<!--/n--> | <!--n:late:rows.0.deepest_queue_frames:d-->0<!--/n--> |
| <!--n:late:rows.1.cycles_per_instruction:1-->1.0<!--/n--> | <!--n:late:rows.1.correct:d-->55<!--/n--> | <!--n:late:rows.1.wrong:d-->0<!--/n--> | <!--n:late:rows.1.refused:d-->5<!--/n--> | <!--n:late:rows.1.unfinished:d-->0<!--/n--> | <!--n:late:rows.1.deepest_queue_frames:d-->3,332<!--/n--> |
| <!--n:late:rows.2.cycles_per_instruction:1-->1.5<!--/n--> | <!--n:late:rows.2.correct:d-->55<!--/n--> | <!--n:late:rows.2.wrong:d-->0<!--/n--> | <!--n:late:rows.2.refused:d-->5<!--/n--> | <!--n:late:rows.2.unfinished:d-->0<!--/n--> | <!--n:late:rows.2.deepest_queue_frames:d-->4,998<!--/n--> |
| <!--n:late:rows.3.cycles_per_instruction:1-->2.0<!--/n--> | <!--n:late:rows.3.correct:d-->54<!--/n--> | <!--n:late:rows.3.wrong:d-->0<!--/n--> | <!--n:late:rows.3.refused:d-->5<!--/n--> | <!--n:late:rows.3.unfinished:d-->1<!--/n--> | <!--n:late:rows.3.deepest_queue_frames:d-->6,665<!--/n--> |
| <!--n:late:rows.4.cycles_per_instruction:1-->3.0<!--/n--> | <!--n:late:rows.4.correct:d-->53<!--/n--> | <!--n:late:rows.4.wrong:d-->0<!--/n--> | <!--n:late:rows.4.refused:d-->5<!--/n--> | <!--n:late:rows.4.unfinished:d-->2<!--/n--> | <!--n:late:rows.4.deepest_queue_frames:d-->9,998<!--/n--> |

A frame is at most <!--n:board:longest_frame_bytes:d-->72<!--/n--> bytes, so the queue fits in the second memory bank of the Teensy (512 KB) up to about 2 cycles per instruction. If it ever overflows, the ECU loses the crank and stops the engine.

## Through the board

`firmware/board` turns what the chips say into what the ECU expects, and back. It has no register address and no unsafe code, so it runs on a PC. There a hidden engine hangs on a virtual board: converter counts, shift register bits, edge times, resistors one percent off, gates that need both keys. Nothing else reaches the ECU.

<!--n:board:engines:d-->60<!--/n--> development engines, simulated: <!--n:board:through_the_board.correct:d-->55<!--/n--> correct, <!--n:board:through_the_board.wrong:d-->0<!--/n--> wrong, <!--n:board:through_the_board.refused:d-->5<!--/n--> refused. On ideal wires: <!--n:board:ideal_wires.correct:d-->55<!--/n-->, <!--n:board:ideal_wires.wrong:d-->0<!--/n-->, <!--n:board:ideal_wires.refused:d-->5<!--/n-->. <!--n:board:ended_differently:d-->0<!--/n--> ended differently. The delays above and the virtual board were tried apart, not together.

The pin tables are written by `hardware/tools/firmware_pins.py` from the netlist. A test follows the wires a second time from the printed page `hardware/PINOUT.md`.

## Guards that are new

The ECU and the safety core are frozen. These sit beside them and can only switch things off:

- A coil that passes 7 A is opened. Its core has saturated. It cut <!--n:board:runaway_cuts:d-->304<!--/n--> charges in the <!--n:board:engines:d-->60<!--/n--> runs above, and no run ended worse for it.
- A coil that was fully charged and then showed almost no flyback, six times running, had no spark. Its output rests for three seconds ([why](../hardware/HEAT.md)).
- A switch that carries current although nobody commands it is broken. The main relay falls and stays down.

## What writing it found on the board

- The amplifier of the wire test rested at ground. Dividers of one percent would have pushed it below, and it cannot go there. Loads were misread in simulation. It now rests at 1 V, and the firmware takes each output's own zero first.
- The flyback comparator tripped at 1.29 times the battery, close to the lowest voltage a burning spark gives. It is 1.09 now.

Both are in [hardware/decisions.md](../hardware/decisions.md), H19.

## Next

1. The chip layer for the Teensy and for the Pico.
2. The board layer and the delays together, in one simulation.
3. A Teensy on a desk: how long the long step really takes. It needs no board.
