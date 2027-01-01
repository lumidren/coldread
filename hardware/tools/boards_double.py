# -*- coding: utf-8 -*-
"""DOUBLE: a small bench rig that plays the engine, so that the COLDREAD board can be tested on a desk.

It makes what a running engine would put on the sensor wires, and it watches what the engine computer does to its
eighteen outputs and its throttle bridge. Real injectors, coils and relays are plugged into the engine computer
itself; DOUBLE only looks at those wires, through a megohm each.

  12 sensor cells   each pin of the engine computer's sensor plug can be a live sensor, a potentiometer, a cold or a
                    warm thermistor, the 5 V wire, the battery wire, an open wire or a wire shorted to ground. So the
                    loom can be shuffled, and broken, from software.
  crank, cam, knock, wideband, CAN, and eighteen eyes on the outputs.
"""
import os
import sys

sys.dont_write_bytecode = True
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import design as D  # noqa: E402
from design import NC, units  # noqa: E402

N_OUT, N_AN, N_DIN = 18, 12, 4
GPIO_PIN = {0: 1, 1: 2, 2: 4, 3: 5, 4: 6, 5: 7, 6: 9, 7: 10, 8: 11, 9: 12, 10: 14, 11: 15, 12: 16, 13: 17, 14: 19, 15: 20,
            16: 21, 17: 22, 18: 24, 19: 25, 20: 26, 21: 27, 22: 29, 26: 31, 27: 32, 28: 34}
PICO_GND = (3, 8, 13, 18, 23, 28, 33, 38)
# The switch inputs A0 to A7 of a sensor cell and what hangs on them. Number, pin, meaning.
CELL = ((0, '13', 'sensor, 100 ohm'), (1, '14', 'potentiometer, 1 k'), (2, '15', 'thermistor, cold'), (3, '12', 'thermistor, warm'),
        (4, '1', 'the 5 V wire'), (5, '5', 'a battery wire'), (6, '2', 'open'), (7, '4', 'shorted to ground'))
BIT = ('15', '1', '2', '3', '4', '5', '6', '7')                 # outputs QA to QH of a 595
IN165 = ('11', '12', '13', '14', '3', '4', '5', '6')            # inputs D0 to D7 of a 165
DAC = ('4', '13', '5', '12', '6', '11', '7', '10')              # outputs A to H of the DAC
ORDER_DAC = (1, 2, 3, 4, 5, 6)


def pico_nets(gpio, vsys):
    nets = dict((n, 'GND') for n in PICO_GND)
    nets.update({40: NC, 39: vsys, 37: NC, 36: '+3V3', 35: NC, 30: NC})
    for g, pin in GPIO_PIN.items():
        nets[pin] = gpio.get(g, NC)
    return nets


