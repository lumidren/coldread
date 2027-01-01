# -*- coding: utf-8 -*-
"""Builds every hardware file from the two board descriptions and the stored routes.

    python3 hardware/tools/build.py             KiCad files, lists, pin tables, drawings, REPORT.md
    python3 hardware/tools/build.py --pdf       also the schematic as PDF (needs Chrome or Chromium)
    python3 hardware/tools/build.py --check     builds into a scratch folder and compares with what is committed

Per board, in hardware/double/ and hardware/coldread/:
    .kicad_sch .kicad_pcb .kicad_pro .kicad_dru, coldread.kicad_sym, library tables, parts list, netlist, placement file
Shared:  hardware/PARTS.md, hardware/PINOUT.md, hardware/REPORT.md, docs/results/hardware.json

It never routes, and refuses a route that belongs to another placement. Exit code 1 when any check fails.
"""
import csv
import io
import json
import os
import subprocess
import sys
import tempfile

sys.dont_write_bytecode = True
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import design as D  # noqa: E402
import kicad_check  # noqa: E402
import kicad_out  # noqa: E402
import kit  # noqa: E402
import layouts  # noqa: E402
import pcb_check  # noqa: E402
import pcb_plot  # noqa: E402
import pcb_route as R  # noqa: E402

HARDWARE = os.path.dirname(HERE)
ROOT = os.path.dirname(HARDWARE)
CHROMES = [os.environ.get('CHROME', ''), 'C:/Program Files/Google/Chrome/Application/chrome.exe', '/opt/pw-browsers/chromium', '/usr/bin/chromium', '/usr/bin/google-chrome']


def boards():
    return [n for n in layouts.ORDER if os.path.exists(os.path.join(HERE, 'boards_%s.py' % n)) and os.path.exists(os.path.join(HARDWARE, 'layout', n + '.route.json'))]


def write(path, text):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with io.open(path, 'w', encoding='utf-8', newline='\n') as fh:
        fh.write(text)


def order_ref(ref):
    return ref.rstrip('0123456789'), int(''.join(c for c in ref if c.isdigit()) or 0)


def groups(d):
    out = {}
    for p in D.real(d):
        if p.key != 'TP':
            out.setdefault((p.key, p.value if p.key[0] in 'RC' else '', p.mpn), []).append(p)
    return sorted(out.items(), key=lambda kv: order_ref(kv[1][0].ref))


def entry(p):
    c = D.CAT.get(p.key)
    return c or {'desc': p.desc, 'ds': '', 'status': 'generic', 'note': ''}


def bom(d, path):
    rows = 0
    with io.open(path, 'w', encoding='utf-8', newline='') as fh:
        w = csv.writer(fh, lineterminator='\n')
        w.writerow(['References', 'Quantity', 'Value', 'Description', 'Part number', 'Footprint', 'Status', 'Note', 'Document'])
        for (_key, _v, mpn), ps in groups(d):
            c = entry(ps[0])
            w.writerow([' '.join(p.ref for p in ps), len(ps), ps[0].value, ps[0].desc, mpn, ps[0].footprint.split(':')[1], c['status'], c['note'], c['ds']])
            rows += 1
    return rows


def sections_html(d):
    pages = ''.join('<section><header>%s &nbsp; %s &nbsp; Rev %s &nbsp; %s</header><div>%s</div><footer>%s</footer></section>' % (
        kit.esc(d.title), kit.esc(s['name']), kit.esc(d.revision), kit.esc(d.date), kit.svg_section(d, s), kit.esc(d.comment)) for s in d.sections)
    return ('<!doctype html><html><head><meta charset="utf-8"><title>%s</title><style>@page { size: 420mm 297mm; margin: 0 } html, body { margin: 0; font-family: Consolas, monospace } '
            'section { width: 420mm; height: 297mm; page-break-after: always; box-sizing: border-box; padding: 8mm } header { height: 8mm; font-size: 11pt; color: #1a4d99 } '
            'footer { height: 5mm; font-size: 8pt; color: #840000 } div { height: 264mm; margin-top: 3mm } svg { width: 100%%; height: 100%% }</style></head><body>%s</body></html>') % (kit.esc(d.title), pages)


def pdf(html, target, work):
    chrome = [c for c in CHROMES if c and os.path.exists(c)]
    if not chrome:
        return False
    page = os.path.join(work, 'sheet.html')
    write(page, html)
    subprocess.run([chrome[0], '--headless=new', '--no-sandbox', '--disable-gpu', '--no-pdf-header-footer', '--user-data-dir=' + os.path.join(work, 'chrome'), '--print-to-pdf=' + target,
                    'file:///' + page.replace('\\', '/').lstrip('/')], check=False, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, timeout=240)
    return os.path.exists(target)


