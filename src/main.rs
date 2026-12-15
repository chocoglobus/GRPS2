#![allow(dead_code)]

use log::{info, warn};
use std::collections::{HashSet, VecDeque};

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

    info!("ps2emu starting (EE + IOP + Timer0 + FPU + LD/SD + PC guard)...");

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

    let max_steps: u64 = 20_000_000;
    const TIMER_MULT: u32 = 8;

    let mut pc_history: VecDeque<u32> = VecDeque::with_capacity(20);
    let mut all_pcs: HashSet<u32> = HashSet::new();
    let mut bad_pc: Option<(u64, u32)> = None;

    for step in 0..max_steps {
        ee.step(&mut mem);
        iop.step(&mut mem);

        for _ in 0..TIMER_MULT {
            mem.tick_timer0();
        }

        all_pcs.insert(ee.pc);
        pc_history.push_back(ee.pc);
        if pc_history.len() > 20 {
            pc_history.pop_front();
        }

        // Проверка валидности PC
        let pc = ee.pc;
        let valid = (0xBFC0_0000..0xBFC8_0000).contains(&pc)
            || (0x9FC0_0000..0x9FC8_0000).contains(&pc)
            || (0x0000_0000..0x0200_0000).contains(&pc)
            || (0x8000_0000..0x8200_0000).contains(&pc)
            || (0xA000_0000..0xA200_0000).contains(&pc)
            || (0x7000_0000..0x7000_4000).contains(&pc);

        if !valid {
            bad_pc = Some((step, pc));
            warn!("!!! EE PC вышел за пределы валидных регионов: 0x{:08X} на шаге {}", pc, step);
            break;
        }

        if step % 1_000_000 == 0 && step > 0 {
            info!(
                "step {}: EE PC=0x{:08X}, IOP PC=0x{:08X}, timer0=0x{:08X}",
                step, ee.pc, iop.pc, mem.timer0_count
            );
        }
    }

    if let Some((step, pc)) = bad_pc {
        warn!("=== Остановка на невалидном PC: 0x{:08X} (шаг {}) ===", pc, step);
        warn!("=== Последние 20 PC ===");
        for hist_pc in &pc_history {
            warn!("  0x{:08X}  instr=0x{:08X}", hist_pc, mem.read32(*hist_pc));
        }
    }

    info!("=== Итог ===");
    info!("EE PC=0x{:08X}", ee.pc);
    info!("IOP PC=0x{:08X}", iop.pc);
    info!("Уникальных PC EE за всё время: {}", all_pcs.len());
    info!(
        "Timer0 count=0x{:08X} mode=0x{:08X} comp=0x{:08X}",
        mem.timer0_count, mem.timer0_mode, mem.timer0_comp
    );
    info!("INTC stat=0x{:08X} mask=0x{:08X}", mem.intc_stat, mem.intc_mask);
    info!("DMAC ctrl=0x{:08X} stat=0x{:08X}", mem.dmac_ctrl, mem.dmac_stat);
    info!(
        "COP0 Status=0x{:08X} Cause=0x{:08X} EPC=0x{:08X}",
        ee.cop0[12], ee.cop0[13], ee.cop0[14]
    );

    info!("=== Регистры EE ===");
    for i in 0..32 {
        if ee.gpr[i] != 0 {
            info!("r{:02} = 0x{:016X}", i, ee.gpr[i]);
        }
    }
    info!("HI=0x{:016X} LO=0x{:016X}", ee.hi, ee.lo);
    info!("FCR31=0x{:08X}", ee.fcr31);

    info!("=== RDRAM[0..0x100] ===");
    for addr in (0..0x100u32).step_by(4) {
        info!("0x{:08X}: 0x{:08X}", addr, mem.read32(addr));
    }

    info!("=== RDRAM[0x02000000-0x100 .. 0x02000000] (конец RDRAM) ===");
    let end = 0x0200_0000u32;
    let start = end - 0x100;
    let mut addr = start;
    while addr < end {
        info!("0x{:08X}: 0x{:08X}", addr, mem.read32(addr));
        addr = addr.wrapping_add(4);
    }

    info!("=== I/O HashMap ({} entries) ===", mem.io.len());
    let mut keys: Vec<u32> = mem.io.keys().copied().collect();
    keys.sort();
    for k in keys.iter().take(80) {
        info!("io[0x{:08X}] = 0x{:02X}", k, mem.io[k]);
    }
}