def design():
    s = D.Sheet('double', 'DOUBLE: the engine, on a desk', 'It pretends to be the engine.')
    b = s.b
    r = b.roles
    b.hv = set('OUT%d' % n for n in range(1, N_OUT + 1)) | set('OM%d' % n for n in range(1, N_OUT + 1))

    s.section('1  Supply', 'Twelve volts in, from the same bench supply as the engine computer. A resettable fuse, a diode against a reversed plug, a '
              'suppressor. The Pico 2 makes 3.3 V for the logic; the analogue switches and the converters run from 5 V.')
    jp = s.part('TB2', {1: 'VIN', 2: 'GND'})
    s.connector(jp, 'Power, 12 V', ['12V', 'GND'])
    f = s.part('FUSE', {1: 'VIN', 2: 'VFUSE'})
    d1 = s.part('B340A', {1: 'VBAT', 2: 'VFUSE'})
    tv = s.part('SMBJ18A', {1: 'VFUSE', 2: 'GND'})
    cb = s.part('CP220', {1: 'VBAT', 2: 'GND'}, value='220u 50V')
    u5 = s.part('L78M05', {1: 'VBAT', 2: 'GND', 3: '+5V'})
    c1 = s.C('1uF', 'VBAT', 'GND', (u5.ref, '1'))
    c2 = s.C('10uF', '+5V', 'GND', (u5.ref, '3'))
    d3 = s.part('B340A', {1: 'VSYS', 2: '+5V'})
    rl = s.R('1k', '+5V', 'LEDP')
    lp = s.led('GREEN', 'LEDP', 'GND')
    r.update(power=[jp.ref, f.ref, d1.ref, tv.ref, cb.ref, u5.ref], c_power=[c1.ref, c2.ref], d_sys=d3.ref, led_p=(lp.ref, rl.ref))
    for net in ('GND', 'VIN', 'VBAT', 'VSYS', '+3V3'):
        if net != '+3V3':
            s.flag(net)

    s.section('2  Raspberry Pi Pico 2', 'One SPI port drives the select lines of the sensor cells and reads the eighteen eyes. I2C sets the sensor voltages.')
    gpio = {0: 'EYE_Q', 2: 'SCK', 3: 'SEL_D', 4: 'SDA', 5: 'SCL', 6: 'SEL_LAT', 7: 'EYE_LD', 8: 'CRANK_L', 10: 'DIN_G1', 11: 'DIN_G2', 12: 'DIN_G3', 13: 'DIN_G4',
            14: 'KN_T1', 15: 'KN_T2', 16: 'CAN_RX', 17: 'CAN_TX', 18: 'WB_RDY_L', 19: 'LED_A', 20: 'LED_B', 21: 'SEL_OE', 22: 'BTN', 26: 'V5E_MON', 27: 'VBAT_MON'}
    b.pinmap = gpio
    pico = s.part('PICO2', dict(list(pico_nets(gpio, 'VSYS').items()) + [(k, NC) for k in ()]))
    r['pico'] = pico.ref
    r['c_pico'] = [s.C('10uF', 'VSYS', 'GND', (pico.ref, '39')).ref, s.C('10uF', '+3V3', 'GND', (pico.ref, '36')).ref]
    btn = s.part('BTN', {1: 'BTN', 2: 'GND'}, value='RUN')
    rb = s.R('10k', '+3V3', 'BTN', (btn.ref, '1'))
    la, lb = s.led('AMBER', 'LEDA', 'GND'), s.led('RED', 'LEDB', 'GND')
    r.update(btn=btn.ref, leds=[la.ref, lb.ref], led_rs=[s.R('470R', 'LED_A', 'LEDA', (la.ref, '2')).ref, s.R('470R', 'LED_B', 'LEDB', (lb.ref, '2')).ref], r_btn=rb.ref)
    oe = s.R('10k', '+3V3', 'SEL_OE')

    s.section('3  Sensor voltages', 'Two eight-channel converters. Twelve channels are the twelve sensor pins, one is the wideband signal. They run from 5 V, so their '
              'I2C levels are shifted.')
    for side in ('SDA', 'SCL'):
        q = s.part('BSS138', {1: '+3V3', 2: side, 3: side + '5'})
        s.R('4.7k', '+3V3', side, (q.ref, '2'))
        s.R('4.7k', '+5V', side + '5', (q.ref, '3'))
        r.setdefault('shift', []).append(q.ref)
    dacs = []
    for k in range(2):
        nets = {1: 'GND', 2: 'GND' if k == 0 else '+5V', 8: '+5V', 9: '+5V', 15: 'SDA5', 16: 'SCL5'}
        for i, pin in enumerate(DAC):
            n = 6 * k + i + 1
            nets[pin] = ('DA%d' % n) if i < 6 else ('WB_D' if (k, i) == (1, 6) else NC)
        u = s.ic('DAC7578', nets, {'AVDD': '+5V'})
        s.C('1uF', '+5V', 'GND', (u.ref, '8'))
        dacs.append(u.ref)
    r['dacs'] = dacs

    s.section('4  Twelve sensor cells', 'Each is an eight-way switch between one sensor pin and eight things a wire on a real engine can be.')
    r['cells'] = {}
    for n in range(1, N_AN + 1):
        nets = {3: 'AN%d' % n, 6: 'GND', 7: 'GND', 9: 'S2_%d' % n, 10: 'S1_%d' % n, 11: 'S0_%d' % n}
        for i, pin, _what in CELL:
            nets[pin] = {0: 'LIVE%d' % n, 1: 'POT%d' % n, 2: 'COLD%d' % n, 3: 'WARM%d' % n, 4: '+5V', 5: 'BWIRE', 6: NC, 7: 'GND'}[i]
        u = s.ic('HCT4051', nets, {'VCC': '+5V', 'VEE': 'GND'})
        rs = [s.R('100R', 'DA%d' % n, 'LIVE%d' % n, (u.ref, '13')), s.R('1k', 'DA%d' % n, 'POT%d' % n, (u.ref, '14')),
              s.R('2.49k', 'COLD%d' % n, 'GND', (u.ref, '15')), s.R('280R', 'WARM%d' % n, 'GND', (u.ref, '12'))]
        r['cells'][n] = [u.ref] + [x.ref for x in rs] + u.caps
    r['bwire'] = [s.R('10k', 'VBAT', 'BWIRE').ref, s.R('3.3k', 'BWIRE', 'GND').ref]

    s.section('5  Select lines', 'Five shift registers hold the 36 select lines. Their outputs are off until the Pico has loaded them.')
    regs, chain = [], 'SEL_D'
    lines = ['S%d_%d' % (bit, n) for n in range(1, N_AN + 1) for bit in range(3)]
    r['select'] = {}
    for k in range(5):
        nets = {14: chain, 11: 'SCK', 12: 'SEL_LAT', 10: '+3V3', 13: 'SEL_OE', 9: 'SEL_Q%d' % (k + 1) if k < 4 else NC}
        for i, pin in enumerate(BIT):
            j = 8 * k + i
            nets[pin] = lines[j] if j < len(lines) else NC
        u = s.ic('AHC595', nets, {'VCC': '+3V3'})
        regs.append(u.ref)
        chain = 'SEL_Q%d' % (k + 1)
    r['regs'] = regs
    for k in range(9):
        r.setdefault('sel_pd', []).append(s.pack('100k', [(x, 'GND') for x in lines[4 * k:4 * k + 4]]).ref)
    b.near[oe.ref] = (regs[0], '13')

    s.section('6  Eyes on the outputs', 'Each output wire of the engine computer comes in through two 510 k resistors. A comparator says whether the switch at the other '
              'end is closed. Flyback on these wires reaches about 400 V: keep fingers off the terminal blocks while it runs.')
    r['out_j'] = []
    for k in range(3):
        j = s.part('TB6', dict((i + 1, 'OUT%d' % (6 * k + i + 1)) for i in range(6)))
        s.connector(j, 'Outputs %d to %d' % (6 * k + 1, 6 * k + 6), ['OUT%d' % (6 * k + i + 1) for i in range(6)])
        r['out_j'].append(j.ref)
    je = s.part('TB2', {1: 'ETB_A', 2: 'ETB_B'})
    s.connector(je, 'Throttle motor wires', ['MOT+', 'MOT-'])
    r['etb_j'] = je.ref
    r['etb_r'], eyes, r['eyes'] = [], [], {}
    for side in 'AB':
        r['etb_r'] += [s.R('100k', 'ETB_' + side, 'VE_' + side).ref, s.R('3.9k', 'VE_' + side, 'GND').ref]
        eyes.append(('VE_' + side, 'EYE_' + side))
    for n in range(1, N_OUT + 1):
        a = s.R('510k', 'OUT%d' % n, 'OM%d' % n, size='1206')
        c = s.R('510k', 'OM%d' % n, 'V%d' % n, size='1206')
        e = s.R('39k', 'V%d' % n, 'GND')
        r['eyes'][n] = (a.ref, c.ref, e.ref)
        eyes.append(('V%d' % n, 'EYE%d' % n))
    comps, packs = [], []
    for k in range(5):
        nets, group = {}, eyes[4 * k:4 * k + 4]
        for (unit, u), (vin, out) in zip(sorted(units('LM2901').items()), group):
            nets[u['+']], nets[u['-']], nets[u['out']] = vin, 'VTH', out
        c = s.ic('LM2901', nets, {'V+': '+5V', 'V-': 'GND'})
        comps.append(c.ref)
        packs.append(s.pack('4.7k', [(out, '+3V3') for _v, out in group]).ref)
    r['comps'], r['packs'] = comps, packs
    r['vth'] = [s.R('100k', '+5V', 'VTH', (comps[2], '6')).ref, s.R('3.9k', 'VTH', 'GND', (comps[2], '6')).ref, s.C('100nF', 'VTH', 'GND', (comps[2], '6')).ref]
    scans, chain = [], 'GND'
    for k in range(3):
        nets = {1: 'EYE_LD', 2: 'SCK', 15: 'GND', 10: chain, 7: NC, 9: 'EYE_Q' if k == 2 else 'EYE_S%d' % (k + 1)}
        for i, pin in enumerate(IN165):
            j = 8 * k + i
            nets[pin] = eyes[j][1] if j < len(eyes) else 'GND'
        scans.append(s.ic('LV165', nets, {'VCC': '+3V3'}).ref)
        chain = 'EYE_S%d' % (k + 1)
    r['scans'] = scans

    s.section('7  Crank, cam and switches', 'The crank signal is a 5 V square wave against a steady 2.5 V, so it crosses zero the way a pick-up coil does. Cam and '
              'switches pull a wire to ground.')
    uc = s.ic('AHCT1G125', {1: 'GND', 2: 'CRANK_L', 4: 'CRANK_5'}, {'VCC': '+5V', 'GND': 'GND'})
    r['crank'] = [uc.ref, s.R('1k', 'CRANK_5', 'CRANKP', (uc.ref, '4')).ref, s.R('10k', '+5V', 'CRANKN').ref, s.R('10k', 'CRANKN', 'GND').ref, s.C('100nF', 'CRANKN', 'GND').ref]
    r['dins'] = []
    for n in range(1, N_DIN + 1):
        q = s.part('2N7002', {1: 'DIN_G%d' % n, 2: 'GND', 3: 'DIN_O%d' % n})
        r['dins'].append((q.ref, s.R('100R', 'DIN_O%d' % n, 'DIN%d' % n, (q.ref, '3')).ref, s.R('10k', 'DIN_G%d' % n, 'GND', (q.ref, '1')).ref))

    s.section('8  Knock and wideband', 'Knock: a pulse-width tone, filtered, with the steady part taken out and turned down to a few hundred millivolts. Wideband: one converter '
              'channel and a ready line.')
    r['knock'] = []
    for n in (1, 2):
        g = [s.R('4.7k', 'KN_T%d' % n, 'KN_F%d' % n), s.C('1nF', 'KN_F%d' % n, 'GND'), s.C('100nF', 'KN_F%d' % n, 'KN_C%d' % n), s.R('10k', 'KN_C%d' % n, 'KNOCK%d' % n),
             s.R('1k', 'KNOCK%d' % n, 'GND')]
        r['knock'].append([x.ref for x in g])
    r['wb'] = [s.R('100R', 'WB_D', 'WB').ref, s.R('1k', 'WB_RDY_L', 'WB_RDY').ref]
    r['mon'] = [s.R('10k', 'V5E', 'V5E_MON').ref, s.R('15k', 'V5E_MON', 'GND').ref, s.C('100nF', 'V5E_MON', 'GND').ref,
                s.R('100k', 'VBAT', 'VBAT_MON').ref, s.R('15k', 'VBAT_MON', 'GND').ref, s.C('100nF', 'VBAT_MON', 'GND').ref]

    s.section('9  CAN', 'To ask the engine computer questions. The bus can carry no order (docs/security.md).')
    can = s.ic('TCAN1051', {1: 'CAN_TX', 4: 'CAN_RX', 6: 'CANL', 7: 'CANH', 8: 'GND'}, {'VCC': '+5V', 'VIO': '+3V3'})
    rt = s.R('120R', 'CANH', 'CAN_T')
    jt = s.part('HDR2', {1: 'CAN_T', 2: 'CANL'}, value='120R')
    jc = s.part('TB3', {1: 'CANH', 2: 'CANL', 3: 'GND'})
    s.connector(jc, 'CAN', ['CANH', 'CANL', 'GND'])
    r['can'] = [can.ref, rt.ref, jt.ref, jc.ref]

    s.section('10  Plugs to the engine computer', 'Wire for wire the same order as the sensor terminals of the COLDREAD board.')
    j1 = s.part('TB8', dict([(i, 'AN%d' % i) for i in range(1, 7)] + [(7, 'V5E'), (8, 'GND')]))
    s.connector(j1, 'Sensors 1 to 6', ['AN1', 'AN2', 'AN3', 'AN4', 'AN5', 'AN6', '5V', 'GND'])
    j2 = s.part('TB8', dict([(i, 'AN%d' % (i + 6)) for i in range(1, 7)] + [(7, 'V5E'), (8, 'GND')]))
    s.connector(j2, 'Sensors 7 to 12', ['AN7', 'AN8', 'AN9', 'AN10', 'AN11', 'AN12', '5V', 'GND'])
    j3 = s.part('TB6', {1: 'CRANKP', 2: 'CRANKN', 3: 'DIN1', 4: 'DIN2', 5: 'DIN3', 6: 'DIN4'})
    s.connector(j3, 'Crank, cam, switches', ['CRK+', 'CRK-', 'DIN1', 'DIN2', 'DIN3', 'DIN4'])
    j4 = s.part('TB6', {1: 'WB', 2: 'WB_RDY', 3: 'KNOCK1', 4: 'GND', 5: 'KNOCK2', 6: 'GND'})
    s.connector(j4, 'Wideband and knock', ['WB', 'RDY', 'KN1', 'GND', 'KN2', 'GND'])
    r['plugs'] = [j1.ref, j2.ref, j3.ref, j4.ref]
    r['tps'] = [s.tp(n).ref for n in ('GND', '+5V', '+3V3', 'VBAT')]

    claims(s)
    return b


