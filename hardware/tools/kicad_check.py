# -*- coding: utf-8 -*-
"""Runs KiCad's own ERC and DRC on the generated files and writes down what it said.

    python3 hardware/tools/kicad_check.py [board ...]       needs KiCad 9 (or set COLDREAD_KICAD_ROOT to a folder to chroot into)

The zones are filled by KiCad first, on a copy. The result goes to hardware/kicad/<board>.json with the KiCad version and
a hash of the files it was run on, so that build.py can tell a stale result from a current one. KiCad is not needed for
anything else: the repo's own copper checker runs everywhere.
"""
import collections
import hashlib
import json
import os
import shutil
import subprocess
import sys
import tempfile

sys.dont_write_bytecode = True
HERE = os.path.dirname(os.path.abspath(__file__))
HARDWARE = os.path.dirname(HERE)
ROOT = os.environ.get('COLDREAD_KICAD_ROOT', '')
FILL = ('import pcbnew, sys\nb = pcbnew.LoadBoard(sys.argv[1])\npcbnew.ZONE_FILLER(b).Fill(b.Zones())\npcbnew.SaveBoard(sys.argv[1], b)\n')
# What is left on purpose. Everything else KiCad says must be empty.
KNOWN = {'lib_footprint_mismatch': 'KiCad says its Pico footprint differs from the library copy: the writer drops the drawing\'s groups. Pads are compared one by one by read_back().'}


def files(board):
    base = 'coldread-double' if board == 'double' else 'coldread'
    return base, [base + '.kicad_sch', base + '.kicad_pcb', base + '.kicad_pro', base + '.kicad_dru']


def digest(board):
    h = hashlib.sha256()
    for name in files(board)[1]:
        with open(os.path.join(HARDWARE, board, name), 'rb') as fh:
            h.update(fh.read().replace(b'\r\n', b'\n'))
    return h.hexdigest()


def run(args):
    return subprocess.run((['chroot', ROOT] if ROOT else []) + args, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, universal_newlines=True)


def main():
    bad = 0
    for board in sys.argv[1:] or ('double', 'coldread'):
        work = os.path.join(ROOT, 'work', 'check') if ROOT else tempfile.mkdtemp()
        shutil.rmtree(os.path.join(work, board), ignore_errors=True)
        os.makedirs(work, exist_ok=True)
        shutil.copytree(os.path.join(HARDWARE, board), os.path.join(work, board))
        shutil.copytree(os.path.join(HARDWARE, 'coldread.pretty'), os.path.join(work, 'coldread.pretty'), dirs_exist_ok=True)
        with open(os.path.join(work, 'fill.py'), 'w') as fh:
            fh.write(FILL)
        see = lambda *p: '/' + os.path.relpath(os.path.join(work, *p), ROOT) if ROOT else os.path.join(work, *p)      # noqa: E731
        base, _ = files(board)
        version = run(['kicad-cli', 'version']).stdout.strip().splitlines()[-1]
        run(['kicad-cli', 'sch', 'erc', '--severity-all', '--format', 'json', '-o', see(board, 'erc.json'), see(board, base + '.kicad_sch')])
        filled = run(['python3', see('fill.py'), see(board, base + '.kicad_pcb')])
        run(['kicad-cli', 'pcb', 'drc', '--severity-all', '--schematic-parity', '--format', 'json', '-o', see(board, 'drc.json'), see(board, base + '.kicad_pcb')])
        with open(os.path.join(work, board, 'erc.json'), encoding='utf-8') as fh:
            erc = [v for s in json.load(fh)['sheets'] for v in s['violations']]
        with open(os.path.join(work, board, 'drc.json'), encoding='utf-8') as fh:
            drc = json.load(fh)
        count = lambda vs: dict(sorted(collections.Counter('%s: %s' % (v['severity'], v['type']) for v in vs).items()))      # noqa: E731
        brief = lambda v: '%s %s | %s' % (v['severity'], v['description'], ' | '.join('%s at %.1f, %.1f' % (i['description'], i['pos']['x'], i['pos']['y']) for i in v['items']))      # noqa: E731
        out = {
            'what': 'KiCad ERC and DRC on the files in hardware/%s, zones filled by KiCad' % board, 'command': 'python3 hardware/tools/kicad_check.py ' + board,
            'kicad': version, 'files_sha256': digest(board), 'zones_filled': filled.returncode == 0,
            'erc': {'errors': sum(v['severity'] == 'error' for v in erc), 'warnings': sum(v['severity'] == 'warning' for v in erc), 'by_type': count(erc)},
            'drc': {'errors': sum(v['severity'] == 'error' for v in drc['violations']), 'warnings': sum(v['severity'] == 'warning' for v in drc['violations']), 'by_type': count(drc['violations']),
                    'unconnected': len(drc['unconnected_items']), 'schematic_mismatches': len(drc['schematic_parity'])},
            'every_message': [brief(v) for v in erc + drc['violations'] + drc['unconnected_items'] + drc['schematic_parity']][:400],
            'known': KNOWN,
        }
        os.makedirs(os.path.join(HARDWARE, 'kicad'), exist_ok=True)
        with open(os.path.join(HARDWARE, 'kicad', board + '.json'), 'w', encoding='utf-8', newline='\n') as fh:
            fh.write(json.dumps(out, indent=1) + '\n')
        errors = out['erc']['errors'] + out['drc']['errors'] + out['drc']['unconnected'] + out['drc']['schematic_mismatches']
        bad += errors
        print('%s, KiCad %s: ERC %d errors %d warnings. DRC %d errors %d warnings, %d unconnected, %d schematic mismatches' % (
            board, version, out['erc']['errors'], out['erc']['warnings'], out['drc']['errors'], out['drc']['warnings'], out['drc']['unconnected'], out['drc']['schematic_mismatches']))
        for m in out['every_message'][:int(os.environ.get('COLDREAD_SHOW', 12))]:
            print('   ', m[:230])
    sys.exit(1 if bad else 0)


if __name__ == '__main__':
    main()
