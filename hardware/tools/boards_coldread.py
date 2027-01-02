# -*- coding: utf-8 -*-
"""COLDREAD: the engine computer.

Two processors and a wall between them.

  the clever one    Teensy 4.1 on sockets. Decides everything.
  the safety core   Raspberry Pi Pico 2. Its own regulator, its own view of the crank, of every output current, of the
                    sensors and of every command, and the only hand on the gate supply, on each output's second input
                    and on the main relay. It can only take away.

Eighteen outputs, one circuit each, all the same, because anything may be plugged into any of them:

  OUT -- ignition IGBT -- 20 milliohm -- ground        gate = clever AND safe, from a supply the safety core switches
   |         a current amplifier on the 20 milliohm, a comparator with its own threshold
   +-- 1 megohm divider: how long the flyback lasts, and the voltage in the 20 mA test
   +-- a high-voltage transistor to one shared 20 mA sink
"""
import os
import sys

sys.dont_write_bytecode = True
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import design as D  # noqa: E402
from boards_double import BIT, DAC, GPIO_PIN, IN165, pico_nets  # noqa: E402
from design import NC, units  # noqa: E402

N_OUT, N_AN, N_DIN = 18, 12, 4
CH = range(1, N_OUT + 1)
# Teensy 4.1, outer rows, from the USB end (docs/research/processor-facts.md, section 4)
TEENSY_L = ['GND'] + list(range(0, 13)) + ['3V3'] + list(range(24, 33))
TEENSY_R = ['VIN', 'GND', '3V3'] + list(range(23, 12, -1)) + ['GND'] + list(range(41, 32, -1))
# Signals that need one peripheral; everything else may sit on any pin
TEENSY_FIXED = {11: 'MOSI', 12: 'MISO', 13: 'SCK', 27: 'SCAN_CK', 39: 'SCAN_Q', 22: 'CAN_TX', 23: 'CAN_RX', 34: 'T_RX', 35: 'T_TX', 18: 'SDA', 19: 'SCL', 15: 'CRANK_T', 36: 'CMD_E'}
TEENSY_FREE = ['CMD%d' % n for n in CH] + ['SCAN_LD', 'CSA0', 'CSA1', 'CSA2', 'CS_EN', 'HB_T', 'WB_RDYT', 'ETB_A', 'ETB_B', 'ETB_DIAG', 'LED_T']
TEENSY_ANY = [p for p in range(42) if p not in TEENSY_FIXED]
PICO_USE = ['CRANK_S', 'SEE_CK', 'SEE_LD', 'SEE_Q', 'SF_CK', 'SF_D', 'SF_LAT', 'SF_OE', 'SSCK', 'SMOSI', 'SMISO', 'SCS1', 'SCS2', 'SCS3', 'SCS4', 'S_TX', 'S_RX', 'HB_S', 'GATE_ON', 'RLY_ON',
            'BENCH', 'LED_S1', 'LED_S2']
ADC_IN = ('4', '5', '6', '7', '8', '9', '10', '11')
MUX_IN = ('13', '14', '15', '12', '1', '5', '2', '4')


