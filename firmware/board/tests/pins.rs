//! Follows the wires a second way: from the printed page hardware/PINOUT.md, with the chips' own pin lists written out
//! here again. `hardware/tools/firmware_pins.py` made the tables from the netlist.
use coldread_board::pins::*;
use std::collections::HashMap;

/// chip -> pin -> signal, and module pin name -> net, for the COLDREAD half of the page.
fn page() -> (HashMap<String, HashMap<u8, String>>, HashMap<String, String>) {
    let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../hardware/PINOUT.md")).unwrap();
    let (_, text) = text.split_once("## COLDREAD").unwrap();
    let (mut chips, mut names) = (HashMap::new(), HashMap::new());
    for line in text.lines().filter(|l| l.starts_with('|')) {
        let c: Vec<&str> = line.trim_matches('|').split('|').map(|x| x.trim()).collect();
        if c.len() == 3 && c[0].starts_with('U') {
            let pins = c[2].split(", ").map(|p| p.split_once(' ').unwrap()).map(|(n, s)| (n.parse().unwrap(), s.trim_matches('`').to_string())).collect();
            chips.insert(c[0].to_string(), pins);
        } else if c.len() == 3 && c[0].parse::<u8>().is_ok() {
            names.insert(c[2].trim_matches('`').to_string(), c[1].trim_start_matches("Teensy ").to_string());
        }
    }
    (chips, names)
}

/// Simulates shifting 24 or 40 bits into 595s: the signals in the order of the bits that reach them.
fn latched(chips: &HashMap<String, HashMap<u8, String>>, chain: &[&str]) -> Vec<Option<String>> {
    let n = chain.len() * 8;
    // cell 0 is QA of the first chip; every clock moves each bit one cell on
    let cells: Vec<(usize, u8)> = (0..chain.len()).flat_map(|k| [15, 1, 2, 3, 4, 5, 6, 7].map(|p| (k, p))).collect();
    (0..n).map(|sent| cells[n - 1 - sent]).map(|(k, pin)| chips[chain[k]].get(&pin).cloned()).collect()
}

/// The same for 165s, which give their H input first.
fn loaded(chips: &HashMap<String, HashMap<u8, String>>, chain: &[&str]) -> Vec<Option<String>> {
    chain.iter().rev().flat_map(|c| [6, 5, 4, 3, 14, 13, 12, 11].map(|p| chips[*c].get(&p).cloned())).collect()
}

fn same(table: &[u8], order: &[Option<String>], name: impl Fn(usize) -> String) {
    for (k, place) in table.iter().enumerate() {
        assert_eq!(order[*place as usize].as_deref(), Some(name(k + 1).as_str()));
    }
}

#[test]
fn shift_registers() {
    let (c, _) = page();
    let scan = loaded(&c, &["U47", "U48", "U49", "U50", "U51"]);
    same(&SCAN_TRIP, &scan, |n| format!("TRIP{n}"));
    same(&SCAN_FLY, &scan, |n| format!("FLY{n}"));
    same(&SCAN_DIN, &scan, |n| format!("DIN{n}F"));
    let slow = latched(&c, &["U66", "U67", "U68", "U69", "U70"]);
    same(&REG_SINK, &slow, |n| format!("SK{n}"));
    same(&REG_PULLUP_OFF, &slow, |n| format!("PU{n}"));
    same(&REG_MUX_ADDRESS, &slow, |n| format!("MUXA{}", n - 1));
    same(&REG_MUX_OFF, &slow, |n| format!("MUXE{n}"));
    let safe = latched(&c, &["U28", "U29", "U30"]);
    same(&SAFE, &safe, |n| format!("SAFE{n}"));
    assert_eq!(safe[SAFE_E as usize].as_deref(), Some("SAFE_E"));
    let see = loaded(&c, &["U31", "U32", "U33"]);
    same(&SEE_CMD, &see, |n| format!("CMD{n}"));
    assert_eq!(see[SEE_CMD_E as usize].as_deref(), Some("CMD_E"));
}

#[test]
fn converters() {
    let (c, _) = page();
    let input = |chips: &[&str], place: u8| c[chips[place as usize / 8]][&(place % 8 + 4)].clone();
    let (clever, safety) = (["U52", "U53", "U54", "U55", "U56"], ["U57", "U58", "U59", "U60"]);
    for n in 0..18 {
        assert_eq!(input(&clever, ADC_I[n]), format!("I{}", n + 1));
        assert_eq!(input(&safety, SADC_I[n]), format!("I{}", n + 1));
        let dac = ["U34", "U35", "U36"][DAC_TRIP[n] as usize / 8];
        let pin = [4, 13, 5, 12, 6, 11, 7, 10][DAC_TRIP[n] as usize % 8];
        assert_eq!(c[dac][&pin], format!("TH{}", n + 1));
        let switch = ["U62", "U63", "U64"][MUX_V[n] as usize / 8];
        let pin = [13, 14, 15, 12, 1, 5, 2, 4][MUX_V[n] as usize % 8];
        assert_eq!(c[switch][&pin], format!("V{}", n + 1));
    }
    for n in 0..12 {
        assert_eq!(input(&clever, ADC_AN[n]), format!("ANF{}", n + 1));
        assert_eq!(input(&safety, SADC_AN[n]), format!("ANF{}", n + 1));
    }
    for (place, net) in [(ADC_VDIF, "VDIF"), (ADC_VMB, "VMB"), (ADC_VBATS, "VBATS"), (ADC_WBF, "WBF"), (ADC_ETB_I, "ETB_I"), (ADC_KNOCK[0], "KN1"), (ADC_KNOCK[1], "KN2")] {
        assert_eq!(input(&clever, place), net);
    }
}

#[test]
fn module_pins() {
    let (_, names) = page();
    for (n, pin) in CMD.iter().enumerate() {
        assert_eq!(names[&format!("CMD{}", n + 1)], pin.to_string());
    }
    for (net, pin) in [("CMD_E", CMD_E), ("ETB_A", ETB_A), ("ETB_B", ETB_B), ("CRANK_T", CRANK_T), ("HB_T", HB_T), ("SCAN_LD", SCAN_LD), ("CSA0", CSA0), ("CSA1", CSA1), ("CSA2", CSA2), ("CS_EN", CS_EN), ("WB_RDYT", WB_RDYT)] {
        assert_eq!(names[net], pin.to_string(), "{net}");
    }
    for (net, gpio) in [("CRANK_S", CRANK_S), ("HB_S", HB_S), ("BENCH", BENCH), ("GATE_ON", GATE_ON), ("RLY_ON", RLY_ON), ("SF_OE", SF_OE), ("SF_LAT", SF_LAT), ("SEE_Q", SEE_Q), ("SCS1", SCS[0]), ("SCS4", SCS[3])] {
        assert_eq!(names[net], format!("GPIO{gpio}"), "{net}");
    }
}