def pinout(made):
    o = ['# Pinout', '', 'Written by `hardware/tools/build.py` from the netlist, after the layout has chosen which equal pin carries which signal. Do not edit by hand.',
         'The firmware tables must be made from this page.', '']
    for board in made:
        d = board.design
        o += ['## %s' % d.title, '', 'Screw terminals, pin 1 first:', '', '| Block | What | Wires |', '|---|---|---|']
        for p in sorted((p for p in d.parts if p.ref in d.connectors), key=lambda p: order_ref(p.ref)):
            title, labels = d.connectors[p.ref]
            o.append('| %s | %s | %s |' % (p.ref, title, ', '.join('%s `%s`' % (label, p.nets[str(i + 1)]) for i, label in enumerate(labels))))
        o.append('')
        for p in d.parts:
            pins = D.PINS.get(D.CAT[p.key]['sym'] or p.key) if p.key in D.CAT else None
            names = d.module_pins.get(p.ref) if hasattr(d, 'module_pins') else None
            if p.key == 'PICO2' or names:
                table = names or [(q[0], q[1]) for q in pins['pins'] if q[1].startswith('GPIO')]
                o += ['%s, %s:' % (p.ref, 'Raspberry Pi Pico 2' if p.key == 'PICO2' else d.module_names[p.ref]), '', '| Pin | Name | Net |', '|---|---|---|']
                o += ['| %s | %s | %s |' % (num, name, '`%s`' % p.nets[num] if p.nets[num] != kit.NC else 'open') for num, name in table] + ['']
        chips = [p for p in d.parts if p.key in ('AHC595', 'AHCT595', 'LV165', 'DAC7578', 'ADC128S102', 'HCT4051', 'HC138', 'LM2901', 'AHCT08')]
        o += ['Chips whose pins were shared out by the layout:', '', '| Chip | Type | Signals |', '|---|---|---|']
        for p in chips:
            kind = dict((q[0], (q[1], q[2])) for q in D.PINS[p.key]['pins'])
            sig = ['%s `%s`' % (num, p.nets[num]) for num in sorted(p.nets, key=int) if kind[num][1] != 'power_in' and p.nets[num] not in (kit.NC, 'GND') and p.nets[num] not in D.RAILS]
            o.append('| %s | %s | %s |' % (p.ref, p.key, ', '.join(sig)))
        o.append('')
    return '\n'.join(o)


def parts_page(made):
    used = {}
    for board in made:
        for (key, _v, _m), ps in groups(board.design):
            if key in D.CAT:
                used.setdefault(key, {}).setdefault(board.name, []).extend(ps)
    o = ['# Parts', '', 'Written by `hardware/tools/build.py` from `hardware/tools/design.py`. Do not edit by hand.', '',
         '- **confirmed**: the pinout was read from the maker\'s own document.',
         '- **library**: pinout and footprint are those of the KiCad 9 library. The maker\'s document named here has not been read.',
         '- **generic**: any part of this value, size and rating.',
         '- **UNCONFIRMED**: something must be checked before anything is ordered. The note says what.', '',
         'Every footprint is a KiCad 9 library file, copied unchanged into `hardware/coldread.pretty`.', '', '| Part | What | On | Status | Note |', '|---|---|---|---|---|']
    for key, on in used.items():
        c = D.CAT[key]
        name = '[%s](%s)' % (c['mpn'], c['ds']) if c['ds'] else c['mpn']
        o.append('| %s | %s | %s | %s | %s |' % (name, c['desc'], ', '.join('%s %d' % (b.upper(), len(ps)) for b, ps in on.items()), '**UNCONFIRMED**' if c['status'] == 'UNCONFIRMED' else c['status'], c['note']))
    state = {'confirmed': [], 'library': [], 'generic': [], 'UNCONFIRMED': []}
    for key in used:
        state.setdefault(D.CAT[key]['status'], []).append(key)
    return '\n'.join(o + ['']), dict((k, len(v)) for k, v in state.items())