def design():
    s = D.Sheet('coldread', 'COLDREAD: the engine computer', 'It has never met your engine.')
    b = s.b
    b.key = 'coldread'
    r = b.roles
    b.hv = set('OUT%d' % n for n in CH) | set('OM%d' % n for n in CH)

    # ------------------------------------------------------------------ supply
    s.section('1  Logic supply', 'One 12 V feed for the electronics, apart from the feed for the loads. A step-down regulator makes 5 V for the clever half. '
              'The safety core has a linear regulator of its own, straight from the battery.')
    j1 = s.part('TB2', {1: 'VIN', 2: 'GND'})
    s.connector(j1, 'Logic supply, 12 V', ['12V', 'GND'])
    f1 = s.part('FUSE', {1: 'VIN', 2: 'VFUSE'})
    d1 = s.part('B340A', {1: 'VBAT', 2: 'VFUSE'})
    t1 = s.part('SMCJ18A', {1: 'VFUSE', 2: 'GND'})
    cb = s.part('CP220', {1: 'VBAT', 2: 'GND'}, value='220u 50V')
    u1 = s.part('LM2596S', {1: 'VBAT', 2: 'SW', 3: 'GND', 4: '+5V', 5: 'GND'})
    ci = s.C('4.7uF', 'VBAT', 'GND', (u1.ref, '1'))
    d2 = s.part('B340A', {1: 'SW', 2: 'GND'})
    l1 = s.part('L33', {1: 'SW', 2: '+5V'}, value='33uH')
    co = s.part('CP330', {1: '+5V', 2: 'GND'}, value='330u 35V')
    co2 = s.C('10uF', '+5V', 'GND', (l1.ref, '2'))
    u2 = s.part('AZ1117', {1: 'GND', 2: '+3V3', 3: '+5V'})
    c3 = [s.C('10uF', '+5V', 'GND', (u2.ref, '3')).ref, s.C('10uF', '+3V3', 'GND', (u2.ref, '2')).ref]
    u3 = s.part('L78M05', {1: 'VBAT', 2: 'GND', 3: '+5VS'})
    c4 = [s.C('1uF', 'VBAT', 'GND', (u3.ref, '1')).ref, s.C('10uF', '+5VS', 'GND', (u3.ref, '3')).ref]
    r.update(j_pwr=j1.ref, fuse=f1.ref, d_in=d1.ref, tvs_in=t1.ref, c_in=cb.ref, buck=u1.ref, c_buck=ci.ref, d_buck=d2.ref, coil=l1.ref, c_out=co.ref, c_out2=co2.ref, ldo=u2.ref, c_ldo=c3, reg_s=u3.ref, c_reg=c4)
    lp, ls = s.led('GREEN', 'LP3', 'GND'), s.led('GREEN', 'LPS', 'GND')
    r['led_pwr'] = [lp.ref, ls.ref]
    r['led_pwr_r'] = [s.R('1k', '+3V3', 'LP3', (lp.ref, '2')).ref, s.R('1k', '+3V3S', 'LPS', (ls.ref, '2')).ref]
    for net in ('GND', 'VIN', 'VBAT', 'BATT', 'VGATE', '+5V', '+5VA', 'VTEENSY', 'VSYS'):
        s.flag(net)

    s.section('2  Load supply', 'The feed for injectors, coils and the throttle motor comes in at both ends of the board and runs along the output terminals. Fuse it outside the board.')
    r['j_batt'] = []
    for side in ('left', 'right'):
        j = s.part('TB4', {1: 'BATT', 2: 'BATT', 3: 'GND', 4: 'GND'})
        s.connector(j, 'Load supply, %s end' % side, ['BATT', 'BATT', 'GND', 'GND'])
        r['j_batt'].append(j.ref)
    r['batt'] = [s.part('SMCJ18A', {1: 'BATT', 2: 'GND'}).ref, s.part('CP220', {1: 'BATT', 2: 'GND'}, value='220u 50V').ref, s.part('CP220', {1: 'BATT', 2: 'GND'}, value='220u 50V').ref]

    # ------------------------------------------------------------------ processors
    s.section('3  The clever processor', 'Teensy 4.1 on two socket strips, so that it can be taken out and flashed on a desk. A diode keeps its USB port from feeding the board.')
    free = dict(zip(TEENSY_ANY, TEENSY_FREE))
    assert len(TEENSY_ANY) == len(TEENSY_FREE), (len(TEENSY_ANY), len(TEENSY_FREE))
    name = lambda x: {'GND': 'GND', 'VIN': 'VTEENSY', '3V3': NC}.get(x) if isinstance(x, str) else TEENSY_FIXED.get(x) or free[x]      # noqa: E731
    jl = s.part('SOCKET24', dict((i + 1, name(x)) for i, x in enumerate(TEENSY_L)), value='Teensy 4.1 left')
    jr = s.part('SOCKET24', dict((i + 1, name(x)) for i, x in enumerate(TEENSY_R)), value='Teensy 4.1 right')
    dt = s.part('B340A', {1: 'VTEENSY', 2: '+5V'})
    r.update(tl=jl.ref, tr=jr.ref, d_teensy=dt.ref, c_teensy=s.C('10uF', 'VTEENSY', 'GND', (jr.ref, '1')).ref)
    b.module_pins = {jl.ref: [(str(i + 1), 'Teensy %s' % x) for i, x in enumerate(TEENSY_L)], jr.ref: [(str(i + 1), 'Teensy %s' % x) for i, x in enumerate(TEENSY_R)]}
    b.module_names = {jl.ref: 'Teensy 4.1, left row from the USB end', jr.ref: 'Teensy 4.1, right row from the USB end'}
    b.teensy = {jl.ref: TEENSY_L, jr.ref: TEENSY_R}
    lt = s.led('AMBER', 'LTA', 'GND')
    r['led_t'] = (lt.ref, s.R('470R', 'LED_T', 'LTA', (lt.ref, '2')).ref)

    s.section('4  The safety core', 'Raspberry Pi Pico 2 on its own 5 V. What joins it to the clever half: a serial pair and a heartbeat, each through 330 ohm, and the command wires it listens to.')
    gpio = dict(zip(range(23), PICO_USE))
    gpio.update({26: 'VGATE_MON', 27: 'V5S_MON'})
    nets = pico_nets(gpio, 'VSYS')
    nets[36] = '+3V3S'
    pico = s.part('PICO2', nets)
    b.pinmap = gpio
    ds = s.part('B340A', {1: 'VSYS', 2: '+5VS'})
    r.update(pico=pico.ref, d_pico=ds.ref, c_pico=[s.C('10uF', 'VSYS', 'GND', (pico.ref, '39')).ref, s.C('10uF', '+3V3S', 'GND', (pico.ref, '36')).ref])
    r['link'] = [s.R('330R', 'T_TX', 'S_RX').ref, s.R('330R', 'S_TX', 'T_RX').ref, s.R('330R', 'HB_T', 'HB_S').ref]
    l1_, l2_ = s.led('GREEN', 'LS1A', 'GND'), s.led('RED', 'LS2A', 'GND')
    r['led_s'] = [l1_.ref, l2_.ref]
    r['led_s_r'] = [s.R('470R', 'LED_S1', 'LS1A', (l1_.ref, '2')).ref, s.R('470R', 'LED_S2', 'LS2A', (l2_.ref, '2')).ref]
    r['mon'] = [s.R('10k', 'VGATE', 'VGATE_MON').ref, s.R('15k', 'VGATE_MON', 'GND').ref, s.R('10k', '+5VS', 'V5S_MON').ref, s.R('15k', 'V5S_MON', 'GND').ref]

    s.section('5  Gate supply: link, then safety core', 'No gate can rise without this supply. It comes from the safety core\'s own 5 V, through a link that a person must fit, then through a '
              'transistor that only the safety core can turn on.')
    jb = s.part('HDR2', {1: '+5VS', 2: 'VLINK'}, value='BENCH')
    jb.shunt = True
    q1 = s.part('AO3401A', {1: 'VGG', 2: 'VLINK', 3: 'VGATE'})
    q2 = s.part('2N7002', {1: 'GATE_ON', 2: 'GND', 3: 'VGD'})
    r['gate'] = [jb.ref, q1.ref, q2.ref]
    r['gate_rc'] = [s.R('100k', 'VLINK', 'VGG', (q1.ref, '1')).ref, s.R('1k', 'VGG', 'VGD', (q2.ref, '3')).ref, s.R('10k', 'GATE_ON', 'GND', (q2.ref, '1')).ref, s.C('1uF', 'VGATE', 'GND', (q1.ref, '3')).ref,
                    s.R('10k', 'VLINK', 'BENCH', (jb.ref, '2')).ref, s.R('15k', 'BENCH', 'GND').ref]
    la = s.led('RED', 'LARM', 'GND')
    r['led_arm'] = (la.ref, s.R('1k', 'VGATE', 'LARM', (la.ref, '2')).ref)

    # ------------------------------------------------------------------ outputs
    s.section('6  Eighteen outputs', 'One circuit, eighteen times. The IGBT clamps itself at about 400 V, so a coil can fly and an injector closes fast. Its current goes through 20 milliohm. '
              'The divider feeds a comparator and the voltage reading. The small transistor puts the shared 20 mA test current on the wire.')
    r['ch'] = {}
    r['j_out'] = []
    for k in range(6):                          # three outputs a block; on the board they read OUT, BATT, OUT, BATT from the left
        a, b_, c = 3 * k + 1, 3 * k + 2, 3 * k + 3
        j = s.part('TB6', {6: 'OUT%d' % a, 5: 'BATT', 4: 'OUT%d' % b_, 3: 'BATT', 2: 'OUT%d' % c, 1: 'BATT'})
        s.connector(j, 'Outputs %d to %d, each with its battery wire' % (a, c), ['BATT', 'OUT%d' % c, 'BATT', 'OUT%d' % b_, 'BATT', 'OUT%d' % a])
        r['j_out'].append(j.ref)
    for n in CH:
        k = str(n)
        if n % 3 == 1:
            s.section('6.%d  Outputs %d to %d' % (n // 3 + 1, n, n + 2), 'One of six identical groups.')
        q = s.part('IGBT', {1: 'GATE' + k, 2: 'OUT' + k, 3: 'E' + k})
        rs = s.R('20m', 'E' + k, 'GND', size='2512')
        u = s.ic('INA180A1', {1: 'RAW' + k, 2: 'GND', 3: 'E' + k, 4: 'GND', 5: '+5V'}, {'GND': 'GND', 'V+': '+5V'})
        ri, cf = s.R('1k', 'RAW' + k, 'I' + k), s.C('1nF', 'I' + k, 'GND')
        rg, rp = s.R('330R', 'G' + k, 'GATE' + k), s.R('100k', 'GATE' + k, 'GND')      # the IGBT has 1.6 k and 16 k of its own inside
        h1, h2, h3 = s.R('510k', 'OUT' + k, 'OM' + k, size='1206'), s.R('510k', 'OM' + k, 'V' + k, size='1206'), s.R('39k', 'V' + k, 'GND')
        qs = s.part('FMMT459', {1: 'B' + k, 2: 'SINK', 3: 'OUT' + k})
        rb = s.R('1k', 'SK' + k, 'B' + k)
        r['ch'][n] = dict(q=q.ref, rs=rs.ref, u=u.ref, uc=u.caps[0], ri=ri.ref, cf=cf.ref, rg=rg.ref, rp=rp.ref, h1=h1.ref, h2=h2.ref, h3=h3.ref, qs=qs.ref, rb=rb.ref)

    s.section('7  Two keys for every gate', 'Each gate is an AND of a command from the clever processor and a permission from the safety core. Both lines are pulled low, so a dead or missing processor means off. '
              'These chips run only from the switched gate supply.')
    gates = [('CMD%d' % n, 'SAFE%d' % n, 'G%d' % n) for n in CH] + [('CMD_E', 'SAFE_E', 'G_E')]
    r['ands'], r['and_pd'] = [], []
    for k in range(5):
        nets = {}
        for i, (_unit, u) in enumerate(sorted(units('AHCT08').items())):
            a = gates[4 * k + i] if 4 * k + i < len(gates) else ('GND', 'GND', NC)
            nets[u['in'][0]], nets[u['in'][1]], nets[u['out']] = a
        r['ands'].append(s.ic('AHCT08', nets, {'VCC': 'VGATE', 'GND': 'GND'}).ref)
    low = [g[0] for g in gates] + [NC] + [g[1] for g in gates] + [NC]
    for k in range(10):
        r['and_pd'].append(s.pack('100k', [(x, 'GND') for x in low[4 * k:4 * k + 4]]).ref)      # the two spare slots are grounded too: the layout may move a signal there

    s.section('8  The safety core\'s registers', 'It sets the nineteen permissions through three latches whose outputs start switched off, and reads back every command through three shift registers.')
    chain, r['safe'] = 'SF_D', []
    for k in range(3):
        nets = {14: chain, 11: 'SF_CK', 12: 'SF_LAT', 10: '+3V3S', 13: 'SF_OE', 9: 'SF_Q%d' % (k + 1) if k < 2 else NC}
        for i, pin in enumerate(BIT):
            j = 8 * k + i
            nets[pin] = gates[j][1] if j < len(gates) else NC
        r['safe'].append(s.ic('AHC595', nets, {'VCC': '+3V3S'}).ref)
        chain = 'SF_Q%d' % (k + 1)
    r['sf_oe'] = s.R('10k', '+3V3S', 'SF_OE', (r['safe'][0], '13')).ref
    chain, r['see'] = 'GND', []
    for k in range(3):
        nets = {1: 'SEE_LD', 2: 'SEE_CK', 15: 'GND', 10: chain, 7: NC, 9: 'SEE_Q' if k == 2 else 'SEE_Q%d' % (k + 1)}
        for i, pin in enumerate(IN165):
            j = 8 * k + i
            nets[pin] = gates[j][0] if j < len(gates) else 'GND'
        r['see'].append(s.ic('LV165', nets, {'VCC': '+3V3S'}).ref)
        chain = 'SEE_Q%d' % (k + 1)

    s.section('9  Thresholds and comparators', 'Every output has its own current threshold, 0.4 V per ampere, and its own flyback timer input. The comparators pull their lines low, with pull-ups to 3.3 V.')
    r['dacs'] = []
    for k in range(3):
        nets = {1: 'GND', 2: ('GND', '+3V3', NC)[k], 8: '+3V3', 9: '+3V3', 15: 'SDA', 16: 'SCL'}
        for i, pin in enumerate(DAC):
            n = 8 * k + i + 1
            nets[pin] = 'TH%d' % n if n <= N_OUT else NC
        r['dacs'].append(s.ic('DAC7578', nets, {'AVDD': '+3V3'}).ref)
    r['i2c'] = [s.R('2.2k', '+3V3', 'SDA', (r['dacs'][1], '15')).ref, s.R('2.2k', '+3V3', 'SCL', (r['dacs'][1], '16')).ref]
    lines = [('I%d' % n, 'TH%d' % n, 'TRIP%d' % n) for n in CH] + [None, None]
    flies = [('V%d' % n, 'FLYREF', 'FLY%d' % n) for n in CH] + [None, None]
    for role, todo in (('c_trip', lines), ('c_fly', flies)):
        r[role] = []
        for k in range(5):
            nets = {}
            for i, (_unit, u) in enumerate(sorted(units('LM2901').items())):
                x = todo[4 * k + i] or ('GND', '+3V3', NC)
                nets[u['+']], nets[u['-']], nets[u['out']] = x
            r[role].append(s.ic('LM2901', nets, {'V+': '+5V', 'V-': 'GND'}).ref)
    outs = [x[2] for x in lines[:18]] + [x[2] for x in flies[:18]]
    r['pull'] = [s.pack('4.7k', [(x, '+3V3') for x in outs[4 * k:4 * k + 4]]).ref for k in range(9)]
    r['flyref'] = [s.R('240k', 'BATT', 'FLYREF').ref, s.R('10k', 'FLYREF', 'GND').ref, s.C('10nF', 'FLYREF', 'GND').ref]

    s.section('10  Scan chain', 'Forty lines, eighteen trips, eighteen flybacks and four switches, go into the Teensy through one shift chain, about once a microsecond.')
    scan = outs + ['DIN%dF' % n for n in range(1, N_DIN + 1)]
    chain, r['scan'] = 'GND', []
    for k in range(5):
        nets = {1: 'SCAN_LD', 2: 'SCAN_CK', 15: 'GND', 10: chain, 7: NC, 9: 'SCAN_Q' if k == 4 else 'SCAN_Q%d' % (k + 1)}
        for i, pin in enumerate(IN165):
            nets[pin] = scan[8 * k + i]
        r['scan'].append(s.ic('LV165', nets, {'VCC': '+3V3'}).ref)
        chain = 'SCAN_Q%d' % (k + 1)

    s.section('11  Converters', 'Five eight-input converters for the clever processor, four for the safety core. Each measures every output current and every sensor pin for itself, so neither has to believe the other.')
    want = ['I%d' % n for n in CH] + ['ANF%d' % n for n in range(1, N_AN + 1)] + ['VDIF', 'VMB', 'VBATS', 'KN1', 'KN2', 'WBF', 'ETB_I', 'V5H', 'GND', 'GND']
    r['adc_t'], r['adc_s'] = [], []
    for k in range(5):
        nets = {1: 'CS%d' % (k + 1), 14: 'MOSI', 15: 'MISO', 16: 'SCK'}
        nets.update(dict(zip(ADC_IN, want[8 * k:8 * k + 8])))
        r['adc_t'].append(s.ic('ADC128S102', nets, {'AVCC': '+5V', 'DVCC': '+3V3', 'AGND': 'GND', 'DGND': 'GND'}).ref)
        s.C('1uF', '+5V', 'GND', (r['adc_t'][-1], '2'))
    want = ['I%d' % n for n in CH] + ['ANF%d' % n for n in range(1, N_AN + 1)] + ['KN1', 'KN2']
    for k in range(4):
        nets = {1: 'SCS%d' % (k + 1), 14: 'SMOSI', 15: 'SMISO', 16: 'SSCK'}
        nets.update(dict(zip(ADC_IN, want[8 * k:8 * k + 8])))
        r['adc_s'].append(s.ic('ADC128S102', nets, {'AVCC': '+5VS', 'DVCC': '+3V3S', 'AGND': 'GND', 'DGND': 'GND'}).ref)
        s.C('1uF', '+5VS', 'GND', (r['adc_s'][-1], '2'))
    dec = s.ic('HC138', {1: 'CSA0', 2: 'CSA1', 3: 'CSA2', 4: 'CS_EN', 5: 'GND', 6: '+3V3', 15: 'CS1', 14: 'CS2', 13: 'CS3', 12: 'CS4', 11: 'CS5', 10: 'LAT', 9: NC, 7: NC}, {'VCC': '+3V3'})
    r['dec'] = dec.ref
    r['cs_pu'] = s.R('10k', '+3V3', 'CS_EN', (dec.ref, '4')).ref
    r['vb'] = [s.R('30.1k', 'BATT', 'VBATS').ref, s.R('10k', 'VBATS', 'GND').ref, s.C('10nF', 'VBATS', 'GND').ref, s.R('10k', '+5V', 'V5H').ref, s.R('10k', 'V5H', 'GND').ref]

    s.section('12  Test current and the voltage across a load', 'One precise 20 mA sink, shared by the eighteen small transistors, used on one output at a time. Three switches pick a divider; an amplifier of 47 '
              'compares it with the same divider on the battery. It rests at 1 V, so that dividers of one percent cannot push it below ground. So a coil of half an ohm can be told from nothing.')
    picks = ['V%d' % n for n in CH] + ['VBD', 'GND', 'GND', 'GND', 'GND', 'GND']
    r['mux'] = []
    for k in range(3):
        nets = {3: 'VMUX', 6: 'MUXE%d' % (k + 1), 7: 'GND', 9: 'MUXA2', 10: 'MUXA1', 11: 'MUXA0'}
        nets.update(dict(zip(MUX_IN, picks[8 * k:8 * k + 8])))
        r['mux'].append(s.ic('HCT4051', nets, {'VCC': '+5V', 'VEE': 'GND'}).ref)
    am = s.ic('TLV9064', {3: 'VMUX', 2: 'VMB', 1: 'VMB', 5: 'VBD', 6: 'VBB', 7: 'VBB', 10: 'DP', 9: 'DN', 8: 'VDIF', 12: 'SREF', 13: 'SFB', 14: 'SGATE'}, {'V+': '+5V', 'V-': 'GND'})
    r['amp'] = am.ref
    r['amp_r'] = [s.R('10k', 'VBB', 'DP', (am.ref, '10')).ref, s.R('470k', 'DP', 'SREF', (am.ref, '10')).ref, s.R('10k', 'VMB', 'DN', (am.ref, '9')).ref, s.R('470k', 'DN', 'VDIF', (am.ref, '9')).ref]
    r['vbd'] = [s.R('510k', 'BATT', 'VBM', size='1206').ref, s.R('510k', 'VBM', 'VBD', size='1206').ref, s.R('39k', 'VBD', 'GND').ref]
    qk = s.part('2N7002', {1: 'SGATE', 2: 'SRC', 3: 'SINK'})
    r['sink'] = [qk.ref, s.R('49.9R', 'SRC', 'GND', (qk.ref, '2')).ref, s.R('1k', 'SRC', 'SFB', (am.ref, '13')).ref, s.C('1nF', 'SGATE', 'SFB', (am.ref, '14')).ref,
                 s.R('23.2k', '+3V3', 'SREF', (am.ref, '12')).ref, s.R('10k', 'SREF', 'GND', (am.ref, '12')).ref, s.C('100nF', 'SREF', 'GND', (am.ref, '12')).ref]

    s.section('13  Slow lines of the clever half', 'Five latches: which output gets the test current, which divider is read, which sensor pin has its pull-up.')
    bits = ['SK%d' % n for n in CH] + ['MUXA0', 'MUXA1', 'MUXA2', 'MUXE1', 'MUXE2', 'MUXE3']
    chain, r['regs'] = 'MOSI', []
    for k in range(3):
        nets = {14: chain, 11: 'SCK', 12: 'LAT', 10: '+3V3', 13: 'GND', 9: 'RQ%d' % (k + 1)}
        nets.update(dict(zip(BIT, bits[8 * k:8 * k + 8])))
        r['regs'].append(s.ic('AHC595', nets, {'VCC': '+3V3'}).ref)
        chain = 'RQ%d' % (k + 1)
    ups = ['PU%d' % n for n in range(1, N_AN + 1)] + [NC] * 4
    for k in range(2):
        nets = {14: chain, 11: 'SCK', 12: 'LAT', 10: '+5V', 13: 'GND', 9: 'RQ4' if k == 0 else NC}
        nets.update(dict(zip(BIT, ups[8 * k:8 * k + 8])))
        r['regs'].append(s.ic('AHCT595', nets, {'VCC': '+5V'}).ref)
        chain = 'RQ4'

    # ------------------------------------------------------------------ inputs
    s.section('14  Twelve sensor pins', 'Each has a 2.49 k pull-up that can be switched on, a 1 M pull-down, and 10 k in front of both converters. Battery voltage on a pin does no harm.')
    fa = s.part('FUSE05', {1: '+5V', 2: '+5VA'})
    r['f5va'] = fa.ref
    r['an'] = {}
    for n in range(1, N_AN + 1):
        k = str(n)
        q = s.part('BSS84', {1: 'PU' + k, 2: '+5VA', 3: 'PD' + k})
        r['an'][n] = [q.ref, s.R('2.49k', 'PD' + k, 'AN' + k).ref, s.R('1M', 'AN' + k, 'GND').ref, s.R('10k', 'AN' + k, 'ANF' + k).ref, s.C('10nF', 'ANF' + k, 'GND').ref]

    s.section('15  Crank', 'A pick-up coil or a Hall sensor. Two comparators on the safety supply, one for each processor, so that neither can silence the other. The link puts a pull-up on the wire for an open-collector sensor.')
    uc = s.ic('LM2903', {3: 'CP', 2: 'CN', 1: 'CRANK_T', 5: 'CP', 6: 'CN', 7: 'CRANK_S'}, {'V+': '+5VS', 'V-': 'GND'})
    dp, dn = s.part('BAV99', {1: 'GND', 2: '+5VS', 3: 'CP'}), s.part('BAV99', {1: 'GND', 2: '+5VS', 3: 'CN'})
    jh = s.part('HDR2', {1: 'HALLPU', 2: 'CRANKP'}, value='HALL')
    jh.shunt = True
    r['crank'] = [uc.ref, dp.ref, dn.ref, jh.ref]
    r['crank_rc'] = [s.R('10k', 'CRANKP', 'CP').ref, s.R('10k', 'CRANKN', 'CN').ref, s.R('100k', 'CP', 'V25S').ref, s.R('100k', 'CN', 'V25S').ref, s.C('1nF', 'CP', 'CN').ref, s.R('470k', 'CRANK_S', 'CP').ref,
                     s.R('4.7k', '+3V3', 'CRANK_T').ref, s.R('4.7k', '+3V3S', 'CRANK_S').ref, s.R('10k', '+5VS', 'V25S').ref, s.R('10k', 'V25S', 'GND').ref, s.C('1uF', 'V25S', 'GND').ref,
                     s.R('4.7k', '+5VA', 'HALLPU').ref]

    s.section('16  Cam and switches', 'Four inputs with a pull-up, a series resistor and a clamp.')
    r['din'] = {}
    for n in range(1, N_DIN + 1):
        k = str(n)
        dd = s.part('BAV99', {1: 'GND', 2: '+3V3', 3: 'DIN' + k + 'F'})
        r['din'][n] = [dd.ref, s.R('4.7k', '+5VA', 'DIN' + k).ref, s.R('10k', 'DIN' + k, 'DIN' + k + 'F').ref, s.C('1nF', 'DIN' + k + 'F', 'GND').ref]

    s.section('17  Knock', 'Two microphones. Each goes through a gain of ten, a band-pass at about 6.5 kHz, a rectifier and a smoother. Everything swings round 2.5 V.')
    r['v25k'] = [s.R('1k', '+5V', 'V25K').ref, s.R('1k', 'V25K', 'GND').ref, s.C('10uF', 'V25K', 'GND').ref]
    r['knock'] = []
    for n in (1, 2):
        k = str(n)
        K = lambda x: 'K%s%s' % (k, x)      # noqa: E731,B023
        u = s.ic('TLV9064', {3: 'V25K', 2: K('A'), 1: K('B'), 5: 'V25K', 6: K('D'), 7: K('E'), 10: 'V25K', 9: K('F'), 8: K('G'), 12: K('J'), 13: 'KN' + k, 14: 'KN' + k}, {'V+': '+5V', 'V-': 'GND'})
        # G is the amplifier's output. One diode lets it push the output node H up; the other, from the summing node F to G, holds the
        # amplifier when it swings down. So the middle of the pair is G, its free anode F and its free cathode H.
        dr = s.part('BAV99', {1: K('F'), 2: K('H'), 3: K('G')}, (u.ref, '8'))
        r['knock'].append([u.ref, dr.ref] + [x.ref for x in (
            s.C('100nF', 'KNOCK' + k, K('C0')), s.R('10k', K('C0'), K('A'), (u.ref, '2')), s.R('100k', K('A'), K('B'), (u.ref, '2')), s.R('1M', 'KNOCK' + k, 'GND'),
            s.R('30.1k', K('B'), K('M'), (u.ref, '1')), s.R('5.76k', K('M'), 'V25K'), s.C('1nF', K('M'), K('D'), (u.ref, '6')), s.C('1nF', K('M'), K('E'), (u.ref, '7')), s.R('121k', K('D'), K('E'), (u.ref, '6')),
            s.R('10k', K('E'), K('F'), (u.ref, '9')), s.R('10k', K('F'), K('H')), s.R('10k', K('H'), K('J'), (u.ref, '12')), s.C('33nF', K('J'), 'GND', (u.ref, '12')))])

    s.section('18  Wideband, throttle bridge, main relay', 'The mixture sensor has its own controller outside the board, which gives 0 to 5 V and a ready line. The throttle bridge needs both keys, like every output. '
              'The relay belongs to the safety core alone: wire the load supply through it.')
    dw = s.part('BAV99', {1: 'GND', 2: '+3V3', 3: 'WB_RDYT'})
    r['wb'] = [dw.ref, s.R('10k', 'WB', 'WBF').ref, s.R('100k', 'WBF', 'GND').ref, s.C('10nF', 'WBF', 'GND').ref, s.R('10k', 'WB_RDY', 'WB_RDYT').ref, s.R('15k', 'WB_RDYT', 'GND').ref]
    vn = {1: 'MOTP', 25: 'MOTP', 30: 'MOTP', 33: 'MOTP', 15: 'MOTN', 16: 'MOTN', 21: 'MOTN', 32: 'MOTN', 3: 'BATT', 13: 'BATT', 23: 'BATT', 31: 'BATT', 12: 'BATT', 4: 'INA', 10: 'INB', 5: 'ETB_DIAG', 9: 'ETB_DIAG',
          6: 'GND', 7: 'G_E', 8: 'CSENSE', 11: NC, 2: NC, 14: NC, 17: NC, 22: NC, 24: NC, 29: NC, 18: 'GND', 19: 'GND', 20: 'GND', 26: 'GND', 27: 'GND', 28: 'GND'}
    br = s.part('VNH5019', vn)
    r['etb'] = [br.ref, s.part('CP220', {1: 'BATT', 2: 'GND'}, value='220u 50V').ref, s.C('100nF', 'BATT', 'GND', (br.ref, '3')).ref, s.R('1k', 'ETB_A', 'INA', (br.ref, '4')).ref, s.R('1k', 'ETB_B', 'INB', (br.ref, '10')).ref,
                s.R('3.3k', '+3V3', 'ETB_DIAG', (br.ref, '5')).ref, s.R('1.5k', 'CSENSE', 'GND', (br.ref, '8')).ref, s.R('10k', 'CSENSE', 'ETB_I').ref, s.C('10nF', 'ETB_I', 'GND').ref, s.R('10k', 'G_E', 'GND', (br.ref, '7')).ref]
    je = s.part('TB2', {1: 'MOTP', 2: 'MOTN'})
    s.connector(je, 'Throttle motor', ['MOT+', 'MOT-'])
    qr = s.part('AO3400A', {1: 'RLY_ON', 2: 'GND', 3: 'RLY'})
    dq = s.part('B340A', {1: 'VBAT', 2: 'RLY'})
    jq = s.part('TB2', {1: 'VBAT', 2: 'RLY'})
    s.connector(jq, 'Main relay coil', ['12V', 'RLY'])
    r.update(j_etb=je.ref, relay=[qr.ref, dq.ref, jq.ref, s.R('10k', 'RLY_ON', 'GND', (qr.ref, '1')).ref])

    s.section('19  CAN', 'It may ask. It may not order (docs/security.md).')
    can = s.ic('TCAN1051', {1: 'CAN_TX', 4: 'CAN_RX', 6: 'CANL', 7: 'CANH', 8: 'GND'}, {'VCC': '+5V', 'VIO': '+3V3'})
    rt = s.R('120R', 'CANH', 'CAN_T')
    jt = s.part('HDR2', {1: 'CAN_T', 2: 'CANL'}, value='120R')
    jc = s.part('TB3', {1: 'CANH', 2: 'CANL', 3: 'GND'})
    s.connector(jc, 'CAN', ['CANH', 'CANL', 'GND'])
    r['can'] = [can.ref, rt.ref, jt.ref, jc.ref]

    s.section('20  Sensor terminals', 'The first four blocks match the plugs of the DOUBLE rig, wire for wire.')
    j1 = s.part('TB8', dict([(i, 'AN%d' % i) for i in range(1, 7)] + [(7, '+5VA'), (8, 'GND')]))
    s.connector(j1, 'Sensors 1 to 6', ['AN1', 'AN2', 'AN3', 'AN4', 'AN5', 'AN6', '5V', 'GND'])
    j2 = s.part('TB8', dict([(i, 'AN%d' % (i + 6)) for i in range(1, 7)] + [(7, '+5VA'), (8, 'GND')]))
    s.connector(j2, 'Sensors 7 to 12', ['AN7', 'AN8', 'AN9', 'AN10', 'AN11', 'AN12', '5V', 'GND'])
    j3 = s.part('TB6', {1: 'CRANKP', 2: 'CRANKN', 3: 'DIN1', 4: 'DIN2', 5: 'DIN3', 6: 'DIN4'})
    s.connector(j3, 'Crank, cam, switches', ['CRK+', 'CRK-', 'DIN1', 'DIN2', 'DIN3', 'DIN4'])
    j4 = s.part('TB6', {1: 'WB', 2: 'WB_RDY', 3: 'KNOCK1', 4: 'GND', 5: 'KNOCK2', 6: 'GND'})
    s.connector(j4, 'Wideband and knock', ['WB', 'RDY', 'KN1', 'GND', 'KN2', 'GND'])
    j5 = s.part('TB4', {1: '+5VA', 2: 'GND', 3: 'VBAT', 4: 'GND'})
    s.connector(j5, 'Supply for sensors', ['5V', 'GND', '12V', 'GND'])
    r['plugs'] = [j1.ref, j2.ref, j3.ref, j4.ref, j5.ref]
    r['tps'] = [s.tp(n).ref for n in ('GND', '+5V', '+3V3', '+5VS', '+3V3S', 'VGATE', 'BATT', 'VBAT')]
    claims(s)
    return b


# --------------------------------------------------------------------------
# What must stay true of the netlist
# --------------------------------------------------------------------------
def claims(s):
    def part(b, ref):
        return [p for p in b.parts if p.ref == ref][0]

    def keys(b, net, but=()):
        return sorted(p.key for p, _ in D.on(b, net) if p.ref not in but)

    def teensy_nets(b):
        return set(n for ref in (b.roles['tl'], b.roles['tr']) for n in part(b, ref).nets.values()) - {NC, 'GND', 'VTEENSY'}

    def pico_nets_(b):
        return set(part(b, b.roles['pico']).nets.values()) - {NC, 'GND', 'VSYS', '+3V3S'}

    def same_outputs(b):
        out = []
        for n, refs in b.roles['ch'].items():
            strip = lambda v: v[:-len(str(n))] + '#' if v.endswith(str(n)) and v not in D.RAILS else v      # noqa: E731,B023
            out.append(sorted((p.key, p.value, tuple(sorted((k, strip(v)) for k, v in p.nets.items()))) for p in b.parts if p.ref in refs.values()))
        return len(out) == N_OUT and all(x == out[0] for x in out)

    def two_keys(b):
        """Every gate resistor is fed by one AND whose two inputs are CMDn and SAFEn."""
        for n in list(CH) + ['_E']:
            g = [(p, pin) for p, pin in D.on(b, 'G%s' % n) if p.key == 'AHCT08']
            if len(g) != 1:
                return False
            p, pin = g[0]
            unit = [u for u in units('AHCT08').values() if u['out'] == pin]
            if not unit or sorted(p.nets[x] for x in unit[0]['in']) != sorted(['CMD%s' % n, 'SAFE%s' % n]):
                return False
            if n != '_E' and keys(b, 'GATE%d' % n) != ['IGBT', 'R0603', 'R0603']:
                return False
        return True

    def gate_supply(b):
        """The ANDs run from VGATE alone; VGATE comes only through the P-channel switch; its gate is pulled down only by the safety core; its source is behind the link."""
        r = b.roles
        link, q1, q2 = [part(b, x) for x in r['gate']]
        if any(part(b, x).nets['14'] != 'VGATE' for x in r['ands']):
            return False
        feeders = [p for p, _ in D.on(b, 'VGATE') if p.key not in ('AHCT08', 'R0603', 'C_100nF', 'C_1uF', 'TP', 'FLAG')]
        return feeders == [q1] and q1.nets['2'] == 'VLINK' and sorted(link.nets.values()) == ['+5VS', 'VLINK'] and q2.nets['1'] == 'GATE_ON' and 'GATE_ON' in pico_nets_(b) and \
            'GATE_ON' not in teensy_nets(b) and [p.ref for p, _ in D.on(b, 'VLINK') if p.key == 'HDR2'] == [link.ref] and \
            not [p for p, _ in D.on(b, 'VLINK') if p.key not in ('HDR2', 'AO3401A', 'R0603')]

    def only_by_wire(b):
        """What both processors touch: nothing directly. What lies between them is one resistor, or an input that only listens."""
        if teensy_nets(b) & pico_nets_(b):
            return False
        for x in ('SAFE', 'SF_', 'SCS', 'RLY', 'GATE_ON', 'SSCK', 'SMOSI'):
            if any(n.startswith(x) for n in teensy_nets(b)):
                return False
        return all(part(b, ref).value == '330R' for ref in b.roles['link'])

    def safe_when_dead(b):
        for n in list(CH) + ['_E']:
            for net in ('CMD%s' % n, 'SAFE%s' % n):
                pulls = [p for p, pin in D.on(b, net) if p.key == 'RPACK4' and p.nets[str(9 - int(pin))] == 'GND']
                if len(pulls) != 1:
                    return False
        oe = [p for p, _ in D.on(b, 'SF_OE') if p.key == 'R0603' and '+3V3S' in p.nets.values()]
        return len(oe) == 1

    def own_supply(b):
        """The Pico, its chips and the crank comparators hang on +5VS and +3V3S, and those come from the battery through the safety regulator, not from the clever half's supplies."""
        r = b.roles
        if part(b, r['reg_s']).nets != {'1': 'VBAT', '2': 'GND', '3': '+5VS'}:
            return False
        for ref in r['safe'] + r['see'] + r['adc_s'] + [r['crank'][0], r['pico']]:
            if set(part(b, ref).nets.values()) & {'+5V', '+3V3', '+5VA'}:
                return False
        for ref in r['adc_t'] + r['scan'] + r['regs'] + r['dacs'] + r['c_trip'] + r['c_fly'] + [r['dec'], r['amp']]:
            if set(part(b, ref).nets.values()) & {'+5VS', '+3V3S', 'VGATE'}:
                return False
        return True

    def both_measure(b):
        for net in ['I%d' % n for n in CH] + ['ANF%d' % n for n in range(1, N_AN + 1)] + ['KN1', 'KN2']:
            refs = [p.ref for p, _ in D.on(b, net) if p.key == 'ADC128S102']
            if len([x for x in refs if x in b.roles['adc_t']]) != 1 or len([x for x in refs if x in b.roles['adc_s']]) != 1:
                return False
        return True

    def high_voltage(b):
        for n in CH:
            if keys(b, 'OUT%d' % n) != ['FMMT459', 'IGBT', 'R1206', 'TB6'] or keys(b, 'OM%d' % n) != ['R1206', 'R1206']:
                return False
        return True

    def low_volts(b):
        """No pin of either processor meets a part that could drive it above 3.3 V."""
        ok_supply = {'+3V3', '+3V3S', 'GND'}
        for net in teensy_nets(b) | pico_nets_(b):
            for p, pin in D.on(b, net):
                if p.key not in D.PINS or p.key in ('BAV99', 'PICO', '2N7002', 'AO3400A'):
                    continue
                kind = [q for q in D.PINS[p.key]['pins'] if q[0] == pin][0][2]
                if kind in ('input', 'open_collector', 'passive'):
                    continue
                rails = set(p.nets[x] for name, xs in D.supply(p.key).items() for x in xs if name not in ('AVCC', 'VCC') or p.key in ('LV165', 'AHC595', 'AHCT595', 'HC138', 'AHCT08'))
                if not rails <= ok_supply:
                    return False
            for p, pin in D.on(b, net):
                if p.key == 'R0603' and set(p.nets.values()) & {'+5V', '+5VS', '+5VA', 'VBAT', 'BATT', 'VGATE'} and not (p.value == '10k' and net in ('VGATE_MON', 'V5S_MON', 'BENCH')):
                    return False
        return True

    def relay(b):
        q = part(b, b.roles['relay'][0])
        return q.nets['1'] == 'RLY_ON' and 'RLY_ON' in pico_nets_(b) and 'RLY_ON' not in teensy_nets(b)

    def diodes(b):
        """Every clamp has its anode on ground and its cathode on a supply; both rectifiers point from the amplifier to the output node."""
        for p in b.parts:
            if p.key == 'BAV99' and not (p.nets['1'] == 'GND' and p.nets['2'] in ('+5VS', '+3V3')):
                n = p.nets['3'][1:2]
                if (p.nets['1'], p.nets['2'], p.nets['3']) != ('K%sF' % n, 'K%sH' % n, 'K%sG' % n):
                    return False
        return True

    def ready_line(b):
        """Five volts on the ready wire arrive as three."""
        up = [p.value for p, _ in D.on(b, 'WB_RDYT') if p.key == 'R0603' and 'WB_RDY' in p.nets.values()]
        down = [p.value for p, _ in D.on(b, 'WB_RDYT') if p.key == 'R0603' and 'GND' in p.nets.values()]
        k = lambda v: float(v[:-1]) * 1e3      # noqa: E731
        return len(up) == len(down) == 1 and 5.0 * k(down[0]) / (k(up[0]) + k(down[0])) < 3.3
    s.claim('Every diode pair points the right way: clamps from ground to a supply, rectifiers from the amplifier to the output', diodes)
    s.claim('A 5 V ready line from the wideband controller reaches the processor below 3.3 V', ready_line)
    s.claim('The eighteen outputs are the same circuit, part for part', same_outputs)
    s.claim('Every gate, and the throttle bridge, is an AND of one command and one permission', two_keys)
    s.claim('The gate supply comes only through the bench link and then the switch that the safety core alone controls', gate_supply)
    s.claim('The two processors share no wire: between them are three 330 ohm resistors and inputs that only listen', only_by_wire)
    s.claim('Every command and every permission is pulled low, and the permission latches start switched off', safe_when_dead)
    s.claim('The safety core, its chips and the crank comparators run from their own regulator, and nothing of the clever half does', own_supply)
    s.claim('Each processor measures all eighteen currents, twelve sensor pins and two microphones with its own converters', both_measure)
    s.claim('A 400 V wire meets only its terminal, its IGBT, its test transistor and the top of a 1 megohm divider', high_voltage)
    s.claim('Nothing can drive a pin of either processor above 3.3 V', low_volts)
    s.claim('The main relay answers to the safety core alone', relay)


# --------------------------------------------------------------------------
# Layout: 214 x 168 mm, six layers: signals, ground, 3.3 V, 5 V, ground, signals
#   top edge      six blocks of outputs, each output straight above its own circuit, the battery bus along the edge
#   below         comparators, ANDs, converters and registers, in rows
#   then          the safety core with its USB to the left, supplies in the middle, the Teensy with its USB to the right
#   bottom edge   sensors
# --------------------------------------------------------------------------
W, H = 214.0, 168.0
FIDUCIALS = ((9.6, 64.0), (204.0, 64.0), (208.0, 28.0))
X1 = 16.0                               # the first output's wire


# Which sixteen-pin chip sits in which seat of the logic rows. Found by hardware/tools/seats.py, which swaps chips while that
# shortens the wiring, and written down here so that the board is always the same.
SEATS = ('scan1 scan3 scan4 '
         'dacs1 see1 regs1 mux1 scan2 adc_t2 dacs2 see2 mux2 regs2 see3 regs3 dacs3 scan5 mux3 '
         'safe1 adc_t1 adc_s1 safe2 safe3 adc_s2 adc_s3 adc_t3 regs5 adc_t4 regs4 adc_s4 dec1 adc_t5').split()


def seats(row):
    return [(40.2, row[1]), (105.4, row[1]), (138.0, row[1])] + [(20.0 + 11.0 * k, row[2]) for k in range(15)] + [(20.0 + 11.8 * k, row[3]) for k in range(14)]


def channel_x(n):
    import layouts as L
    return L.snap(X1 + 31.6 * ((n - 1) // 3) + 10.16 * ((n - 1) % 3))


def swaps(d):
    r = d.roles
    one = lambda refs, pins: [((ref, p),) for ref in refs for p in pins]      # noqa: E731
    teensy = [(ref, str(i + 1)) for ref, names in d.teensy.items() for i, x in enumerate(names) if x in TEENSY_ANY]
    comp = [((ref, u['+']), (ref, u['-']), (ref, u['out'])) for ref in r['c_trip'] + r['c_fly'] for u in units('LM2901').values()]
    ands = [((ref, u['in'][0]), (ref, u['in'][1]), (ref, u['out'])) for ref in r['ands'] for u in units('AHCT08').values()]
    return [
        one(r['regs'][:3], BIT), one(r['regs'][3:], BIT), one(r['scan'], IN165), one(r['see'], IN165), one(r['safe'], BIT), one(r['dacs'], DAC), one(r['mux'], MUX_IN),
        one(r['adc_t'], ADC_IN), one(r['adc_s'], ADC_IN), one(r['and_pd'], ('1', '2', '3', '4')), one(r['pull'], ('1', '2', '3', '4')), comp, ands,
        [(t,) for t in teensy], one([r['pico']], [GPIO_PIN[g] for g in range(23)]),
    ] + [[((ref, u['in'][0]),), ((ref, u['in'][1]),)] for ref in r['ands'] for u in units('AHCT08').values()]


def layout():
    import layouts as L
    import packages
    import pcb_model as M
    import swap
    from layouts import snap
    d = design()
    r = d.roles
    board = M.Board('coldread', 'COLDREAD', W, H, d, holes=[(4.6, 4.6, 1.6), (W - 4.6, 4.6, 1.6), (4.6, H - 4.6, 1.6), (W - 4.6, H - 4.6, 1.6)])
    board.plane_layers = ['GND', 'SIG', '+3V3', '+5V', 'SIG', 'GND']
    board.rails = set(D.RAILS) | {'VSYS', 'VFUSE', 'VIN', 'VTEENSY', '+5VA', 'VLINK'}
    board.hv = set(d.hv)
    board.wide = {'VIN': 3, 'VFUSE': 3, 'VBAT': 3, 'SW': 4, 'VSYS': 1, 'VTEENSY': 1, '+5VS': 1, 'MOTP': 4, 'MOTN': 4, '+5VA': 1, 'RLY': 2}
    board.lay_first = ['VIN', 'VFUSE', 'SW']
    board.lit = set(r['led_pwr'])
    p = L.Placer(board, d)
    top = H - L.FRONT
    V = lambda v: top - v      # noqa: E731
    # ---- the outputs
    for k, j in enumerate(r['j_out']):
        p.fixed[j] = (X1 + 31.6 * k + 25.4, top, 180)
    for n in CH:
        x, c = channel_x(n), r['ch'][n]
        p.at(c['qs'], x, V(8.2), 90)
        p.at(c['h1'], x + 6.2, V(8.3), 270)
        p.at(c['q'], x + 1.2, V(15.4), 90)
        p.at(c['h2'], x + 6.2, V(14.2), 270)
        p.at(c['h3'], x + 6.2, V(18.6), 270)
        p.at(c['rs'], x + 4.3, V(26.2), 270)
        p.at(c['u'], x + 0.2, V(25.2), 180)
        p.at(c['uc'], x - 2.9, V(25.2), 90)
        p.at(c['rg'], x - 3.0, V(31.0), 90)
        p.at(c['rp'], x - 1.5, V(31.0), 90)
        p.at(c['ri'], x + 0.0, V(31.0), 90)
        p.at(c['cf'], x + 1.5, V(31.0), 270)
        p.at(c['rb'], x - 3.1, V(21.7), 90)
    p.terminal(r['j_batt'][0], V(22.0), 'left')
    p.terminal(r['j_batt'][1], V(22.0), 'right')
    # ---- rows of logic
    row = (119.0, 103.2, 87.4, 71.6)
    for k in range(5):
        x = 24.0 + 32.6 * k
        p.at(r['c_trip'][k], x, row[0], 90)
        p.at(r['pull'][k], x + 7.6, row[0], 90)
        p.at(r['c_fly'][k], x + 15.6, row[0], 90)
        if k < 4:
            p.at(r['pull'][5 + k], x + 23.2, row[0], 90)
        p.at(r['ands'][k], x, row[1], 90)
        p.at(r['and_pd'][k], x + 7.6, row[1] + 2.6, 90)
        p.at(r['and_pd'][5 + k], x + 7.6, row[1] - 2.6, 90)
    p.at(r['amp'], 72.8, row[1], 90)
    chips = dict((k + str(i + 1), ref) for k in ('mux', 'adc_t', 'adc_s', 'dacs', 'regs', 'scan', 'safe', 'see') for i, ref in enumerate(r[k]))
    chips['dec1'] = r['dec']
    for who, spot in zip(SEATS, seats(row)):
        p.at(chips[who], spot[0], spot[1], 90)
    # ---- modules
    my = 45.0
    p.at(r['pico'], 26.6, my, 90)
    tx = W - 32.2
    p.at(r['tl'], tx + 29.21, my + 7.62, 270)
    p.at(r['tr'], tx + 29.21, my - 7.62, 270)
    # ---- supplies, in the middle, over their plug
    plug_x = {'j4': 25.6, 'j3': 57.4, 'pwr': 78.9, 'j2': 105.6, 'j1': 147.4, 'j5': 179.2}
    p.terminal(r['plugs'][3], plug_x['j4'], 'bottom')
    p.terminal(r['plugs'][2], plug_x['j3'], 'bottom')
    p.terminal(r['j_pwr'], plug_x['pwr'], 'bottom')
    p.terminal(r['plugs'][1], plug_x['j2'], 'bottom')
    p.terminal(r['plugs'][0], plug_x['j1'], 'bottom')
    p.terminal(r['plugs'][4], plug_x['j5'], 'bottom')
    p.at(r['fuse'], 76.4, 18.8, 90)
    p.at(r['tvs_in'], 82.4, 20.6, 90)
    p.at(r['d_in'], 76.4, 26.4, 270)
    p.at(r['c_in'], 65.2, 36.8, 90)
    p.at(r['buck'], 81.6, 39.6, 180)
    p.at(r['c_buck'], 81.0, 28.4, 0)
    p.at(r['d_buck'], 99.0, 33.6, 0)
    p.at(r['coil'], 98.8, 44.2, 90)
    p.at(r['c_out'], 111.6, 41.0, 90)
    p.at(r['c_out2'], 110.6, 51.4, 0)
    p.at(r['ldo'], 122.0, 46.0, 0)
    p.at(r['reg_s'], 62.4, 50.4, 90)
    p.at(r['d_pico'], 55.4, 40.0, 90)
    p.at(r['d_teensy'], 143.6, 34.4, 0)
    for i, ref in enumerate(r['led_pwr'] + r['led_s'] + [r['led_arm'][0], r['led_t'][0]]):
        p.at(ref, 130.6 + 0.0 * i, 56.6 - 3.6 * i, 0)
    # ---- throttle bridge, right, above the Teensy
    p.terminal(r['j_etb'], 104.0, 'right')
    p.at(r['etb'][0], 186.4, 109.4, 90)
    p.at(r['etb'][1], 188.0, 93.0, 0)
    p.terminal(r['can'][3], 80.0, 'right')
    p.at(r['can'][0], 191.0, 78.0, 0)
    p.at(r['can'][2], 197.0, 69.6, 90)
    p.terminal(r['relay'][2], 100.0, 'left')
    p.at(r['relay'][0], 15.0, 109.0, 0)
    p.at(r['gate'][0], 6.0, 84.0, 0)
    # ---- big capacitors on the load supply, in the gap between the outputs and the logic at both ends
    p.at(r['batt'][0], 188.6, 124.8, 0)
    # ---- sensor pins above their plugs
    for n, refs in r['an'].items():
        k, i = (n - 1) // 6, (n - 1) % 6
        x = (plug_x['j1'], plug_x['j2'])[k] - 17.78 + 5.08 * i
        q, up, down, ser, cap = refs
        p.at(q, x, 27.2, 270)
        p.at(up, x - 0.9, 22.6, 90)
        p.at(down, x + 0.7, 22.6, 90)
        p.at(ser, x - 0.9, 19.0, 90)
        p.at(cap, x + 0.7, 19.0, 90)
    for i, refs in r['din'].items():
        x = plug_x['j3'] - 2.54 + 5.08 * (i - 1)
        p.at(refs[0], x, 26.6, 90)
        p.at(refs[1], x - 1.6, 21.6, 90)
        p.at(refs[2], x, 21.6, 90)
        p.at(refs[3], x + 1.6, 21.6, 90)
    p.at(r['crank'][0], 44.8, 29.4, 90)
    p.at(r['crank'][1], 41.6, 21.0, 90)
    p.at(r['crank'][2], 46.8, 21.0, 90)
    p.at(r['crank'][3], 50.6, 22.6, 0)
    for i, g in enumerate(r['knock']):
        p.at(g[0], 17.4 + 14.4 * i, 28.0, 0)
    p.at(r['wb'][0], 12.0, 19.0, 90)
    for i, t in enumerate(r['tps']):
        p.at(t, 150.0 + 4.2 * i, 58.6, 0)
    p.at(r['f5va'], 125.0, 36.0, 0)
    fb = board.fallback = {}
    for ref in r['crank_rc']:
        fb[ref] = (46.0, 24.0)
    for ref in r['flyref']:
        fb[ref] = (72.0, 111.0)
    for ref in r['vb'] + r['vbd']:
        fb[ref] = (80.0, 95.0)
    for ref in r['wb'][1:]:
        fb[ref] = (13.0, 20.0)
    for ref in r['mon']:
        fb[ref] = (56.0, 50.0)
    for ref in r['v25k']:
        fb[ref] = (25.0, 22.0)
    for ref in r['link']:
        fb[ref] = (56.0, 58.6)
    fb[r['batt'][1]] = (176.0, 124.0)
    fb[r['batt'][2]] = (22.0, 124.0)
    for fx, fy in FIDUCIALS:
        board.reserve(fx - 1.6, fy - 1.6, fx + 1.6, fy + 1.6)
    # room that is spoken for
    board.reserve(196.4, 70.0, 203.0, 112.0)                    # names beside the right-hand terminals
    board.reserve(1.0, 75.0, 14.0, 90.0)                        # the bench link and its words
    board.reserve(1.0, 125.6, 16.0, 129.4)
    board.reserve(166.0, 18.6, 204.0, 31.0)                     # the name
    board.reserve(8.0, 11.2, W - 8.0, 16.4)                     # names behind the bottom terminals
    board.reserve(X1 - 5.0, V(33.0), 202.0, H)                  # the output cells
    p.finish()
    turned = M.Package(packages.teensy(0.0), []).objs
    f = lambda q: (tx + M.rot_point(q[0], q[1], 270)[0], my + M.rot_point(q[0], q[1], 270)[1], q[2] + 11.0)      # noqa: E731
    board.extra_objs = [o.transform(f, 270) for o in turned]          # the Teensy on its sockets, for the pictures
    board.swapped = swap.optimise(board, swaps(d), board.rails, moves=300000)
    board.preroutes = output_tracks(board, d, top, snap)
    board.preroutes += power_tracks(r)
    # where real current flows, and how narrow the copper may get on the way
    jb, br, ch = r['j_batt'], r['etb'][0], r['ch']
    board.power = [('load supply to the throttle bridge', 'BATT', (jb[1], '1'), (br, '31'), 2.0), ('load supply, end to end', 'BATT', (jb[0], '1'), (jb[1], '1'), 2.6),
                   ('throttle motor +', 'MOTP', (br, '33'), (r['j_etb'], '1'), 1.8), ('throttle motor -', 'MOTN', (br, '32'), (r['j_etb'], '2'), 1.8),
                   ('logic supply, plug to fuse', 'VIN', (r['j_pwr'], '1'), (r['fuse'], '1'), 1.0), ('logic supply, fuse to diode', 'VFUSE', (r['fuse'], '2'), (r['d_in'], '2'), 1.0),
                   ('logic supply to the 5 V regulator', 'VBAT', (r['d_in'], '1'), (r['buck'], '1'), 1.0), ('logic supply to the safety regulator', 'VBAT', (r['d_in'], '1'), (r['reg_s'], '1'), 0.6),
                   ('regulator to coil', 'SW', (r['buck'], '2'), (r['coil'], '1'), 1.0), ('safety 5 V to the gate link, a few milliamperes', '+5VS', (r['reg_s'], '3'), (r['gate'][0], '1'), 0.2),
                   ('safety 5 V to the Pico', '+5VS', (r['reg_s'], '3'), (r['d_pico'], '2'), 0.6), ('relay', 'RLY', (r['relay'][0], '3'), (r['relay'][2], '2'), 1.0)]
    for n in CH:
        j, pin = r['j_out'][(n - 1) // 3], {0: '6', 1: '4', 2: '2'}[(n - 1) % 3]
        board.power += [('output %d, plug to switch' % n, 'OUT%d' % n, (j, pin), (ch[n]['q'], '2'), 1.4), ('output %d, switch to shunt' % n, 'E%d' % n, (ch[n]['q'], '3'), (ch[n]['rs'], '1'), 1.8)]
    px, py = 26.6, my
    board.keepouts_top.append((px - 25.5, py - 7.6, px + 25.5, py + 7.6))
    legend(board, d, L)
    return board


def power_tracks(r):
    """The throttle bridge, the logic supply and the relay, laid by hand. The bridge stands on rows of vias: the load supply
    reaches it on the bottom layer, and each motor wire leaves on an inner layer of its own."""
    br, je, jb = r['etb'][0], r['j_etb'], r['j_batt'][1]
    pre = []

    def stand(net, layer, xs, ys):
        for x in xs:
            for y in ys:
                pre.append((net, [], [(0, x, y), (layer, x, y)], 0))
    pre.append(('BATT', [(jb, '1', 0)], [(1, 208.0, 132.4), (1, 204.2, 132.4), (1, 204.2, 109.8), (1, 200.8, 106.4), (1, 186.4, 106.4)], 8))
    pre.append(('BATT', [], [(1, 183.0, 106.4), (1, 190.0, 106.4)], 10))
    stand('BATT', 1, (182.4, 184.0, 185.6, 187.2, 188.8, 190.4), (105.0, 107.6))
    pre.append(('BATT', [(br, '31', 0)], [(0, 186.4, 105.0), (0, 186.4, 107.6)], 2))
    pre.append(('BATT', [], [(1, 183.8, 106.4), (1, 183.8, 95.4)], 6))
    pre.append(('BATT', [(r['etb'][1], '1', 0)], [(0, 183.8, 93.4), (0, 183.8, 95.4)], 5))
    stand('BATT', 1, (182.8, 183.8, 184.8), (95.4,))
    pre.append(('BATT', [], [(0, 182.8, 95.4), (0, 184.8, 95.4)], 1))
    pre.append(('MOTP', [(je, '1', -1)], [(2, 180.4, 111.0), (2, 198.2, 111.0), (2, 207.8, 101.4)], 6))
    stand('MOTP', 2, (180.2, 181.2, 182.2, 183.2, 184.2), (110.6, 111.8))
    pre.append(('MOTP', [(br, '33', 0)], [(0, 182.2, 110.6), (0, 182.2, 111.8)], 2))
    pre.append(('MOTN', [(je, '2', -1)], [(3, 188.6, 114.0), (3, 200.4, 114.0), (3, 207.8, 106.6)], 6))
    stand('MOTN', 3, (188.6, 189.6, 190.6, 191.6, 192.6), (113.4, 114.6))
    pre.append(('MOTN', [(br, '32', 0)], [(0, 190.6, 113.4), (0, 190.6, 114.6)], 2))
    pre.append(('VFUSE', [(r['fuse'], '2', 0), (r['d_in'], '2', -1)], [(0, 76.4, 21.0), (0, 76.4, 24.4)], 4))
    pre.append(('VBAT', [(r['d_in'], '1', 0), (r['buck'], '1', -1)], [(0, 76.4, 28.4), (0, 76.4, 31.0), (0, 84.0, 31.0), (0, 89.2, 36.2)], 4))
    pre.append(('VBAT', [(r['c_buck'], '1', -1)], [(0, 79.6, 31.0), (0, 79.6, 28.4)], 2))
    pre.append(('VBAT', [(r['c_in'], '1', -1)], [(0, 76.4, 31.0), (0, 65.4, 31.0)], 4))
    pre.append(('VBAT', [(r['c_in'], '1', 0), (r['reg_s'], '1', -1)], [(0, 64.4, 33.0), (0, 61.0, 36.4), (0, 60.2, 37.2), (0, 60.2, 45.0)], 1))
    pre.append(('SW', [(r['buck'], '2', 0), (r['coil'], '1', -1)], [(0, 89.2, 38.0), (0, 97.0, 38.0)], 3))
    pre.append(('RLY', [(r['relay'][0], '3', 0), (r['relay'][2], '2', -1)], [(0, 15.8, 109.0), (0, 15.8, 107.4), (0, 6.0, 97.6)], 2))
    pre.append(('RLY', [(r['relay'][1], '2', -1)], [(0, 6.0, 97.6), (0, 6.0, 93.0)], 2))
    return pre


def output_tracks(board, d, top, snap):
    """The high-voltage, high-current and sense tracks of the eighteen outputs, and the battery bus."""
    r = d.roles
    pre = []
    first, last = channel_x(1), channel_x(N_OUT)
    for n in CH:
        x, c = channel_x(n), r['ch'][n]
        k = str(n)
        P = lambda u, v, layer=0: (layer, snap(x + u), snap(top - v))      # noqa: E731,B023
        j, pin = r['j_out'][(n - 1) // 3], {0: '6', 1: '4', 2: '2'}[(n - 1) % 3]
        bpin = str(int(pin) - 1)
        pre.append(('OUT' + k, [(j, pin, 0), (c['q'], '2', -1)], [P(0, 0), P(0, 3.4), P(3.6, 7.0), P(3.6, 12.0)], 3))
        pre.append(('OUT' + k, [(c['qs'], '3', -1)], [P(0, 3.4), P(0, 7.2)], 1))
        pre.append(('OUT' + k, [(c['h1'], '1', -1)], [P(3.6, 7.0), P(6.2, 7.0)], 1))
        pre.append(('OM' + k, [(c['h1'], '2', 0), (c['h2'], '1', -1)], [P(6.2, 9.8), P(6.2, 12.8)], 1))
        pre.append(('V' + k, [(c['h2'], '2', 0), (c['h3'], '1', -1)], [P(6.2, 15.6), P(6.2, 17.8)], 0))
        pre.append(('SINK', [(c['qs'], '2', 0)], [P(1.0, 9.2), P(1.4, 9.2), P(1.6, 9.4), P(1.6, 9.4, 1), P(1.6, 8.0, 1)], 0))
        pre.append(('B' + k, [(c['qs'], '1', 0)], [P(-1.0, 9.2), P(-1.4, 9.2), P(-1.6, 9.4), P(-1.6, 9.4, 1), P(-1.6, 12.0, 1)], 0))
        pre.append(('E' + k, [(c['q'], '3', 0), (c['rs'], '1', -1)], [P(3.4, 20.4), P(3.4, 22.4), P(4.2, 23.2)], 5))
        pre.append(('GND', [(c['rs'], '2', 0)], [P(4.2, 29.2), P(4.2, 30.8)], 3))
        for u in (2.6, 3.4, 4.2, 5.0, 5.8):
            pre.append(('GND', [], [P(4.2, 30.8), P(u, 30.8), P(u, 30.8, 1)] if u != 4.2 else [P(4.2, 30.8), P(4.2, 30.8, 1)], 1))
        for layer in (0, 1):
            pre.append(('BATT', [(j, bpin, -1)], [P(5.0, -4.0, layer), P(5.0, 0.0, layer)], 6))
    pre.append(('SINK', [], [(1, snap(first + 1.6), snap(top - 8.0)), (1, snap(last + 1.6), snap(top - 8.0))], 0))
    xl, xr = snap(first - 4.6), snap(last + 9.8)
    for layer in (0, 1):
        pre.append(('BATT', [], [(layer, xl, snap(top + 4.0)), (layer, xr, snap(top + 4.0))], 7))
        for x, ref, pins in ((xl, r['j_batt'][0], ('3', '4')), (xr, r['j_batt'][1], ('1', '2'))):
            bt = [pad for p_ in board.placed if p_.ref == ref for pad in p_.pads if pad.net == 'BATT']
            low = snap(min(q.center[1] for q in bt))
            pre.append(('BATT', [], [(layer, x, snap(top + 4.0)), (layer, x, low)], 6))
            for q in bt:
                y = snap(q.center[1])
                pre.append(('BATT', [(ref, q.pin, -1)], [(layer, x, y), (layer, snap(q.center[0]), y)], 6))
            del pins
    return pre


def legend(board, d, L):
    r = d.roles
    top = H - L.FRONT
    for j, edge in [(x, 'bottom') for x in r['plugs'] + [r['j_pwr']]] + [(r['j_etb'], 'right'), (r['can'][3], 'right'), (r['relay'][2], 'left')]:
        L.pin_labels(board, j, d.connectors[j][1], edge=edge, size=1.1)
    for n in CH:
        board.silk_texts.append((channel_x(n) - 2.25, top - 6.7, str(n), 1.1, 0, 800, 'middle', 0.0))
    board.silk_back = [
        (W / 2.0, 98.0, 'COLDREAD', 21.0, 0, 800, 'middle', 4.0),
        (W / 2.0, 80.6, 'It has never met your engine.', 5.4, 0, 600, 'middle', 0.1),
        (W / 2.0, 71.4, 'THE OUTPUT TERMINALS CARRY ABOUT 400 V OF FLYBACK WHILE COILS FIRE. HANDS OFF.', 2.0, 0, 700, 'middle', 0.06),
        (W / 2.0, 66.8, 'BENCH RESEARCH DESIGN. NEVER FOR ROAD USE.   REV A   2027', 2.0, 0, 700, 'middle', 0.06),
        (W / 2.0, 60.4, 'github.com/lumidren/coldread', 2.6, 0, 600, 'middle', 0.05),
    ]
    names = {'gate': 'BENCH LINK', 'hall': 'HALL PULL-UP', 'can': '120 OHM'}
    board.silk_texts += [
        (2.0, 86.6, names['gate'], 1.1, 0, 800, 'start', 0.04), (2.0, 78.6, 'PULL IT: NO GATE', 0.8, 0, 700, 'start', 0.0), (2.0, 77.2, 'CAN RISE', 0.8, 0, 700, 'start', 0.0),
        (185.0, 27.0, 'COLDREAD', 5.4, 0, 800, 'middle', 0.8), (185.0, 22.6, 'IT HAS NEVER MET YOUR ENGINE', 1.1, 0, 700, 'middle', 0.12), (185.0, 20.2, 'BENCH ONLY   REV A   2027', 1.0, 0, 700, 'middle', 0.1),
    ]
    board.silk_texts += [(1.4, top - 34.6, 'DOWN: BATT BATT GND GND', 0.8, 0, 800, 'start', 0.0), (W - 1.4, top - 34.6, 'DOWN: GND GND BATT BATT', 0.8, 0, 800, 'end', 0.0)]
    for ref, text in zip(r['led_pwr'] + r['led_s'] + [r['led_arm'][0], r['led_t'][0]], ('3V3', 'SAFE 3V3', 'SAFE OK', 'SAFE CUT', 'GATES LIVE', 'ECU')):
        q = [x for x in board.placed if x.ref == ref][0]
        board.silk_texts.append((q.cx + 5.4, q.cy, text, 0.9, 0, 800, 'start', 0.02))
    for ref in r['tps']:
        q = [x for x in board.placed if x.ref == ref][0]
        board.silk_texts.append((q.cx, q.cy + 1.6, q.part.value, 0.8, 0, 800, 'middle', 0.0))
    board.fiducials = list(FIDUCIALS)
