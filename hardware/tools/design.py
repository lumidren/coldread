# -*- coding: utf-8 -*-
"""What both boards share: the parts catalogue, and a sheet that parts are put on.

A board is described in boards_double.py or boards_coldread.py, part by part and pin by pin. Everything else
(KiCad files, parts lists, layout, renders) is made from that description.

Status of a catalogue entry:
  confirmed     the pinout was read from the maker's own document, and the document is named
  library       pinout and footprint are those of the KiCad 9 library (pins.json, coldread.pretty); the maker's
                document named here has not been opened
  generic       any part of this value, size and rating will do
  UNCONFIRMED   something is still to be checked before ordering; the note says what
"""
import json
import os
import sys

sys.dont_write_bytecode = True
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import kit  # noqa: E402
from kit import NC  # noqa: E402

DATE = '2027-01-01'
REV = 'A'
NOTE = 'Bench research design. Never for road use. Not built, not ordered.'
with open(os.path.join(HERE, 'pins.json'), encoding='utf-8') as _fh:
    PINS = json.load(_fh)['symbols']


def P(fp, mpn, desc, ds='', status='library', note='', mark=None, sym=None):
    return dict(fp='coldread:' + fp, mpn=mpn, desc=desc, ds=ds, status=status, note=note, mark=mark, sym=sym)


