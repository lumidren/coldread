# The demo server's API

`cargo run --offline --release -p coldread-app` serves this folder and the JSON below on `http://127.0.0.1:4747` (or `--port N`). Local only. Everything is computed live from a running ECU and a simulated engine. Nothing is scripted.

All `POST` bodies are small flat JSON objects. All replies are JSON.

## What the person at the bench does

| Call | Body | Effect |
|---|---|---|
| `GET /api/design` | | The engine being invented, plus `layouts` (the allowed layout names) and `hidden`. |
| `POST /api/design` | any of `layout`, `cyl_cc` (40..900), `cr` (7..13.5), `burn` (35..70, lower burns faster), `octane` (87..102), `wheel_slots` (8..120), `wheel_missing` (0..3), `cam` (bool), `map_bar` (1, 2.5 or 3), `start_c` (-20..95), `shuffle` (bool), `seed` (int), `turbo` (bool), `extras` (bool: adds an oil pressure sender, a battery-voltage wire, a fan relay and a clutch switch to the loom) | Changes the design. Refused once hidden. Returns the design. |
| `POST /api/hide` | | HIDE. Builds the engine, switches the key on. From now on the ECU gets pins only. |
| `POST /api/reset` | | Back to the drawing board. |
| `POST /api/crank` | `{"on":true}` | Hold or release the starter. The server lets go by itself once the engine carries itself, or after 25 s. |
| `POST /api/key` | `{"on":false}` | Key off / on. |
| `POST /api/pedal` | `{"v":0.3}` | Pedal, 0 to 1. |
| `POST /api/gear` | `{"on":true}` | Put a load on the crank (a car in gear): inertia and drag that grows with speed. |
| `POST /api/pull` | `{"kind":"an","index":3,"pulled":true}` | Pull a plug out or push it back. `kind` is `an` (0..11), `din` (0..3), `out` (0..17), `wb`, `knock` (0..1) or `crank`. |
| `POST /api/wear` | `{"fault":"clogged"}` | Set off a fault (`clogged`, `leaking`, `compression`, `ignition`, `air_leak`, `pressure`, `throttle`). It grows from nothing to full size over 60 s of bench time. The ECU is not told. |
| `POST /api/speed` | `{"x":2}` | Bench clock speed, 0 (pause) to 8. |
| `POST /api/reveal` | | REVEAL. `state.truth` is filled from then on. |

## `GET /api/state`

Before HIDE: `{"hidden":false,"design":{...}}`.

After HIDE (poll at about 10 Hz):

```
{
  "hidden": true, "revealed": false,
  "t": 59.8,                      // bench seconds since key-on
  "speed": 1,
  "phase": "Electrical|WaitCrank|Turning|Phasing|FirstFire|Starting|Running|Stopped|Refused",
  "mode": "Bootstrap|Futures",   // plain loops, or the futures engine
  "confirmed": true,              // every output's cylinder confirmed by disturbance
  "refusal": {"code": "None", "words": ""},     // words: the plain-language reason when phase is Refused
  "steps": [{"name": "Feel the wires", "state": "done|active|waiting|refused"}, ... 6 of them],
  "human": {"key": true, "cranking": false, "pedal": 0, "gear": false, "pulled_wb": false, "pulled_crank": false, "pulled_knock": [false, false]},
  "live": {
    "rpm": 1351, "map_v": 0.67, "throttle": 0.033, "throttle_target": 0.033, "adv": 18.5, "pw_ms": 2.3,
    "lambda": 0.95, "lambda_ok": true, "lambda_target": 0.95, "trim": 1.0, "pedal": 0, "vbatt": 14.1,
    "temp_hot": 36, "temp_cold": 25,          // null if no thermistor is alive
    "fuel_cut": false, "knock_retard": 0, "knocks_heard": 0, "idle_target": 909,
    "probe_progress": 1,                       // 0..1 during phase Electrical
    "rhythm_cycles": 5,                        // compression cycles watched during phase Turning
    "map_model_v": 0.66,                       // manifold pressure as the ECU's own internal engine sees it, sensor volts (runs beside the sensor all the time)
    "lost": {"pressure": false, "throttle": false, "mixture": false, "knock": false, "temperature": false}   // sensors that have gone quiet and are being stood in for
  },
  "belief": {
    "wheel": {"known": true, "slots": 60, "missing": 2, "certainty": 0.99},
    "cylinders": {"known": true, "n": 4, "certainty": 0.84, "tdc_deg": [143, 323, 503, 683],   // firing TDC of each slot in the ECU's own 720-degree frame
                  "sigma_deg": 2.19, "symmetric": true, "cr_eff": 13.1, "fit": 0.998, "depth": [1.72, ...]},
    "outputs": [ {"class": "Unknown|Open|Coil|Injector|LowZ|Relay|Solenoid|Odd", "certainty": 0.99, "r": 12.5, "l_mh": 10.1,
                  "slot": 1,             // which firing slot this coil/injector belongs to, -1 if not known
                  "slot_certainty": 0.9, "current": 0.0, "pulled": false}, ... 18 of them ],
    "analog":  [ {"class": "Unknown|Open|Thermistor|Pot|Active|Rail", "role": "Unknown|Unused|Map|Throttle|Pedal|Temp|Rising|Battery", "certainty": 0.99, "v": 0.67, "pulled": false}, ... 12 ],
    "digital": [ {"role": "Cam|Unknown", "certainty": 0.95, "level": true, "pulled": false}, ... 4 ],
    "throttle": {"ok": true, "limp": 0.08},
    "methods360": {"crank_rhythm": false, "cam": true, "map_pulses": false, "spark_gap": true, "test_fire": true, "spark_ratio": 0.52},
    "model": {"air_updates": 5, "air_mg": 95, "air_wot_mg": 687, "load": 0.14, "throttle_updates": 3, "torque_ready": true,
              "gain": 82, "friction": 471, "drag": -3, "mbt_deg": 25.3, "mbt_windows": 16, "knock_cap_deg": 31,
              "knock_quiet": 9034, "knock_heard": 4, "rejects": 0,
              "certainty": {"air": 0.97, "throttle": 0.3, "torque": 0.85, "burn": 0.25, "knock": 0.6}},
    "parts": {"crank": 0.99, "block": 0.84, "pistons": [0.84, ...n], "coils": [0.99, ...n], "injectors": [0.69, ...n],
              "throttle": 0.95, "manifold": 1, "cam": 0.95, "wideband": 0.95, "pump": 0.8, "air_model": 0.97, "burn_model": 0.25}
              // certainty 0..1 of each drawable part: fog at 0, solid at 1. n is belief.cylinders.n (0 before it is known).
  },
  "futures": {
    "active": true,                 // false until the futures engine has the controls
    "decisions": 1194, "truncated": 0, "fallbacks": 0, "none_safe": 0, "evaluated": 29850,
    "budget": 346215, "used": 200800,   // estimated processor cycles: the fixed budget, and what the last decision spent
    "horizon": 8, "best": 0, "goal": "idle|load",
    "seq": 1193, "oldest_seq": 938,     // black-box sequence numbers available for scrubbing
    "candidates": [{"dt": 0.0, "da": 1.5, "lambda": 1.0, "cost": 1.2, "pk": 0.01, "rpm_end": 1100, "safe": true}, ... up to 24],
                                        // dt: throttle move (fraction of full travel), da: spark move (degrees), pk: knock probability
    "path_rpm": [1340, 1338, ...]       // predicted speed along the chosen future, one value per firing
  },
  "safety": {"hold": "Free|Held|Dead", "armed": true, "rpm": 1338, "overheated": false,
             "trips": {"watchdog": 0, "held_cuts": 0, "crank_lost": 0, "rev_limit": 0, "coil_on_time": 0, "injector_on_time": 0, "overheat": 0, "knock": 0}},
  "doctor": {"learned": 0.4, "watching": false, "asking": false, "waiting_for": "a warm engine",
             "findings": [{"part": "Ignition", "words": "The spark on the cylinder that fires 2nd has become shorter. ...", "slot": 1, "confidence": 0.93, "change": -0.11, "sigmas": -12, "answer": 0}],
             "faults": [{"key": "clogged", "words": "clogged injector", "full_size": "40 % less flow", "on": false}, ...]},
  "engine_angle": 412.3,            // where the ECU believes the crank is, degrees in its 720 frame; -1 if it does not know
  "log": [{"t": 1.85, "text": "Wires felt. 4 injectors, ..."}, ...],   // the ECU narrating, plain words, last 60 lines; lines starting "[bench]" are the person's actions
  "truth": null                      // after REVEAL, see below
}
```

