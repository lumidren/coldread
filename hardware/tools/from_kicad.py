# -*- coding: utf-8 -*-
"""Copies pinouts and footprints out of KiCad's own libraries, so that none is typed from memory.

    python3 hardware/tools/from_kicad.py /usr/share/kicad        needs a KiCad install; the results are in the repo

Writes  hardware/tools/pins.json       number, name, electrical type and unit of every pin of every symbol used
        hardware/coldread.pretty/      the footprints used, as KiCad ships them

The KiCad libraries are CC-BY-SA 4.0 with an exception for use in designs. https://www.kicad.org/libraries/license/
"""
import json
import os
import re
import shutil
import sys

sys.dont_write_bytecode = True
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import sexpr as S  # noqa: E402

SYMBOLS = {
    'INA180A1': 'Amplifier_Current:INA180A1', 'LM2901': 'Comparator:LM2901', 'LM2903': 'Comparator:LM2903', 'AHCT08': '74xx:74LS08',
    'LV165': '74xx:74HC165', 'AHC595': '74xx:74AHC595', 'AHCT595': '74xx:74AHCT595', 'HC138': '74xx:74HC138', 'HCT4051': '74xx:74HCT4051',
    'DAC7578': 'Analog_DAC:DAC7578xPW', 'ADC128S102': 'Analog_ADC:ADC1283', 'TJA1051': 'Interface_CAN_LIN:TJA1051T-3',
    'VNH5019': 'Driver_Motor:VNH5019A-E', 'LM2596S': 'Regulator_Switching:LM2596S-5', 'AMS1117': 'Regulator_Linear:AMS1117-3.3',
    'L78M05': 'Regulator_Linear:LM78M05_TO252', 'TLV9064': 'Amplifier_Operational:TLV9064', 'MMBTA44': 'Transistor_BJT:MMBTA44',
    'BSS84': 'Transistor_FET:BSS84', '2N7002': 'Transistor_FET:2N7002', 'AO3401A': 'Transistor_FET:AO3401A', 'AO3400A': 'Transistor_FET:AO3400A',
    'BSS138': 'Transistor_FET:BSS138', 'BAV99': 'Diode:BAV99', 'AHCT1G125': '74xGxx:74AHCT1G125', 'PICO': 'MCU_Module:RaspberryPi_Pico',
    'RPACK4': 'Device:R_Pack04', 'IGBT': 'Device:Q_NIGBT_GCE',
}
FOOTPRINTS = [
    'Package_TO_SOT_SMD:SOT-23', 'Package_TO_SOT_SMD:SOT-23-5', 'Package_TO_SOT_SMD:SOT-223-3_TabPin2', 'Package_TO_SOT_SMD:TO-252-2',
    'Package_TO_SOT_SMD:TO-263-5_TabPin3', 'Package_SO:TSSOP-14_4.4x5mm_P0.65mm', 'Package_SO:TSSOP-16_4.4x5mm_P0.65mm',
    'Package_SO:SOIC-8_3.9x4.9mm_P1.27mm', 'Package_SO:ST_MultiPowerSO-30', 'Resistor_SMD:R_0603_1608Metric', 'Resistor_SMD:R_1206_3216Metric',
    'Resistor_SMD:R_2512_6332Metric', 'Resistor_SMD:R_Array_Convex_4x0603', 'Capacitor_SMD:C_0603_1608Metric', 'Capacitor_SMD:C_0805_2012Metric',
    'Capacitor_SMD:C_1206_3216Metric', 'Capacitor_SMD:CP_Elec_10x10.5', 'Diode_SMD:D_SMA', 'Diode_SMD:D_SMB', 'Diode_SMD:D_SMC', 'LED_SMD:LED_0805_2012Metric',
    'Inductor_SMD:L_12x12mm_H6mm', 'Fuse:Fuse_1812_4532Metric', 'Fuse:Fuse_2920_7451Metric',
    'TerminalBlock_Phoenix:TerminalBlock_Phoenix_MKDS-1,5-2-5.08_1x02_P5.08mm_Horizontal', 'TerminalBlock_Phoenix:TerminalBlock_Phoenix_MKDS-1,5-3-5.08_1x03_P5.08mm_Horizontal',
    'TerminalBlock_Phoenix:TerminalBlock_Phoenix_MKDS-1,5-4-5.08_1x04_P5.08mm_Horizontal', 'TerminalBlock_Phoenix:TerminalBlock_Phoenix_MKDS-1,5-6-5.08_1x06_P5.08mm_Horizontal',
    'TerminalBlock_Phoenix:TerminalBlock_Phoenix_MKDS-1,5-8-5.08_1x08_P5.08mm_Horizontal', 'TerminalBlock_Phoenix:TerminalBlock_Phoenix_MKDS-1,5-9-5.08_1x09_P5.08mm_Horizontal',
    'Connector_PinSocket_2.54mm:PinSocket_1x24_P2.54mm_Vertical', 'Connector_PinHeader_2.54mm:PinHeader_1x02_P2.54mm_Vertical',
    'Connector_PinHeader_2.54mm:PinHeader_1x03_P2.54mm_Vertical', 'Connector_PinHeader_2.54mm:PinHeader_1x04_P2.54mm_Vertical',
    'Module:RaspberryPi_Pico_SMD', 'MountingHole:MountingHole_3.2mm_M3', 'Button_Switch_SMD:SW_SPST_TL3342', 'TestPoint:TestPoint_Pad_D1.5mm', 'Fiducial:Fiducial_1mm_Mask2mm',
]