T14, T16 = 'TSSOP-14_4.4x5mm_P0.65mm', 'TSSOP-16_4.4x5mm_P0.65mm'
TB = 'TerminalBlock_Phoenix_MKDS-1,5-%d-5.08_1x%02d_P5.08mm_Horizontal'
CAT = {
    # modules
    'PICO2': P('RaspberryPi_Pico_SMD', 'SC1631', 'Raspberry Pi Pico 2, soldered flat by its castellated edges', 'https://datasheets.raspberrypi.com/pico/pico-2-datasheet.pdf',
               'confirmed', 'Pinout read from the maker\'s data sheet (docs/research/processor-facts.md). The footprint is the KiCad one for the first Pico.', sym='PICO'),
    'SOCKET24': P('PinSocket_1x24_P2.54mm_Vertical', 'PPTC241LFBN-RC', 'Socket strip 1 x 24, 2.54 mm: one side of the Teensy 4.1', 'https://www.pjrc.com/teensy/card11a_rev4_web.pdf',
                  'confirmed', 'Pin order read from PJRC\'s card (docs/research/processor-facts.md). Row spacing 15.24 mm from PJRC\'s drawing.'),
    # power
    'LM2596S': P('TO-263-5_TabPin3', 'LM2596S-5.0/NOPB', 'Step-down regulator, 5 V, 3 A, 40 V input', 'https://www.ti.com/lit/ds/symlink/lm2596.pdf',
        'confirmed', 'Read SNVS124G: pinout; 33 uH and a 3.5 A coil for most designs; 82 to 820 uF of low-ESR electrolytic at the output.', mark='LM2596S'),
    'AZ1117': P('SOT-223-3_TabPin2', 'AZ1117CH-3.3TRG1', 'Linear regulator, 3.3 V, 1 A', 'https://www.diodes.com/assets/Datasheets/AZ1117C.pdf',
        'confirmed', 'Read DS36676: ground 1, output 2 and tab, input 3; made for ceramic capacitors of 10 uF or more, which this board has. Older 1117 types ask for a capacitor with some resistance.', mark='1117-3.3'),
    'L78M05': P('TO-252-2', 'L78M05CDT-TR', 'Linear regulator, 5 V, 0.5 A, 35 V input', 'https://www.st.com/resource/en/datasheet/l78m.pdf',
        'confirmed', 'Read DS0425 Rev 24: DPAK input, ground tab, output; 35 V at most.', mark='78M05'),
    'B340A': P('D_SMA', 'B340A-13-F', 'Schottky diode, 40 V, 3 A', 'https://www.diodes.com/assets/Datasheets/ds30891.pdf',
        'confirmed', 'Read DS30891: SMA case, 40 V, 3 A, 0.5 V at most. An SS34 was planned; Vishay makes it in the larger SMC case, which does not fit these pads.', mark='B340A'),
    'SMBJ18A': P('D_SMB', 'SMBJ18A', 'Transient suppressor, 18 V stand-off, 600 W', 'https://www.vishay.com/docs/88392/smbj.pdf',
        'confirmed', 'Read 88392: starts at 20 V, holds a spike at 29.2 V. The 28 V type planned first lets 45.4 V through, and the regulator behind it stands 35 V.', mark='18A'),
    'SMCJ18A': P('D_SMC', 'SMCJ18A', 'Transient suppressor, 18 V stand-off, 1500 W', 'https://www.vishay.com/docs/88394/smcj.pdf',
        'confirmed', 'Read 88394: starts at 20 V, holds a spike at 29.2 V. The 28 V type planned first lets 45.4 V through, over the limit of the throttle bridge (41 V), the 5 V regulator (45 V) and the safety regulator (35 V).', mark='18A'),
    'L33': P('L_12x12mm_H6mm', 'SRR1260-330M', 'Shielded inductor, 33 uH, 3 A, 60 milliohm', 'https://www.bourns.com/docs/Product-Datasheets/SRR1260.pdf',
        'confirmed', 'Read the Bourns table: 3.0 A of heating current, 2.8 A before it saturates; this board peaks near 1.3 A. The case is 12.5 mm, and there is room.', mark='330'),
    'FUSE': P('Fuse_1812_4532Metric', 'MF-MSMF110/33X', 'Resettable fuse, 1.1 A hold, 33 V, 1812', 'https://www.bourns.com/docs/Product-Datasheets/mfmsmf.pdf',
        'confirmed', 'Read the Bourns MF-MSMF table: 1.10 A hold, 2.20 A trip, 33 V. The 2 A parts of this size stop at 16 V.', mark='110'),
    'FUSE05': P('Fuse_1812_4532Metric', 'MF-MSMF050/30X', 'Resettable fuse, 0.5 A hold, 30 V, 1812', 'https://www.bourns.com/docs/Product-Datasheets/mfmsmf.pdf',
        'confirmed', 'Read the Bourns MF-MSMF table: 0.50 A hold, 1.00 A trip, 30 V.', mark='050'),
    # switches
    'IGBT': P('TO-252-2', 'STGD18N40LZT4', 'Ignition IGBT, clamps itself at 360 to 420 V, logic-level gate, DPAK', 'https://www.st.com/resource/en/datasheet/stgd18n40lzt4.pdf',
        'confirmed', 'Read DS13627 Rev 1: gate 1, collector 2 and tab, emitter 3; clamp 360 to 420 V; 1.35 V typical at 10 A and a 4.5 V gate; 180 mJ at 150 C; 1.6 k and 16 k inside the gate.', mark='GD18N40'),
    'FMMT459': P('SOT-23', 'FMMT459TA', 'High-voltage NPN, 500 V with the base held low', 'https://www.diodes.com/assets/Datasheets/FMMT459.pdf',
        'confirmed', 'Read DS33089 Rev. 7: 500 V collector to base and with the base held low, so it stays above the IGBT clamp of 420 V. An MMBTA44 was planned and would not have: 400 V (Diotec, 2026-01-08).', mark='459'),
    '2N7002': P('SOT-23', '2N7002', 'N-channel MOSFET, 60 V', 'https://www.diodes.com/assets/Datasheets/ds11303.pdf',
        'confirmed', 'Pinout read from DS11303 Rev. 33.', mark='702'),
    'BSS138': P('SOT-23', 'BSS138', 'N-channel MOSFET, 50 V, on at 3.3 V', 'https://www.diodes.com/assets/Datasheets/ds30144.pdf',
        'confirmed', 'Pinout read from DS30144 Rev. 25.', mark='SS'),
    'BSS84': P('SOT-23', 'BSS84', 'P-channel MOSFET, 50 V', 'https://diodes.com/datasheet/download/BSS84.pdf',
        'confirmed', 'Pinout read from the Diodes data sheet, May 2026.', mark='SP'),
    'AO3401A': P('SOT-23', 'AO3401A', 'P-channel MOSFET, 30 V, 4 A', 'https://www.aosmd.com/res/datasheets/AO3401A.pdf',
        'confirmed', 'Pinout read from Rev 3.1: 12 V at most on the gate, on at 2.5 V.', mark='X15'),
    'AO3400A': P('SOT-23', 'AO3400A', 'N-channel MOSFET, 30 V, 5.7 A', 'https://www.aosmd.com/res/datasheets/AO3400A.pdf',
        'confirmed', 'Pinout read from Rev 3.1: 12 V at most on the gate, on at 2.5 V.', mark='X0'),
    'BAV99': P('SOT-23', 'BAV99', 'Two switching diodes in series', 'https://diodes.com/datasheet/download/BAV99.pdf',
        'confirmed', 'Read the Diodes drawing: anode 1, cathode 2, middle 3. KiCad 9 names the pins K, A, K; its own drawing is right and its names are not.', mark='A7'),
    'VNH5019': P('ST_MultiPowerSO-30', 'VNH5019A-E', 'Full bridge for the throttle motor, 41 V', 'https://www.st.com/resource/en/datasheet/vnh5019a-e.pdf',
        'confirmed', 'Read DocID15701 Rev 11: pinout, 2.1 V input threshold, sense ratio about 7000.', mark='VNH5019A'),
    # analogue
    'INA180A1': P('SOT-23-5', 'INA180A1IDBVR', 'Current sense amplifier, 20 V/V', 'https://www.ti.com/lit/ds/symlink/ina180.pdf',
        'confirmed', 'Read SBOS741H: pinout A, 20 V/V, 350 kHz, 150 uV of offset at most with the input at ground.', mark='18A1'),
    'TLV9064': P(T14, 'TLV9064IPWR', 'Four rail-to-rail amplifiers, 10 MHz', 'https://www.ti.com/lit/ds/symlink/tlv9064.pdf',
        'confirmed', 'Pinout read from SBOS839N.', mark='TLV9064'),
    'LM2901': P(T14, 'LM2901BIPWR', 'Four comparators, open collector, 3.5 mV offset', 'https://www.ti.com/lit/ds/symlink/lm2901.pdf',
        'confirmed', 'Read SLCS006Z. The B version: 3.5 mV at most at 25 C, 5.5 mV over temperature. The plain LM2901 allows 15 mV, more than a third of the 40 mV that 100 mA makes.', mark='LM2901'),
    'LM2903': P('SOIC-8_3.9x4.9mm_P1.27mm', 'LM2903DR', 'Two comparators, open collector', 'https://www.ti.com/lit/ds/symlink/lm2903.pdf',
        'confirmed', 'Pinout read from SLCS005AH.', mark='LM2903'),
    'DAC7578': P(T16, 'DAC7578SPWR', 'Eight 12-bit converters, voltage output, I2C', 'https://www.ti.com/lit/ds/symlink/dac7578.pdf',
        'confirmed', 'Read SBAS496B: three-state address pin; the bus needs 0.7 of the supply, so these run from 3.3 V on COLDREAD and through level shifters on DOUBLE.', mark='DAC7578'),
    'ADC128S102': P(T16, 'ADC128S102CIMT/NOPB', 'Eight-input 12-bit converter, 1 MSPS, SPI', 'https://www.ti.com/lit/ds/symlink/adc128s102.pdf',
        'confirmed', 'Read SNAS298G: pinout as the KiCad symbol of the ST ADC1283 says; the output lets go while its select is high; the analogue supply wants 1 uF and 0.1 uF.', mark='128S102'),
    # logic
    'AHCT08': P(T14, 'SN74AHCT08PWR', 'Four AND gates, 5 V supply, 3.3 V inputs', 'https://www.ti.com/lit/ds/symlink/sn74ahct08.pdf',
        'confirmed', 'Read SCLS237P: "The inputs are high impedance when VCC = 0 V", up to 7 V. The gate lock depends on that.', mark='HB08'),
    'LV165': P(T16, 'SN74LV165APWR', 'Parallel-in shift register', 'https://www.ti.com/lit/ds/symlink/sn74lv165a.pdf',
        'confirmed', 'Read SCLS402R: inputs take 5.5 V, and the chip may be unpowered while they are driven.', mark='LV165A'),
    'AHC595': P(T16, 'SN74AHC595PWR', 'Shift register with output latch', 'https://www.ti.com/lit/ds/symlink/sn74ahc595.pdf',
        'confirmed', 'Pinout read from SCLS373N.', mark='HA595'),
    'AHCT595': P(T16, 'SN74AHCT595PWR', 'Shift register with output latch, 3.3 V inputs on a 5 V supply', 'https://www.ti.com/lit/ds/symlink/sn74ahct595.pdf',
        'confirmed', 'Pinout read from SCLS374Q.', mark='HB595'),
    'HC138': P(T16, 'SN74HC138PWR', 'Three-to-eight decoder', 'https://www.ti.com/lit/ds/symlink/sn74hc138.pdf',
        'confirmed', 'Pinout read from SCLS107G.', mark='HC138'),
    'HCT4051': P(T16, 'CD74HCT4051PWR', 'Eight-to-one analogue switch', 'https://www.ti.com/lit/ds/symlink/cd74hct4051.pdf',
        'confirmed', 'Pinout read from SCHS122O.', mark='HK4051'),
    'AHCT1G125': P('SOT-23-5', 'SN74AHCT1G125DBVR', 'One buffer, 5 V out from 3.3 V in', 'https://www.ti.com/lit/ds/symlink/sn74ahct1g125.pdf',
        'confirmed', 'Pinout read from SCLS378P.', mark='B25'),
    'TCAN1051': P('SOIC-8_3.9x4.9mm_P1.27mm', 'TCAN1051HGVDR', 'CAN transceiver with a 3.3 V logic supply', 'https://www.ti.com/lit/ds/symlink/tcan1051hgv.pdf',
        'confirmed', 'Read SLLSES8E: pinout of the types with a V, logic supply on pin 5, silent mode on pin 8. Same pins as the TJA1051T/3, whose document could not be opened.', mark='1051V'),
    'RPACK4': P('R_Array_Convex_4x0603', 'CAY16 series, F4 or J4', 'Four resistors, convex ends', 'https://www.bourns.com/docs/Product-Datasheets/CAY16.pdf',
        'confirmed', 'Read the Bourns sheet (a copy): four separate resistors straight across, 0.8 mm pitch, 62 mW each.'),
    # small things
    'LED_RED': P('LED_0805_2012Metric', 'APT2012SURCK', 'LED, red, 0805', 'https://www.kingbrightusa.com/images/catalog/SPEC/APT2012SURCK.pdf', 'confirmed', 'Read the Kingbright sheet: pin 1 is the cathode, as drawn.'),
    'LED_GREEN': P('LED_0805_2012Metric', 'APT2012LZGCK', 'LED, green, 0805', 'https://www.kingbrightusa.com/images/catalog/SPEC/APT2012LZGCK.pdf', 'confirmed', 'Read the Kingbright sheet: pin 1 is the cathode; 2.65 V at 2 mA, so it lights from 3.3 V, dimly.'),
    'LED_AMBER': P('LED_0805_2012Metric', 'APT2012SECK', 'LED, orange, 0805', 'https://www.kingbrightusa.com/images/catalog/SPEC/APT2012SECK.pdf', 'confirmed', 'Read the Kingbright sheet: pin 1 is the cathode.'),
    'CP220': P('CP_Elec_10x10.5', 'EEEFK1H221P', 'Electrolytic capacitor, 220 uF, 50 V, 10 x 10.2 mm', 'https://docs.rs-online.com/2a16/A700000015346754.pdf',
        'confirmed', 'Read the Panasonic FK table (a copy): 0.18 ohm, 670 mA. The 100 uF type is a smaller can and does not fit these pads.'),
    'CP330': P('CP_Elec_10x10.5', 'EEEFK1V331P', 'Electrolytic capacitor, 330 uF, 35 V, 10 x 10.2 mm', 'https://docs.rs-online.com/2a16/A700000015346754.pdf',
        'confirmed', 'Read the Panasonic FK table (a copy): 0.08 ohm, 850 mA. TI asks for 82 to 820 uF with low resistance. The 16 V type is a smaller can and does not fit these pads.'),
    'BTN': P('SW_SPST_TL3342', 'TL3342F160QG', 'Push button', 'https://www.e-switch.com/product-catalog/tact/product-lines/tl3342-series-tact-switch'),
    'HDR2': P('PinHeader_1x02_P2.54mm_Vertical', 'TSW-102-07-G-S', 'Pin header 1 x 2, 2.54 mm', 'https://suddendocs.samtec.com/catalog_english/tsw_th.pdf', 'confirmed', 'Any header with this pitch fits. Samtec rates its pins above 4 A.'),
    'HDR3': P('PinHeader_1x03_P2.54mm_Vertical', 'generic', 'Pin header 1 x 3, 2.54 mm', '', 'generic'),
    'HDR4': P('PinHeader_1x04_P2.54mm_Vertical', 'generic', 'Pin header 1 x 4, 2.54 mm', '', 'generic'),
    'TP': P('TestPoint_Pad_D1.5mm', '', 'Test pad', '', 'generic'),
}
for _n in (2, 3, 4, 6, 8, 9):
    CAT['TB%d' % _n] = P(TB % (_n, _n), 'MKDS 1,5/%2d-5,08' % _n, 'Screw terminal, %d way, 5.08 mm' % _n, 'https://www.phoenixcontact.com/us/products/1715721/pdf',
        'confirmed', 'Read the Phoenix sheet of the 2 way type (a copy of 2016): 17.5 A a pole, 15 A or 10 A by the American rules, 1.3 mm holes, 5.08 mm. The longer ones are the same series; their own sheets were not read.')
