#![allow(dead_code)]

use log::{info, warn};
use std::collections::HashSet;

mod memory;
mod ee;
mod iop;

use memory::Memory;
use ee::Ee;
use iop::Iop;

fn main() {
    env_logger::Builder::from_env(
        env_logger::Env::default().default_filter_or("info")
    ).init();

    info!("ps2emu starting (EE + IOP)...");

    let mut mem = Memory::new();
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
    let bios_path = format!("{}/storage/shared/ps2/bios/scph10000.bin", home);
    if let Err(e) = mem.load_bios(&bios_path) {
        warn!("BIOS не загружен: {}", e);
        return;
    }

    let mut ee = Ee::new();
    let mut iop = Iop::new();

    ee.pc = 0xBFC0_0000;
    ee.next_pc = 0xBFC0_0004;

    let max_steps: u64 = 10_000_000;
    let mut recent_pcs: HashSet<u32> = HashSet::new();
    let mut all_pcs: HashSet<u32> = HashSet::new();

    for step in 0..max_steps {
        ee.step(&mut mem);
        iop.step(&mut mem);

        all_pcs.insert(ee.pc);
        recent_pcs.insert(ee.pc);

        if step > 0 && step % 500_000 == 0 {
            if recent_pcs.len() < 8 {
                warn!("Похоже на цикл EE. Уникальных PC за 500k: {}", recent_pcs.len());
                break;
            }
            recent_pcs.clear();
        }

        if step % 1_000_000 == 0 && step > 0 {
            info!(
                "step {}: EE PC=0x{:08X}, IOP PC=0x{:08X}",
                step, ee.pc, iop.pc
            );
        }
    }

    info!(
        "Готово. EE PC=0x{:08X}, IOP PC=0x{:08X}, уникальных PC EE: {}",
        ee.pc, iop.pc, all_pcs.len()
    );

    // Дамп I/O при остановке
    info!("=== I/O HashMap ({} entries) ===", mem.io.len());
    let mut keys: Vec<u32> = mem.io.keys().copied().collect();
    keys.sort();
    for k in keys.iter().take(80) {
        info!("io[0x{:08X}] = 0x{:02X}", k, mem.io[k]);
    }
}