def symbol(lib, name):
    for s in S.kids(lib, 'symbol'):
        if s[1] == name:
            return s
    raise SystemExit('no symbol ' + name)


def main():
    share = sys.argv[1]
    version = open(os.path.join(share, 'symbols', 'Device.kicad_sym'), encoding='utf-8').read(400)
    out = {'source': 'KiCad symbol libraries, file version ' + re.search(r'\(version (\d+)\)', version).group(1), 'symbols': {}}
    cache = {}
    for key, path in sorted(SYMBOLS.items()):
        libname, name = path.split(':')
        if libname not in cache:
            with open(os.path.join(share, 'symbols', libname + '.kicad_sym'), encoding='utf-8') as fh:
                cache[libname] = S.parse(fh.read())[0]
        s = symbol(cache[libname], name)
        props = dict((p[1], p[2]) for p in S.kids(s, 'property'))
        base = s
        while S.kid(base, 'extends'):
            base = symbol(cache[libname], S.kid(base, 'extends')[1])
        pins = []
        for unit in S.kids(base, 'symbol'):
            number, style = unit[1].split('_')[-2:]
            if style not in ('0', '1'):         # style 2 is the De Morgan drawing of the same pins
                continue
            for p in S.kids(unit, 'pin'):
                pins.append([S.kid(p, 'number')[1], S.kid(p, 'name')[1], p[1], int(number)])
        pins.sort(key=lambda p: (len(p[0]), p[0]))
        out['symbols'][key] = {'kicad': path, 'datasheet': props.get('Datasheet', ''), 'pins': pins}
    with open(os.path.join(HERE, 'pins.json'), 'w', encoding='utf-8', newline='\n') as fh:
        fh.write(json.dumps(out, indent=1, sort_keys=True) + '\n')
    pretty = os.path.join(os.path.dirname(HERE), 'coldread.pretty')
    os.makedirs(pretty, exist_ok=True)
    for path in FOOTPRINTS:
        libname, name = path.split(':')
        shutil.copyfile(os.path.join(share, 'footprints', libname + '.pretty', name + '.kicad_mod'), os.path.join(pretty, name + '.kicad_mod'))
    print('%d symbols, %d footprints' % (len(out['symbols']), len(FOOTPRINTS)))


if __name__ == '__main__':
    main()