R_FP = {'0603': 'R_0603_1608Metric', '1206': 'R_1206_3216Metric', '2512': 'R_2512_6332Metric'}
C_FP = {'100nF': ('C_0603_1608Metric', '50 V X7R'), '1nF': ('C_0603_1608Metric', '50 V C0G'), '10nF': ('C_0603_1608Metric', '50 V X7R'), '1uF': ('C_0805_2012Metric', '25 V X7R'),
        '10uF': ('C_1206_3216Metric', '25 V X7R'), '4.7uF': ('C_1206_3216Metric', '50 V X7R'), '33nF': ('C_0603_1608Metric', '50 V X7R'), '220pF': ('C_0603_1608Metric', '50 V C0G')}
RAILS = ('GND', '+3V3', '+5V', '+5VS', '+3V3S', 'BATT', 'VBAT', 'VGATE')


def resistor_number(value, size):
    """Vishay's order number. 1 %: the value in four places with R, K or M as the point."""
    if size == '2512':
        assert value == '20m'
        return 'WSL2512R0200FEA'
    unit = value[-1].upper()
    digits = value[:-1]
    whole, _, part = digits.partition('.')
    code = (whole + unit + part).ljust(4, '0')
    return 'CRCW%s%sFKEA' % (size, code if len(whole) < 3 else whole + unit)


