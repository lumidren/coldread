# -*- coding: utf-8 -*-
"""Writes the pin tables of the firmware from the netlist of COLDREAD, after the layout has shared out equal pins.

    python3 hardware/tools/firmware_pins.py           write firmware/board/src/pins.rs
    python3 hardware/tools/firmware_pins.py --check   fail if the file is not what the board says

No pin number in the firmware is typed by hand. firmware/board/tests/pins.rs reads hardware/PINOUT.md and follows the
wires a second way.
"""
import os
import sys

sys.dont_write_bytecode = True
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import layouts  # noqa: E402
from boards_double import BIT, DAC  # noqa: E402

OUT = os.path.join(os.path.dirname(os.path.dirname(HERE)), 'firmware', 'board', 'src', 'pins.rs')
OUTS, ANS = range(1, 19), range(1, 13)
LATCH = 'HGFEDCBA'
IN_PIN = dict(zip('ABCDEFGH', ('11', '12', '13', '14', '3', '4', '5', '6')))


class Board(object):
    def __init__(self):
        self.design = layouts.build('coldread').design
        self.r = self.design.roles
        self.part = dict((p.ref, p) for p in self.design.parts)

    def pin_of(self, ref, net):
        found = [pin for pin, n in self.part[ref].nets.items() if n == net]
        assert len(found) == 1, (ref, net, found)
        return found[0]

    def teensy(self, net):
        """The Teensy's own number of the pin that carries a net."""
        found = [names[int(pin) - 1] for ref, names in self.design.teensy.items() for pin, n in self.part[ref].nets.items() if n == net]
        assert len(found) == 1 and isinstance(found[0], int), (net, found)
        return found[0]

    def gpio(self, net):
        found = [g for g, n in self.pico_map().items() if n == net]
        assert len(found) == 1, (net, found)
        return found[0]

    def pico_map(self):
        from boards_double import GPIO_PIN
        nets = self.part[self.r['pico']].nets
        return dict((g, nets[str(pin)]) for g, pin in GPIO_PIN.items())

    def latch_bit(self, refs, net):
        """A chain of 595s. Which of the bits, counted in the order they are sent, ends up on this net?"""
        for k, ref in enumerate(refs):
            for pin, n in self.part[ref].nets.items():
                if n == net and pin in BIT:
                    return 8 * (len(refs) - 1 - k) + LATCH.index('ABCDEFGH'[BIT.index(pin)])
        raise AssertionError(net)

    def scan_bit(self, refs, net):
        """A chain of 165s. Which of the bits, counted in the order they arrive, is this net?"""
        for k, ref in enumerate(refs):
            for letter, pin in IN_PIN.items():
                if self.part[ref].nets.get(pin) == net:
                    return 8 * (len(refs) - 1 - k) + 'HGFEDCBA'.index(letter)
        raise AssertionError(net)

    def adc(self, refs, net):
        """Converter and input, as chip * 8 + input."""
        for k, ref in enumerate(refs):
            for pin, n in self.part[ref].nets.items():
                if n == net and 4 <= int(pin) <= 11:
                    return 8 * k + int(pin) - 4
        raise AssertionError(net)

    def dac(self, net):
        for k, ref in enumerate(self.r['dacs']):
            for pin, n in self.part[ref].nets.items():
                if n == net and pin in DAC:
                    return 8 * k + DAC.index(pin)
        raise AssertionError(net)

    def mux(self, net):
        """Chip and address of a divider on the three analogue switches."""
        order = ('13', '14', '15', '12', '1', '5', '2', '4')
        for k, ref in enumerate(self.r['mux']):
            for pin, n in self.part[ref].nets.items():
                if n == net and pin in order:
                    return 8 * k + order.index(pin)
        raise AssertionError(net)