def claims(s):
    """What must stay true of the netlist. Each is run by the build, and each can fail."""
    d = lambda x: x      # noqa: E731

    def same_eyes(b):
        out = []
        for n, refs in b.roles['eyes'].items():
            ps = [p for p in b.parts if p.ref in refs]
            out.append(sorted((p.key, p.value, tuple(sorted((k, v.replace(str(n), '#') if v != 'GND' else v) for k, v in p.nets.items()))) for p in ps))
        return len(out) == N_OUT and all(x == out[0] for x in out)

    def same_cells(b):
        out = []
        for n, refs in b.roles['cells'].items():
            ps = [p for p in b.parts if p.ref in refs]
            strip = lambda v: v[:-len(str(n))] + '#' if v.endswith(str(n)) and v not in D.RAILS else v      # noqa: E731
            out.append(sorted((p.key, p.value, tuple(sorted(strip(v) for v in p.nets.values()))) for p in ps))
        return len(out) == N_AN and all(x == out[0] for x in out)

    def megohm(b):
        for n in range(1, N_OUT + 1):
            for p, _pin in D.on(b, 'OUT%d' % n):
                if not (p.key.startswith('TB') or (p.key == 'R1206' and p.value == '510k')):
                    return False
            if sorted(p.key for p, _ in D.on(b, 'OM%d' % n)) != ['R1206', 'R1206']:
                return False
        return True

    def pico_safe(b):
        """Nothing that runs from 5 V or more drives a pin of the Pico."""
        pico = [p for p in b.parts if p.key == 'PICO2'][0]
        for g, pin in GPIO_PIN.items():
            net = pico.nets[str(pin)]
            if net == NC:
                continue
            for p, _ in D.on(b, net):
                if p is pico or p.key[:2] in ('R0', 'C_', 'RP', 'LE', 'BT', '2N', 'BS'):
                    continue
                k = {n: p.nets[x] for n, xs in D.supply(D.CAT[p.key]['sym'] or p.key).items() for x in xs}
                pin_ = [q for q, v in p.nets.items() if v == net][0]
                kind = [q for q in D.PINS[D.CAT[p.key]['sym'] or p.key]['pins'] if q[0] == pin_][0][2]
                if kind == 'input':
                    continue
                if '+5V' in k.values() and k.get('VIO') != '+3V3':
                    return False
        return True

    def all_eight(b):
        for n, refs in b.roles['cells'].items():
            u = [p for p in b.parts if p.ref == refs[0]][0]
            have = sorted(u.nets[pin] for _i, pin, _w in CELL)
            if have != sorted(['LIVE%d' % n, 'POT%d' % n, 'COLD%d' % n, 'WARM%d' % n, '+5V', 'BWIRE', NC, 'GND']) or u.nets['3'] != 'AN%d' % n:
                return False
        return True

    def quiet_start(b):
        return all(len([1 for p, _ in D.on(b, 'S%d_%d' % (bit, n)) if p.key == 'RPACK4' and 'GND' in p.nets.values()]) == 1
                   for n in range(1, N_AN + 1) for bit in range(3)) and any(p.value == '10k' and '+3V3' in p.nets.values() for p, _ in D.on(b, 'SEL_OE'))
    s.claim('The eighteen eyes are the same circuit, part for part', same_eyes)
    s.claim('The twelve sensor cells are the same circuit, part for part', same_cells)
    s.claim('An output wire of the engine computer reaches nothing here but a terminal and two 510 k resistors in series', megohm)
    s.claim('No part that runs from 5 V drives a pin of the Pico', pico_safe)
    s.claim('Every sensor pin can be open, shorted to ground, on 5 V or on the battery wire', all_eight)
    s.claim('Until the Pico has loaded them, the select registers are switched off and every select line is pulled low', quiet_start)
    del d