def build_board(name, out, work, want_pdf, report, summary):
    board = layouts.build(name)
    d = board.design
    folder = os.path.join(out, name)
    os.makedirs(folder, exist_ok=True)
    base = kicad_check.files(name)[0]
    problems = d.check()
    kit.layout(d, 1100.0)
    problems += kit.read_back(d)
    schematic, library = kit.kicad_schematic(d), kit.kicad_library(d)
    problems += kit.check_written(schematic, library, d)
    write(os.path.join(folder, base + '.kicad_sch'), schematic)
    write(os.path.join(folder, 'coldread.kicad_sym'), library)
    kit.write_netlist(d, os.path.join(folder, name + '-netlist.csv'))
    lines = bom(d, os.path.join(folder, name + '-bom.csv'))
    claims = [(text, bool(test(d))) for text, test in d.claims]
    problems += ['does not hold: ' + text for text, ok in claims if not ok]
    route = R.load(board)
    found = pcb_check.check(board, route)
    errors = sum(len(found[k]) for k in pcb_check.ERROR_KEYS) + len(route.failed)
    text = kicad_out.write_pcb(board, route, os.path.join(folder, base + '.kicad_pcb'))
    problems += kicad_out.read_back(text, board, route)
    kicad_out.write_project(board, folder, base)
    placed = kicad_out.placement_csv(board, os.path.join(folder, name + '-placement.csv'))
    if want_pdf:
        pdf(sections_html(d), os.path.join(folder, name + '-schematic.pdf'), work)
    s = route.stats()
    parts = D.real(d)
    kicad = None
    path = os.path.join(HARDWARE, 'kicad', name + '.json')
    if os.path.exists(path):
        with open(path, encoding='utf-8') as fh:
            kicad = json.load(fh)
        kicad['current'] = kicad['files_sha256'] == digest(folder, name)
    row = {'parts': len(parts), 'nets': len(d.nets()), 'pins': sum(len(p.nets) for p in parts), 'lines': lines, 'placed_smd': placed, 'layers': 2 + len(board.plane_layers), 'width_mm': board.width, 'height_mm': board.height,
           'connections': s['connections'], 'routed': s['routed'], 'open': len(route.failed), 'vias': s['vias'], 'track_m': round(s['length'] / 1000.0, 2), 'copper_errors': errors,
           'claims': len(claims), 'claims_held': sum(ok for _t, ok in claims), 'power_paths': len(found['ways']), 'power_paths_ok': sum(w[2] >= w[3] for w in found['ways']), 'smallest_clearance_mm': found['smallest_pad_clearance'], 'smallest_high_voltage_mm': found['smallest_high'] if board.hv else None,
           'problems': len(problems), 'kicad': {k: kicad[k] for k in ('kicad', 'current')} if kicad else None}
    if kicad:
        row['kicad'].update(erc_errors=kicad['erc']['errors'], erc_warnings=kicad['erc']['warnings'], drc_errors=kicad['drc']['errors'], drc_warnings=kicad['drc']['warnings'],
                            drc_unconnected=kicad['drc']['unconnected'], drc_mismatches=kicad['drc']['schematic_mismatches'])
    summary[name] = row
    print('%-9s %d parts, %d nets. Routed %d of %d. Copper errors %d. Netlist checks %d of %d. KiCad result %s' % (
        name, row['parts'], row['nets'], row['routed'], row['connections'], errors, row['claims_held'], row['claims'], 'current' if kicad and kicad['current'] else 'MISSING OR OLD'))
    o = ['## %s' % d.title, '', '| Check | Result |', '|---|---|', '| Parts, nets, pins | %d, %d, %d |' % (row['parts'], row['nets'], row['pins']),
         '| Board | %g x %g mm, %d layers |' % (board.width, board.height, row['layers']),
         '| Connections routed | %d of %d |' % (row['routed'], row['connections']), '| Vias, track | %d, %.2f m |' % (row['vias'], row['track_m']),
         '| Own copper checker: shorts, clearance, high voltage, opens | %d, %d, %d, %d |' % tuple(len(found[k]) for k in ('shorts', 'close', 'high', 'opens')),
         '| Own copper checker: planes, overlaps, mechanics | %d, %d, %d |' % (len(found['planes']), len(found['pads']) + len(found['bodies']), len(found['mechanics'])),
         '| Smallest gap, track to pad | %.2f mm |' % found['smallest_pad_clearance']]
    if board.hv:
        o.append('| Smallest gap round high-voltage copper | %.2f mm, rule %.1f |' % (found['smallest_high'], pcb_check.HIGH))
    if found['ways']:
        o.append('| Power paths wide enough | %d of %d |' % (sum(w[2] >= w[3] for w in found['ways']), len(found['ways'])))
    for plane, info in sorted(found['plane_pieces'].items()):
        o.append('| Plane %s | %d barrels land on it, in %d piece |' % (plane, info['barrels'], info['pieces_used']))
    if kicad:
        k = row['kicad']
        o += ['| KiCad %s ERC | %d errors, %d warnings |' % (k['kicad'], k['erc_errors'], k['erc_warnings']), '| KiCad %s DRC | %d errors, %d warnings, %d unconnected |' % (k['kicad'], k['drc_errors'], k['drc_warnings'], k['drc_unconnected']),
              '| KiCad: board against schematic | %d mismatches |' % k['drc_mismatches'], '| KiCad was run on exactly these files | %s |' % ('yes' if k['current'] else '**NO: run kicad_check.py again**')]
        if not k['current']:
            problems.append('the KiCad result belongs to other files')
        warn = {}
        for m in kicad['every_message']:
            if m.startswith('warning'):
                warn[m.split(' | ')[0]] = warn.get(m.split(' | ')[0], 0) + 1
        if warn:
            o += ['', 'KiCad warnings that are left:', ''] + ['- %d x %s' % (c, w[8:]) for w, c in sorted(warn.items())]
    else:
        o.append('| KiCad ERC and DRC | not run |')
        problems.append('KiCad has not been run')
    if found['ways']:
        seen = {}
        for what, _net, width, want in found['ways']:
            key = ('every output, ' + what.split(', ', 1)[1]) if what.startswith('output ') else what
            seen[key] = (min(width, seen.get(key, (99, 0))[0]), want)
        o += ['', 'The narrowest copper on each power path, in millimetres. A plated via counts as %.1f mm, and a row of vias as their sum.' % pcb_check.VIA_AS_TRACK, '', '| Path | Narrowest | Wanted |', '|---|---|---|']
        o += ['| %s | %.1f | %.1f |' % (k, a, b) for k, (a, b) in seen.items()]
    o += ['', 'What the netlist must keep true. Each is a test that can fail:', ''] + ['- %s %s.' % ('PASS' if ok else '**FAIL**', t) for t, ok in claims] + ['']
    if route.failed:
        o += ['Open connections:', ''] + ['- %s pin %s, net `%s`' % tuple(f) for f in route.failed] + ['']
    report += o + ['- PROBLEM: %s' % p for p in problems]
    for p in problems:
        print('    - ' + p)
    return board, problems + (['%d copper errors' % errors] if errors else [])