def text():
    b = Board()
    r = b.r
    each = lambda what, f, net, span: (what, [f(net % n) for n in span])      # noqa: E731
    regs, scan, safe, see = r['regs'], r['scan'], r['safe'], r['see']
    for refs, first, last in ((scan, '10', '9'), (see, '10', '9')):         # the chains run the way this file believes
        for x, y in zip(refs, refs[1:]):
            assert b.part[y].nets[first] == b.part[x].nets[last]
    for refs in (regs, safe):
        for x, y in zip(refs, refs[1:]):
            assert b.part[y].nets['14'] == b.part[x].nets['9']
    tables = [
        ('The clever half: numbers printed on the Teensy', [each('CMD', b.teensy, 'CMD%d', OUTS)], [(n, b.teensy(n)) for n in (
            'CMD_E', 'ETB_A', 'ETB_B', 'ETB_DIAG', 'CRANK_T', 'WB_RDYT', 'HB_T', 'LED_T', 'SCAN_LD', 'SCAN_CK', 'SCAN_Q', 'CSA0', 'CSA1', 'CSA2', 'CS_EN', 'MOSI', 'MISO', 'SCK', 'SDA', 'SCL', 'T_TX', 'T_RX', 'CAN_TX', 'CAN_RX')]),
        ('Scan chain of the clever half: place in the forty bits, in the order they arrive', [each('SCAN_TRIP', lambda n: b.scan_bit(scan, n), 'TRIP%d', OUTS), each('SCAN_FLY', lambda n: b.scan_bit(scan, n), 'FLY%d', OUTS),
                                                                                             each('SCAN_DIN', lambda n: b.scan_bit(scan, n), 'DIN%dF', range(1, 5))], []),
        ('Slow lines: place in the forty bits, in the order they are sent', [each('REG_SINK', lambda n: b.latch_bit(regs, n), 'SK%d', OUTS), each('REG_MUX_ADDRESS', lambda n: b.latch_bit(regs, n), 'MUXA%d', range(3)),
                                                                            each('REG_MUX_OFF', lambda n: b.latch_bit(regs, n), 'MUXE%d', range(1, 4)), each('REG_PULLUP_OFF', lambda n: b.latch_bit(regs, n), 'PU%d', ANS)], []),
        ('Converters of the clever half: chip times eight plus input', [each('ADC_I', lambda n: b.adc(r['adc_t'], n), 'I%d', OUTS), each('ADC_AN', lambda n: b.adc(r['adc_t'], n), 'ANF%d', ANS), each('ADC_KNOCK', lambda n: b.adc(r['adc_t'], n), 'KN%d', (1, 2))],
         [('ADC_' + n, b.adc(r['adc_t'], n)) for n in ('VDIF', 'VMB', 'VBATS', 'WBF', 'ETB_I', 'V5H')]),
        ('Thresholds: converter times eight plus channel', [each('DAC_TRIP', b.dac, 'TH%d', OUTS)], []),
        ('The divider of each output on the three analogue switches: switch times eight plus address', [each('MUX_V', b.mux, 'V%d', OUTS)], [('MUX_BATTERY', b.mux('VBD'))]),
        ('The safety core: GPIO numbers of the Pico', [each('SCS', b.gpio, 'SCS%d', range(1, 5))], [(n, b.gpio(n)) for n in (
            'CRANK_S', 'HB_S', 'BENCH', 'GATE_ON', 'RLY_ON', 'S_TX', 'S_RX', 'SEE_CK', 'SEE_LD', 'SEE_Q', 'SF_CK', 'SF_D', 'SF_LAT', 'SF_OE', 'SSCK', 'SMOSI', 'SMISO', 'LED_S1', 'LED_S2', 'VGATE_MON', 'V5S_MON')]),
        ('Permissions: place in the twenty-four bits, in the order they are sent', [each('SAFE', lambda n: b.latch_bit(safe, n), 'SAFE%d', OUTS)], [('SAFE_E', b.latch_bit(safe, 'SAFE_E'))]),
        ('Commands read back: place in the twenty-four bits, in the order they arrive', [each('SEE_CMD', lambda n: b.scan_bit(see, n), 'CMD%d', OUTS)], [('SEE_CMD_E', b.scan_bit(see, 'CMD_E'))]),
        ('Converters of the safety core: chip times eight plus input', [each('SADC_I', lambda n: b.adc(r['adc_s'], n), 'I%d', OUTS), each('SADC_AN', lambda n: b.adc(r['adc_s'], n), 'ANF%d', ANS), each('SADC_KNOCK', lambda n: b.adc(r['adc_s'], n), 'KN%d', (1, 2))], []),
    ]
    dacs = [b.part[x].nets['2'] for x in r['dacs']]
    address = [{'GND': 0x48, '+3V3': 0x4A}.get(x, 0x4C) for x in dacs]
    o = ['//! Written by `hardware/tools/firmware_pins.py` from the netlist of COLDREAD. Do not edit by hand.', '']
    for title, arrays, singles in tables:
        o.append('// %s.' % title)
        for name, values in arrays:
            o.append('pub const %s: [u8; %d] = [%s];' % (name, len(values), ', '.join(str(v) for v in values)))
        for name, value in singles:
            o.append('pub const %s: u8 = %d;' % (name, value))
        o.append('')
    o += ['// Bus addresses of the three threshold converters, by the strap on pin 2 (TI SBAS496B, table 4).', 'pub const DAC_ADDRESS: [u8; 3] = [%s];' % ', '.join('0x%02X' % a for a in address), '']
    return '\n'.join(o)


def resistors():
    """firmware/board/src/convert.rs holds ratios of resistors. These are the resistors. Anything else is an error."""
    b = Board()

    def value(a, c):
        found = [p.value for p in b.design.parts if p.key[:1] == 'R' and set(p.nets.values()) == {a, c}]
        assert len(found) == 1, (a, c, found)
        return found[0]
    want = [('VBATS', 'GND', '10k'), ('BATT', 'VBATS', '30.1k'), ('V%d', 'GND', '39k'), ('OUT%d', 'OM%d', '510k'), ('OM%d', 'V%d', '510k'), ('E%d', 'GND', '20m'), ('VBD', 'GND', '39k'),
            ('VBB', 'DP', '10k'), ('DP', 'SREF', '470k'), ('VMB', 'DN', '10k'), ('DN', 'VDIF', '470k'), ('WB', 'WBF', '10k'), ('WBF', 'GND', '100k'), ('CSENSE', 'GND', '1.5k')]
    for x, y, ohm in want:
        for n in OUTS if '%d' in x + y else (0,):
            got = value(x % n if '%d' in x else x, y % n if '%d' in y else y)
            if got != ohm:
                raise SystemExit('the firmware counts on %s between %s and %s, the board has %s' % (ohm, x, y, got))


def main():
    resistors()
    made = text()
    if '--check' in sys.argv:
        with open(OUT, encoding='utf-8') as fh:
            if fh.read() != made:
                print('firmware/board/src/pins.rs is not what the board says: run hardware/tools/firmware_pins.py')
                sys.exit(1)
        print('pin tables and resistor ratios of the firmware match the board')
        return
    os.makedirs(os.path.dirname(OUT), exist_ok=True)
    with open(OUT, 'w', encoding='utf-8', newline='\n') as fh:
        fh.write(made)
    print('wrote firmware/board/src/pins.rs')


if __name__ == '__main__':
    main()
