# The operation budget

The futures engine must finish before the next spark. On a laptop it always would, and that would prove nothing. So time is not measured with a clock. Every step of the internal model has a fixed cost in estimated processor cycles, the planner adds them up, and it stops when the next rollout would pass a fixed budget. The count is the same on any host.

Real chip timing is **pending**. Nothing below has been measured on a Teensy.

## The processor

Teensy 4.1 plug-in module: NXP i.MX RT1062, Arm Cortex-M7, 600 MHz, hardware floating point. Sources for every figure are in [research/processor-facts.md](research/processor-facts.md).

## Cost of one model step

One call of `Model::step_with` (`crates/ecu/src/model.rs`), counted by hand from the code:

| Operation | Count | Cycles each | Why that figure |
|---|---|---|---|
| Single-precision add, subtract, multiply | <!--n:budget:add_mul_ops:d-->70<!--/n--> | <!--n:budget:add_mul_cycles:d-->3<!--/n--> | Result latency in the LLVM and GCC models of this core. Arm publishes no figure. |
| Divide | <!--n:budget:div_ops:d-->6<!--/n--> | <!--n:budget:div_cycles:d-->18<!--/n--> | The compiler models say 16. Two more are added. |
| Square root | <!--n:budget:sqrt_ops:d-->2<!--/n--> | <!--n:budget:sqrt_cycles:d-->17<!--/n--> | The compiler models say 16. One more is added. |
| Error function (knock probability) | <!--n:budget:erf_ops:d-->1<!--/n--> | <!--n:budget:erf_cycles:d-->150<!--/n--> | `libm` software routine, estimated. Not measured. |

That sums to <!--n:budget:sum_cycles:d-->502<!--/n-->. It is then multiplied by <!--n:budget:overhead:d-->2<!--/n--> for loads, stores, branches and the call itself:

**<!--n:budget:step_cycles:d-->1,004<!--/n--> estimated cycles per model step** (`STEP_CYCLES`).

No credit is taken for the core running two instructions per cycle, which PJRC says it does 40 to 50 % of the time in integer work.

## The budget

The time available is the shortest gap between two sparks the engine can have: 120 / (cylinders x rev ceiling) seconds. The cylinder count is the one COLDREAD found; the rev ceiling is the one it was told.

**budget = shortest firing interval x <!--n:budget:clock_mhz:d-->600<!--/n--> MHz / <!--n:budget:safety:d-->8<!--/n-->**

The division is the safety margin. The rest of the interval is left for everything else: crank decoding, scheduling, the black box, and the error in the table above.

| Engine | Shortest interval, ms | Budget, cycles | Model steps that fit | One decision: futures run, firings ahead, cycles used |
|---|---|---|---|---|
| 1 cylinder, 6500 rpm | <!--n:budget:c1.interval_ms:1-->18.5<!--/n--> | <!--n:budget:c1.budget_cycles:d-->1,384,615<!--/n--> | <!--n:budget:c1.steps_that_fit:d-->1,379<!--/n--> | <!--n:budget:c1.futures_evaluated:d-->25<!--/n-->, <!--n:budget:c1.horizon:d-->4<!--/n-->, <!--n:budget:c1.cycles_used:d-->100,400<!--/n--> |
| 4 cylinders, 6500 rpm | <!--n:budget:c4.interval_ms:1-->4.6<!--/n--> | <!--n:budget:c4.budget_cycles:d-->346,153<!--/n--> | <!--n:budget:c4.steps_that_fit:d-->344<!--/n--> | <!--n:budget:c4.futures_evaluated:d-->25<!--/n-->, <!--n:budget:c4.horizon:d-->8<!--/n-->, <!--n:budget:c4.cycles_used:d-->200,800<!--/n--> |
| 8 cylinders, 6500 rpm | <!--n:budget:c8.interval_ms:1-->2.3<!--/n--> | <!--n:budget:c8.budget_cycles:d-->173,076<!--/n--> | <!--n:budget:c8.steps_that_fit:d-->172<!--/n--> | <!--n:budget:c8.futures_evaluated:d-->14<!--/n-->, <!--n:budget:c8.horizon:d-->12<!--/n-->, <!--n:budget:c8.cycles_used:d-->168,672<!--/n--> |
| 8 cylinders, 8000 rpm | <!--n:budget:c8_fast.interval_ms:1-->1.9<!--/n--> | <!--n:budget:c8_fast.budget_cycles:d-->140,625<!--/n--> | <!--n:budget:c8_fast.steps_that_fit:d-->140<!--/n--> | <!--n:budget:c8_fast.futures_evaluated:d-->11<!--/n-->, <!--n:budget:c8_fast.horizon:d-->12<!--/n-->, <!--n:budget:c8_fast.cycles_used:d-->132,528<!--/n--> |

The last column is one real planning call per row, made by `coldread-bench budget`. A single cylinder has time for the whole fan. Eight cylinders do not: their fan is cut short by the budget, nearest candidates first.

## What happens when it does not fit

- Candidates are tried nearest first: "change nothing", then small moves, then large ones. If the budget runs out the fan is **truncated** and the best of what was tried is used. This is counted.
- If not even "change nothing" fits, the **last safe answer** is used. This is a missed deadline. It is counted.

Measured on the development engines (simulated), Level 1:

- Missed deadlines: <!--n:level1:missed_deadlines:d-->0<!--/n--> in <!--n:level1:decisions:d-->88,224<!--/n--> decisions.
- Share of decisions with a truncated fan: <!--n:level1:truncated_share:pct1-->0.0 %<!--/n-->.
- Largest share of the budget any decision used, median over engines: <!--n:level1:budget_use_max.median:pct-->58 %<!--/n-->.

Engines with more cylinders have less time and get a truncated fan much more often. Those numbers are in the Level 2 results.

## What is not counted

The top-dead-centre fit (`rhythm.rs`) is about ten million floating-point operations. It runs once, while the starter is turning the engine and nothing is being fired, so it is not on the per-spark path and has no budget here. On the chip it would take a fraction of a second in the background. That, too, is pending measurement.