def digest(folder, name):
    import hashlib
    h = hashlib.sha256()
    for f in kicad_check.files(name)[1]:
        with open(os.path.join(folder, f), 'rb') as fh:
            h.update(fh.read().replace(b'\r\n', b'\n'))
    return h.hexdigest()


def main():
    check = '--check' in sys.argv
    work = os.path.join(tempfile.gettempdir(), 'coldread-hardware')
    out = os.path.join(work, 'check') if check else HARDWARE
    report = ['# Hardware report', '', 'Written by `hardware/tools/build.py`. Every line is the output of a check that ran.', '',
              'Nobody has built these boards. No part of them has carried current. They are a bench research design and never for road use.', '']
    made, problems, summary = [], [], {}
    for name in boards():
        board, bad = build_board(name, out, work, '--pdf' in sys.argv, report, summary)
        made.append(board)
        problems += bad
    if len(made) == 2:                          # the rig's plugs must match the engine computer's, wire for wire
        plugs = [[b.design.connectors[x][1] for x in b.design.roles['plugs'][:4]] for b in made]
        report += ['## The two boards together', '', 'The four sensor plugs of DOUBLE and COLDREAD carry the same wires in the same order: %s.' % ('yes' if plugs[0] == plugs[1] else '**NO**')]
        if plugs[0] != plugs[1]:
            problems.append('the plugs of the two boards do not match')
    page, states = parts_page(made)
    summary['parts_status'] = states
    summary['command'] = 'python3 hardware/tools/build.py'
    write(os.path.join(out, 'PARTS.md'), page)
    write(os.path.join(out, 'PINOUT.md'), pinout(made))
    write(os.path.join(out, 'REPORT.md'), '\n'.join(report).rstrip() + '\n')
    results = os.path.join(out, 'hardware.json') if check else os.path.join(ROOT, 'docs', 'results', 'hardware.json')
    write(results, json.dumps(summary, indent=1, sort_keys=True) + '\n')
    if check:
        stale = []
        for folder, _dirs, files in os.walk(out):
            for name in files:
                rel = os.path.relpath(os.path.join(folder, name), out)
                kept = os.path.join(ROOT, 'docs', 'results', name) if name == 'hardware.json' else os.path.join(HARDWARE, rel)
                if name.endswith('.pdf'):
                    continue
                if not os.path.exists(kept) or io.open(kept, 'rb').read().replace(b'\r\n', b'\n') != io.open(os.path.join(folder, name), 'rb').read().replace(b'\r\n', b'\n'):
                    stale.append(rel)
        print('generated files match the repository' if not stale else 'out of date: ' + ', '.join(stale))
        problems += stale
    sys.exit(1 if problems else 0)


if __name__ == '__main__':
    main()