def units(key):
    """Which pins belong together in a part with several gates, comparators or amplifiers: {unit: {'+', '-', 'in', 'out'}}."""
    out = {}
    for number, name, kind, unit in PINS[key]['pins']:
        if kind == 'power_in':
            continue
        u = out.setdefault(unit, {'in': []})
        if name in ('+', '-'):
            u[name] = number
        elif kind == 'input':
            u['in'].append(number)
        else:
            u['out'] = number
    return out


def supply(key):
    """The supply pins of a part: {name: [numbers]}."""
    out = {}
    for number, name, kind, _unit in PINS[key]['pins']:
        if kind == 'power_in':
            out.setdefault(name, []).append(number)
    return out


_symbols = {}


def symbol_for(key, prefix='U'):
    """A drawn box for an IC, with the numbers, names and electrical types of the KiCad library."""
    if key in _symbols:
        return _symbols[key]
    pins = PINS[key]['pins']
    many = len(set(p[3] for p in pins)) > 2
    left, right = [], []
    for number, name, kind, unit in pins:
        if many and kind != 'power_in':
            name = ('IN%d%s' % (unit, name) if name in ('+', '-') else '%d%s' % (unit, 'IN' if kind == 'input' else 'OUT'))
        if key == 'PICO' and name in ('GND', 'AGND'):       # KiCad marks these as supply outputs; on a carrier board they are fed
            kind = 'passive'
        if key == 'ADC128S102' and name == 'DOUT':          # lets go of the line while its select pin is high; KiCad's symbol says plain output
            kind = 'tri_state'
        name = name.replace('~{', '/').replace('}', '').replace('~', number)
        (right if kind in ('output', 'power_in', 'power_out', 'open_collector', 'tri_state') else left).append((number, name, kind))
    if not left or not right or abs(len(left) - len(right)) > 14:
        every = left + right
        left, right = every[:(len(every) + 1) // 2], every[(len(every) + 1) // 2:]
    _symbols[key] = kit.box(key, prefix, left, right)
    return _symbols[key]


def strip(name, n, labels=None):
    key = '%s_%d' % (name, n)
    if key not in _symbols:
        _symbols[key] = kit.box(key, 'J', [], [(i + 1, str(i + 1), 'passive') for i in range(n)])
    return _symbols[key]


THREE = {'2N7002': 'NMOS', 'BSS138': 'NMOS', 'AO3400A': 'NMOS', 'BSS84': 'PMOS', 'AO3401A': 'PMOS', 'FMMT459': 'NPN', 'IGBT': 'IGBT', 'BAV99': 'BAV99'}
TWO = {'B340A': 'DS', 'SMBJ18A': 'DZ', 'SMCJ18A': 'DZ', 'L33': 'L', 'FUSE': 'F', 'FUSE05': 'F', 'CP220': 'CP', 'CP330': 'CP', 'LED_RED': 'LED', 'LED_GREEN': 'LED', 'LED_AMBER': 'LED', 'BTN': 'SW'}


class Sheet(object):
    """A kit.Board plus what the layout needs: where a small part wants to sit, and roles to find parts by."""

    def __init__(self, name, title, tagline):
        self.b = kit.Board('coldread-' + name, title, REV, DATE, 'lumidren', NOTE)
        self.b.name, self.b.tagline = name, tagline
        self.b.near, self.b.claims, self.b.connectors, self.b.roles, self.b.hv = {}, [], {}, {}, set()
        self.b.pinmap = {}

    def section(self, name, note=''):
        self.b.section(name, note)

    def part(self, key, nets, near=None, value=None, ref=None, dnp=False):
        c = CAT[key]
        sym = THREE.get(key) or TWO.get(key)
        if key == 'TP':
            sym = 'TP'
        elif not sym:
            if key.startswith('TB') or key.startswith('HDR') or key == 'SOCKET24':
                sym = strip({'T': 'Terminal', 'H': 'Header', 'S': 'Socket'}[key[0]], len(nets))
            else:
                sym = symbol_for(c['sym'] or key, 'RN' if key == 'RPACK4' else 'U')
        p = self.b.add(sym, value or c['mpn'] or key, nets, footprint=c['fp'], mpn=c['mpn'], desc=c['desc'], dnp=dnp, ref=ref)
        p.datasheet, p.key, p.mark = c['ds'], key, c['mark']
        if near:
            self.b.near[p.ref] = near
        return p

    def R(self, value, a, b, near=None, size='0603', tol='1 %', note=''):
        p = self.b.add('R', value, {1: a, 2: b}, footprint='coldread:' + R_FP[size], mpn=resistor_number(value, size), desc='Resistor, %s, %s, %s%s' % (value, tol, size, note))
        p.datasheet, p.key, p.mark = '', 'R' + size, None
        if near:
            self.b.near[p.ref] = near
        return p

    def C(self, value, a, b, near=None):
        fp, kind = C_FP[value]
        p = self.b.add('C', value, {1: a, 2: b}, footprint='coldread:' + fp, mpn='generic', desc='Ceramic capacitor, %s, %s, %s' % (value, kind, fp.split('_')[1]))
        p.datasheet, p.key, p.mark = '', 'C_' + value, None
        if near:
            self.b.near[p.ref] = near
        return p

    def pack(self, value, pairs, near=None):
        """A four-resistor array: pins 1 to 4 face 8 to 5."""
        pairs = list(pairs) + [(NC, NC)] * (4 - len(pairs))
        nets = {}
        for i, (a, b) in enumerate(pairs):
            nets[i + 1], nets[8 - i] = a, b
        return self.part('RPACK4', nets, near, value='4x ' + value)

    def ic(self, key, nets, rails, near=None, value=None, decouple=True):
        """An IC. rails: {supply pin name: net}. Every supply pin that is not ground gets 100 nF beside it."""
        k = CAT[key]['sym'] or key
        nets = dict((str(a), b) for a, b in nets.items())
        caps = []
        for name, numbers in supply(k).items():
            for i, number in enumerate(numbers):
                if number not in nets:
                    nets[number] = rails.get(name, 'GND')
                if nets[number] != 'GND' and i == 0:
                    caps.append((number, nets[number]))
        p = self.part(key, nets, near, value=value)
        p.caps = []
        if decouple:
            for number, net in caps:
                p.caps.append(self.C('100nF', net, 'GND', (p.ref, number)).ref)
        return p

    def led(self, colour, anode, cathode, near=None):
        return self.part('LED_' + colour, {1: cathode, 2: anode}, near, value=colour)

    def tp(self, net, name=None, near=None):
        return self.part('TP', {1: net}, near, value=name or net.strip('+'))

    def flag(self, net):
        """Tells KiCad's rule check that a net is fed from outside or through a part it cannot see through."""
        p = self.b.add('FLAG', 'PWR_FLAG', {1: net}, footprint='', desc='')
        p.datasheet, p.key, p.mark = '', 'FLAG', None
        return p

    def connector(self, part, title, labels):
        self.b.connectors[part.ref] = (title, labels)

    def claim(self, sentence, test):
        self.b.claims.append((sentence, test))


def on(d, net):
    """Every (part, pin number) on a net."""
    return [(p, pin) for p in d.parts for pin, n in p.nets.items() if n == net]


def real(d):
    """The parts that exist on the board: not KiCad's power flags."""
    return [p for p in d.parts if not p.ref.startswith('#')]


def shape(d, part_sets, strip_digits):
    """Describes groups of parts so that two groups can be compared: what, value, and where each pin goes with the group's own number taken out."""
    out = []
    for number, parts in part_sets:
        out.append(sorted((p.key, p.value, tuple(sorted((pin, strip_digits(net, number)) for pin, net in p.nets.items()))) for p in parts))
    return out