`truth` after REVEAL:

```
{
  "outcome": "correct|wrong|refused|unfinished",
  "label": "inline4 500 cc/cyl",
  "rows": [{"item": "Trigger wheel", "believed": "60 slots, 2 missing", "actual": "60 slots, 2 missing", "ok": true}, ...],   // ok may be null (not comparable)
  "wires": {"out": ["correct"|"wrong"|"unknown", ...18], "an": [...12], "din": [...4]},
  "what_is_wrong": ["..."],
  "engine": {"rpm": 1340, "map_kpa": 24, "lambda": 0.95, "coolant_c": 36, "torque_nm": 5.2, "fuel_g": 12.3},
  "counters": {"burns": 2124, "misfires": 2, "knock_events": 0, "knock_heavy": 0, "backfires": 0, "early_fires": 0, "reversals": 0, "kickbacks": 0, "overrev_ticks": 0, "coil_over_ticks": 0, "probe_sparks": 0}
}
```

## `GET /api/trace?since=T`

Columns of samples taken every 20 ms of bench time, newer than `T` (keep the last `t` you saw and pass it back). Up to 60 s is held.

```
{"t": [...], "rpm": [...], "map_v": [...], "adv": [...], "lambda": [...], "throttle": [...], "pedal": [...], "pw_ms": [...]}
```

`lambda` is 0 while the sensor is not ready.

## `GET /api/blackbox?seq=N`

One spark decision from the black box (the last 256 are held; omit `seq` for the newest). This is what "why this one?" shows.

```
{
  "found": true, "seq": 1193, "oldest": 938, "total": 1194, "t": 59.7, "slot": 2,
  "why": "At 1340 rpm with the pedal at 0 %, I ran 25 possible futures 8 firings ahead, ...",   // plain words, composed from the record
  "belief": {"rpm": 1340, "map_v": 0.67, "air_mg": 95, "load": 0.14, "mbt_adv": 25, "knock_cap": 31, "air_sd": 2.1, "lambda": 0.95, "throttle": 0.033, "pedal": 0},
  "candidates": [ same shape as state.futures.candidates ],
  "best": 0, "n_eval": 25, "budget": 346215, "used": 200800, "truncated": false, "fallback": false,
  "path_rpm": [...], "adv_sent": 18.5, "pw_ms": 2.3,
  "outcome": {"known": true, "work": 12.0, "work_pred": 3.0, "knocked": false, "lambda": 0.95}
}
```

If the record has left the ring: `{"found": false, "oldest": ..., "total": ...}`.