# --------------------------------------------------------------------------
# Layout: 166 x 124 mm, four layers, ground and 5 V inside
#   top edge      12 V in, the eighteen output wires, the throttle wires, CAN; the eyes hang under their own pins
#   left          supply, then the Pico with its USB on the left edge
#   bottom edge   the sensor plugs, with the twelve cells in two rows above theirs
# --------------------------------------------------------------------------
W, H = 166.0, 124.0
FIDUCIALS = ((W - 8.0, 20.0), (W - 20.0, 92.0), (5.0, 48.0))


def swaps(d):
    """What the layout may exchange. Everything here is a table in the rig's firmware."""
    r = d.roles
    one = lambda refs, pins: [((ref, p),) for ref in refs for p in pins]      # noqa: E731
    digital = [g for g in GPIO_PIN if g < 26]
    return [
        one(r['regs'], BIT), one(r['scans'], IN165), one(r['dacs'], DAC), one(r['sel_pd'], ('1', '2', '3', '4')),
        [((ref, u['+']), (ref, u['-']), (ref, u['out'])) for ref in r['comps'] for u in units('LM2901').values()],
        one([r['pico']], [GPIO_PIN[g] for g in digital]),
    ] + [one(refs[:1], [pin for _i, pin, _w in CELL]) for refs in r['cells'].values()] + [one(refs[:1], ('9', '10', '11')) for refs in r['cells'].values()] + [
        one([pack], ('5', '6', '7', '8')) for pack in r['packs']]


