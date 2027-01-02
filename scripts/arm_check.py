# -*- coding: utf-8 -*-
"""Runs the ARM build of the ECU and the safety core on an emulated Cortex-M7 and compares every answer with the PC.

    python3 scripts/arm_check.py             nine development engines, 45 s each, writes docs/results/arm.json
    python3 scripts/arm_check.py --quick     one engine, 15 s, writes nothing

Needs QEMU (qemu-system-arm) and the Rust target thumbv7em-none-eabihf. Without them it says so and ends well, unless
--must is given. It counts instructions, not time: nothing here was measured on a real chip.
"""
import json
import os
import shutil
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
CHIPS = os.path.join(ROOT, 'firmware', 'chips')
TARGET = 'thumbv7em-none-eabihf'
ENGINES = [0, 5, 15, 20, 39, 43, 58, 133, 152]


def missing():
    if not shutil.which('qemu-system-arm'):
        return 'qemu-system-arm is not installed'
    root = subprocess.run(['rustc', '--print', 'sysroot'], capture_output=True, text=True).stdout.strip()
    if not os.path.isdir(os.path.join(root, 'lib', 'rustlib', TARGET)):
        return 'the Rust target %s is not installed' % TARGET
    return None


def one(job):
    engine, seconds = job
    exe = os.path.join(ROOT, 'target', 'release', 'record')
    with tempfile.TemporaryDirectory() as d:
        pc = json.loads(subprocess.check_output([exe, str(engine), str(seconds), os.path.join(d, 'frames.bin')]))
        run = subprocess.run(['qemu-system-arm', '-M', 'mps2-an500', '-cpu', 'cortex-m7', '-nographic', '-monitor', 'none', '-serial', 'none', '-semihosting-config', 'enable=on,target=native',
                              '-icount', 'shift=0,align=off,sleep=off', '-kernel', os.path.join(CHIPS, 'target', TARGET, 'release', 'replay')], cwd=d, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
    try:
        arm = json.loads(run.stdout)
    except ValueError:
        return {'engine': engine, 'label': pc['label'], 'same': False, 'said': run.stdout[:300]}
    layout = arm['longest'][0]
    return {'engine': engine, 'label': pc['label'], 'same': arm['hash'] == pc['hash'] and arm['frames'] == pc['frames'], 'frames': pc['frames'], 'hash': pc['hash'], 'arm_hash': arm['hash'],
            'ecu_bytes': arm['ecu_bytes'], 'mean_instructions': arm['mean_instructions'], 'longest': layout[0], 'longest_at_s': round(layout[1] * 50e-6, 2), 'second_longest': arm['longest'][1][0],
            'safety_longest': arm['safety_worst_instructions'], 'ran': pc['phases'][-1][1] == 'Running'}


def main():
    why = missing()
    if why:
        print('ARM check skipped: %s' % why)
        sys.exit(1 if '--must' in sys.argv else 0)
    quick = '--quick' in sys.argv
    subprocess.check_call(['cargo', 'build', '--offline', '--release', '-q', '-p', 'coldread-desk', '--bin', 'record'], cwd=ROOT, stderr=subprocess.DEVNULL)
    subprocess.check_call(['cargo', 'build', '--offline', '--release', '-q', '--target', TARGET, '-p', 'replay'], cwd=CHIPS)
    jobs = [(0, 15)] if quick else [(e, 45) for e in ENGINES]
    with ThreadPoolExecutor(4) as pool:
        rows = list(pool.map(one, jobs))
    for r in rows:
        print('%-4d %-32s %s' % (r['engine'], r['label'], '%s, %d steps, mean %d, longest %d, then %d instructions' % ('identical' if r['same'] else 'DIFFERENT', r['frames'], r['mean_instructions'], r['longest'], r['second_longest']) if 'frames' in r else 'FAILED: ' + r['said']))
    good = all(r['same'] for r in rows)
    if good and not quick:
        out = {'command': 'python3 scripts/arm_check.py', 'emulated': True, 'chip': 'Cortex-M7 in QEMU', 'engines': len(rows), 'steps': sum(r['frames'] for r in rows), 'different': 0,
               'mean_instructions_low': min(r['mean_instructions'] for r in rows), 'mean_instructions_high': max(r['mean_instructions'] for r in rows), 'longest_instructions': max(r['longest'] for r in rows),
               'second_longest_instructions': max(r['second_longest'] for r in rows), 'safety_longest_instructions': max(r['safety_longest'] for r in rows), 'ecu_bytes': rows[0]['ecu_bytes'], 'rows': rows}
        with open(os.path.join(ROOT, 'docs', 'results', 'arm.json'), 'w', encoding='utf-8', newline='\n') as fh:
            fh.write(json.dumps(out, indent=1) + '\n')
    print('ARM check: ' + ('every answer is the same' if good else 'DIFFERENT'))
    sys.exit(0 if good else 1)


if __name__ == '__main__':
    main()