def layout():
    import layouts as L
    import pcb_model as M
    import swap
    from layouts import snap
    d = design()
    r = d.roles
    board = M.Board('double', 'DOUBLE', W, H, d, holes=[(4.6, 4.6, 1.6), (W - 4.6, 4.6, 1.6), (4.6, H - 4.6, 1.6), (W - 4.6, H - 4.6, 1.6)])
    board.plane_layers = ['GND', '+5V']
    board.rails = set(D.RAILS) | {'VSYS', 'VFUSE', 'VIN'}
    board.hv = set(d.hv)
    board.wide = {'VIN': 2, 'VFUSE': 2, 'VBAT': 1, 'VSYS': 1, '+3V3': 0}
    board.lay_first = ['+3V3']
    board.lit = {r['led_p'][0]}
    p = L.Placer(board, d)
    top = H - L.FRONT
    # ---- top edge
    p.terminal(r['power'][0], 15.0, 'top')
    group_x = (104.4, 72.8, 41.2)
    for j, x in zip(r['out_j'], group_x):
        p.terminal(j, x, 'top')
    p.terminal(r['etb_j'], 127.0, 'top')
    p.terminal(r['can'][3], 142.6, 'top')
    # ---- the eyes: each chain of resistors straight down from its own pin
    y1, y2, y3 = H - 21.0, H - 27.0, H - 31.8
    eye_x = {}
    for n, (a, c, e) in r['eyes'].items():
        k, i = (n - 1) // 6, (n - 1) % 6
        x = snap(group_x[k] + 12.7) - 5.08 * i
        eye_x[n] = x
        p.at(a, x, y1, 270)
        p.at(c, x, y2, 270)
        p.at(e, x, y3, 270)
    for (ref, x, y) in zip(r['etb_r'], (129.6, 129.6, 124.4, 124.4), (H - 17.4, H - 21.4, H - 17.4, H - 21.4)):
        p.at(ref, x, y, 270)
    for k, (u, pack) in enumerate(zip(r['comps'], r['packs'])):
        x = (114.0, 96.0, 75.0, 54.0, 35.0)[k]
        p.at(u, x, H - 40.4, 90)
        p.at(pack, x + 7.0, H - 40.4, 0)
    for k, u in enumerate(r['scans']):
        p.at(u, (101.0, 82.0, 62.0)[k], H - 53.0, 90)
    # ---- supply, left
    jx = 15.0
    _j, fuse, d1, tvs, bulk, reg = r['power']
    p.at(fuse, jx + 1.0, H - 18.4, 180)
    p.at(tvs, 6.6, H - 19.8, 90)
    p.at(d1, 15.4, H - 22.8, 0)
    p.at(bulk, 11.6, H - 31.0, 0)
    p.at(reg, 9.4, H - 40.4, 180)
    p.at(r['c_power'][0], 17.8, H - 42.6, 90)
    # ---- the module, USB on the left edge
    p.at(r['pico'], 26.6, 65.0, 90)
    p.at(r['d_sys'], 23.0, 79.6, 180)
    # ---- select registers
    for k, u in enumerate(r['regs']):
        p.at(u, 15.0 + 17.0 * k, 45.4, 90)
    for k, u in enumerate(r['sel_pd']):
        p.at(u, 12.0 + 9.4 * k, 37.2, 90)
    # ---- converters
    p.at(r['dacs'][0], 66.0, 60.0, 0)
    p.at(r['dacs'][1], 82.0, 60.0, 0)
    # ---- plugs
    plug_x = (29.6, 71.4, 108.4, 140.4)
    for j, x in zip(r['plugs'], plug_x):
        p.terminal(j, x, 'bottom')
    # ---- sensor cells, two rows of six
    for n, refs in r['cells'].items():
        col, row = (n - 1) // 2, (n - 1) % 2
        p.at(refs[0], 13.0 + 14.0 * col, (31.6, 20.8)[row], 0)
    # ---- crank, switches, knock, wideband above their plugs
    p.at(r['crank'][0], 97.0, 27.0, 0)
    for i, (q, rs, rg) in enumerate(r['dins']):
        p.at(q, 103.6 + 5.0 * i, 24.0, 90)
    p.at(r['can'][0], 142.4, H - 27.0, 90)
    p.at(r['can'][2], 150.0, H - 18.0, 0)
    p.at(r['btn'], 150.0, 62.0, 0)
    p.at(r['leds'][0], 142.0, 74.0, 0)
    p.at(r['leds'][1], 150.0, 74.0, 0)
    p.at(r['led_p'][0], 158.0, 74.0, 0)
    for i, t in enumerate(r['tps']):
        p.at(t, 160.6, 60.0 - 4.4 * i, 0)
    board.fallback = {}
    for i, g in enumerate(r['knock']):
        for k, ref in enumerate(g):
            board.fallback[ref] = (131.0 + 10.0 * i + 1.0 * k, 25.0 - 1.0 * k)
    for ref in r['mon'][:3]:
        board.fallback[ref] = (56.0, 54.0)
    for ref in r['mon'][3:]:
        board.fallback[ref] = (30.0, 80.0)
    for ref in r['bwire']:
        board.fallback[ref] = (64.0, 53.0)
    for ref in r['wb']:
        board.fallback[ref] = (124.0, 20.0)
    for fx, fy in FIDUCIALS:
        board.reserve(fx - 1.6, fy - 1.6, fx + 1.6, fy + 1.6)
    # names behind the terminals need their own room
    board.reserve(8.0, 9.8, W - 8.0, 16.0)
    board.reserve(8.0, H - 15.4, 20.6, H - 9.8)
    board.reserve(104.0, 34.0, 158.0, 56.0)             # the name
    p.finish()
    board.swapped = swap.optimise(board, swaps(d), board.rails)
    # ---- hand-laid: the high-voltage chains
    pre = []
    for n, (a, c, e) in r['eyes'].items():
        x = snap(eye_x[n])
        ref = r['out_j'][(n - 1) // 6]
        pre.append(('OUT%d' % n, [(ref, str((n - 1) % 6 + 1), 0), (a, '1', -1)], [(0, x, snap(top)), (0, x, snap(y1 + 1.4))], 1))
        pre.append(('OM%d' % n, [(a, '2', 0), (c, '1', -1)], [(0, x, snap(y1 - 1.4)), (0, x, snap(y2 + 1.4))], 1))
    board.preroutes = pre
    j, f, d1, _t, _c, reg = r['power']
    board.power = [('12 V, plug to fuse', 'VIN', (j, '1'), (f, '1'), 0.6), ('12 V, fuse to diode', 'VFUSE', (f, '2'), (d1, '2'), 0.6), ('12 V to the regulator', 'VBAT', (d1, '1'), (reg, '1'), 0.6)]
    px, py = 26.6, 65.0
    board.keepouts_top.append((px - 25.5, py - 7.6, px + 25.5, py + 7.6))
    # ---- legend
    for j, edge in [(r['power'][0], 'top'), (r['etb_j'], 'top'), (r['can'][3], 'top')] + [(x, 'bottom') for x in r['plugs']]:
        L.pin_labels(board, j, d.connectors[j][1], edge=edge, size=1.1)
    for n in range(1, N_OUT + 1):
        board.silk_texts.append((eye_x[n] + 1.9, H - 14.2, str(n), 1.5, 0, 800, 'middle', 0.0))
    board.silk_texts += [
        (131.0, 48.0, 'DOUBLE', 7.6, 0, 800, 'middle', 1.0),
        (131.0, 41.6, 'IT PRETENDS TO BE THE ENGINE', 1.5, 0, 700, 'middle', 0.12),
        (131.0, 38.4, 'BENCH ONLY   REV A   2027', 1.2, 0, 700, 'middle', 0.1),
        (72.0, H - 10.4, '', 1.0, 0, 800, 'middle', 0.0),
        (142.0, 77.0, 'ECU', 1.0, 0, 800, 'middle', 0.04), (150.0, 77.0, 'FAULT', 1.0, 0, 800, 'middle', 0.04), (158.0, 77.0, '5V', 1.0, 0, 800, 'middle', 0.04),
        (150.0, 66.0, 'RUN', 1.2, 0, 800, 'middle', 0.1),
    ]
    board.silk_texts = [t for t in board.silk_texts if t[2]]
    board.silk_back = [
        (W / 2.0, 66.0, 'DOUBLE', 17.0, 0, 800, 'middle', 3.0),
        (W / 2.0, 52.0, 'It pretends to be the engine.', 4.0, 0, 600, 'middle', 0.1),
        (W / 2.0, 44.6, 'THE OUTPUT TERMINALS CARRY ABOUT 400 V OF FLYBACK WHILE COILS FIRE. HANDS OFF.', 1.8, 0, 700, 'middle', 0.06),
        (W / 2.0, 40.4, 'BENCH RESEARCH DESIGN. NEVER FOR ROAD USE.', 1.8, 0, 700, 'middle', 0.06),
        (W / 2.0, 30.0, 'github.com/lumidren/coldread', 2.2, 0, 600, 'middle', 0.05),
    ]
    board.fiducials = list(FIDUCIALS)
    return board
