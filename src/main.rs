#![allow(dead_code)]

use log::{info, warn};
use std::collections::{HashSet, VecDeque};

mod memory;
mod ee;
mod iop;

use memory::Memory;
use ee::Ee;
use iop::Iop;

fn hexdump(mem: &Memory, base: u32, len: u32) {
    let mut addr = base;
    let end = base.wrapping_add(len);
    while addr < end {
        let w = mem.read32(addr);
        info!("  0x{:08X}: 0x{:08X}", addr, w);
        addr = addr.wrapping_add(4);
    }
}

fn main() {
    env_logger::Builder::from_env(
        env_logger::Env::default().default_filter_or("info")
    ).init();

    info!("ps2emu starting (EE + IOP + Timer0..3 + FPU + LD/SD + PC guard + V0 PATCH + VBLANK + INTC 0x1000)...");

    let mut mem = Memory::new();
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
    let bios_path = std::env::var("PS2_BIOS").unwrap_or_else(|_| {
        format!("{}/storage/shared/ps2/bios/scph10000.bin", home)
    });
    if let Err(e) = mem.load_bios(&bios_path) {
        warn!("BIOS не загружен ({}): {}", bios_path, e);
        return;
    }

    let mut ee = Ee::new();
    let mut iop = Iop::new();

    ee.pc = 0xBFC0_0000;
    ee.next_pc = 0xBFC0_0004;

    let max_steps: u64 = 100_000_000;
    const TIMER_MULT: u32 = 8;
    const VBLANK_PERIOD: u64 = 500_000;

    let mut pc_history: VecDeque<u32> = VecDeque::with_capacity(64);
    let mut iop_history: VecDeque<u32> = VecDeque::with_capacity(64);
    let mut all_pcs: HashSet<u32> = HashSet::new();
    let mut bad_pc: Option<(u64, u32)> = None;
    let mut iop_resets: u64 = 0;
    let mut last_iop_pc = iop.pc;
    let mut v1_logged = false;
    let mut rdram_code_logged = false;
    let mut jloop_logged = false;
    let mut jloop2_count = 0u32;
    let mut delay_loop_count = 0u64;
    let mut iop_first_logged = 0u32;
    let mut patch088c_count = 0u32;
    let mut handler_logged = 0u32;
    let mut enter7518_logged = 0u32;
    let mut vblank_count = 0u64;
    let mut after7518_logged = 0u32;
    let mut seen7518 = false;
    let mut jloop2_dump_count = 0u32;
    let mut sif_read_logged = 0u32;
    let mut sif_write_logged = 0u32;

    for step in 0..max_steps {
        ee.step(&mut mem);
        iop.step(&mut mem);

        if ee.pc == 0xBFC0_088C && (ee.gpr[2] as i64) < 0 {
            patch088c_count += 1;
            if patch088c_count <= 5 {
                info!("PATCH at 0xBFC0088C: v0=0x{:016X} -> 0", ee.gpr[2]);
            }
            ee.gpr[2] = 0;
        }

        if iop.pc == 0xBFC0_2000 && last_iop_pc != 0xBFC0_2000 {
            iop_resets += 1;
        }
        last_iop_pc = iop.pc;

        if iop_first_logged < 50 {
            iop_first_logged += 1;
            info!("IOP PC#{} = 0x{:08X}", iop_first_logged, iop.pc);
        }

        for _ in 0..TIMER_MULT {
            mem.tick_timer0();
            mem.tick_timer1();
            mem.tick_timer2();
            mem.tick_timer3();
        }

        if step > 0 && step % VBLANK_PERIOD == 0 {
            vblank_count += 1;
            mem.intc_stat |= 0x4 | 0x1000;
            if vblank_count <= 5 {
                info!("VBlank #{} на шаге {} (intc_stat=0x{:08X}, mask=0x{:08X})",
                      vblank_count, step, mem.intc_stat, mem.intc_mask);
            }
        }

        if mem.sif_msflag != 0 && sif_write_logged < 10 {
            sif_write_logged += 1;
            info!("SIF MSFLAG стал 0x{:08X} на шаге {} (EE PC=0x{:08X}, IOP PC=0x{:08X})",
                  mem.sif_msflag, step, ee.pc, iop.pc);
        }
        if mem.sif_smflag != 0 && sif_read_logged < 10 {
            sif_read_logged += 1;
            info!("SIF SMFLAG стал 0x{:08X} на шаге {} (EE PC=0x{:08X}, IOP PC=0x{:08X})",
                  mem.sif_smflag, step, ee.pc, iop.pc);
        }
if ee.pc == 0x8000_7518 && enter7518_logged < 3 {
    enter7518_logged += 1;
    seen7518 = true;
    info!("=== EE вошёл в 0x80007518 (SPECIAL 0x3A) — вход #{} ===", enter7518_logged);
    info!("  instr=0x{:08X}", mem.read32(ee.pc));
    info!("  Последние 20 PC:");
    for hist_pc in pc_history.iter().rev().take(20).rev() {
        info!("    0x{:08X}  instr=0x{:08X}", hist_pc, mem.read32(*hist_pc));
    }
    info!("  --- hex вокруг 0x80007518 ---");
    hexdump(&mem, 0x8000_7500, 0x40);
}

if seen7518 && (0x8000_0000..0x8000_8000).contains(&ee.pc) && after7518_logged < 100 {
    after7518_logged += 1;
    info!("KSEG0 PC#{}: 0x{:08X} instr=0x{:08X}",
          after7518_logged, ee.pc, mem.read32(ee.pc));
}

if ee.pc == 0xBFC0_0598 {
    jloop2_count += 1;
    if jloop2_dump_count < 3 {
        jloop2_dump_count += 1;
        info!("=== EE вошёл в J . #2 (0xBFC00598) — дамп #{} (всего входов: {}) ===",
              jloop2_dump_count, jloop2_count);
        info!("  v0=0x{:016X} v1=0x{:016X} a0=0x{:016X} a1=0x{:016X}",
              ee.gpr[2], ee.gpr[3], ee.gpr[4], ee.gpr[5]);
        info!("  a2=0x{:016X} a3=0x{:016X} t0=0x{:016X} t1=0x{:016X}",
              ee.gpr[6], ee.gpr[7], ee.gpr[8], ee.gpr[9]);
        info!("  COP0 Status=0x{:08X} Cause=0x{:08X} EPC=0x{:08X} BadVaddr=0x{:08X}",
              ee.cop0[12], ee.cop0[13], ee.cop0[14], ee.cop0[8]);
        info!("  SIF main=0x{:08X} sub=0x{:08X} msflag=0x{:08X} smflag=0x{:08X}",
              mem.sif_mainaddr, mem.sif_subaddr, mem.sif_msflag, mem.sif_smflag);
        info!("  DMAC ctrl=0x{:08X} stat=0x{:08X} pcr=0x{:08X}",
              mem.dmac_ctrl, mem.dmac_stat, mem.dmac_pcr);
        info!("  INTC stat=0x{:08X} mask=0x{:08X}",
              mem.intc_stat, mem.intc_mask);
        info!("  Timer0 count=0x{:08X} mode=0x{:08X} comp=0x{:08X}",
              mem.timer0_count, mem.timer0_mode, mem.timer0_comp);
        info!("  Timer1 count=0x{:08X} mode=0x{:08X} comp=0x{:08X}",
              mem.timer1.count, mem.timer1.mode, mem.timer1.comp);
        info!("  Timer2 count=0x{:08X} mode=0x{:08X} comp=0x{:08X}",
              mem.timer2.count, mem.timer2.mode, mem.timer2.comp);
        info!("  Timer3 count=0x{:08X} mode=0x{:08X} comp=0x{:08X}",
              mem.timer3.count, mem.timer3.mode, mem.timer3.comp);
        info!("  Последние 32 PC:");
        for hist_pc in pc_history.iter().rev().take(32).rev() {
            info!("    0x{:08X}  instr=0x{:08X}", hist_pc, mem.read32(*hist_pc));
        }
        info!("  --- hex вокруг 0xBFC00598 ---");
        hexdump(&mem, 0xBFC0_0580, 0x40);
    }
}

if ee.pc == 0xBFC0_0704 && handler_logged < 5 {
    handler_logged += 1;
    info!("=== EE вошёл в обработчик исключения 0xBFC00704 ===");
    info!("  Cause=0x{:08X} EPC=0x{:08X} BadVaddr=0x{:08X} Status=0x{:08X}",
          ee.cop0[13], ee.cop0[14], ee.cop0[8], ee.cop0[12]);
    let epc = ee.cop0[14];
    info!("  instr at EPC=0x{:08X}: 0x{:08X}", epc, mem.read32(epc));
}
    if ee.pc == 0x9FC4_2B08 {
        delay_loop_count += 1;
        if delay_loop_count <= 5 {
            info!("delay-loop итерация {}: v1 = 0x{:016X}", delay_loop_count, ee.gpr[3]);
        }
    }

    if !v1_logged && ee.pc == 0x9FC4_2B08 {
        v1_logged = true;
        info!("EE вошёл в delay-loop 0x9FC42B08: v1 = 0x{:016X}", ee.gpr[3]);
    }

    if !rdram_code_logged && (0x9FC4_1000..0x9FC4_2000).contains(&ee.pc) {
        rdram_code_logged = true;
        info!("=== EE впервые вошёл в код RDRAM: PC=0x{:08X} ===", ee.pc);
    }

    if !jloop_logged && ee.pc == 0xBFC0_0928 {
        jloop_logged = true;
        info!("=== EE впервые вошёл в J . #1 (0xBFC00928) ===");
    }

    all_pcs.insert(ee.pc);
    pc_history.push_back(ee.pc);
    if pc_history.len() > 64 {
        pc_history.pop_front();
    }
    iop_history.push_back(iop.pc);
    if iop_history.len() > 64 {
        iop_history.pop_front();
    }

    let pc = ee.pc;
    let valid = (0xBFC0_0000..0xC000_0000).contains(&pc)
        || (0x9FC0_0000..0xA000_0000).contains(&pc)
        || (0x0000_0000..0x0200_0000).contains(&pc)
        || (0x8000_0000..0x8200_0000).contains(&pc)
        || (0xA000_0000..0xA200_0000).contains(&pc)
        || (0x7000_0000..0x7000_4000).contains(&pc);

    if !valid {
        bad_pc = Some((step, pc));
        warn!("!!! EE PC вышел за пределы валидных регионов: 0x{:08X} на шаге {}", pc, step);
        break;
    }

    if step % 5_000_000 == 0 && step > 0 {
        info!(
            "step {}: EE PC=0x{:08X}, IOP PC=0x{:08X}, timer0=0x{:08X}, timer3=0x{:08X}, vblanks={}",
            step, ee.pc, iop.pc, mem.timer0_count, mem.timer3.count, vblank_count
        );
    }
}

if let Some((step, pc)) = bad_pc {
    warn!("=== Остановка на невалидном PC: 0x{:08X} (шаг {}) ===", pc, step);
}

info!("=== Итог ===");
info!("EE PC=0x{:08X}", ee.pc);
info!("IOP PC=0x{:08X} (сбросов: {})", iop.pc, iop_resets);
info!("Патчей V0 на 0xBFC0088C: {}", patch088c_count);
info!("VBlank-ов сгенерировано: {}", vblank_count);
info!("Уникальных PC EE за всё время: {}", all_pcs.len());
info!("Итераций delay-loop (0x9FC42B08): {}", delay_loop_count);
info!("Входов в J . #2 (0xBFC00598): {}", jloop2_count);
info!(
    "Timer0 count=0x{:08X} mode=0x{:08X} comp=0x{:08X}",
    mem.timer0_count, mem.timer0_mode, mem.timer0_comp
);
info!(
    "Timer1 count=0x{:08X} mode=0x{:08X} comp=0x{:08X}",
    mem.timer1.count, mem.timer1.mode, mem.timer1.comp
);
info!(
    "Timer2 count=0x{:08X} mode=0x{:08X} comp=0x{:08X}",
    mem.timer2.count, mem.timer2.mode, mem.timer2.comp
);
info!(
    "Timer3 count=0x{:08X} mode=0x{:08X} comp=0x{:08X}",
    mem.timer3.count, mem.timer3.mode, mem.timer3.comp
);
info!("INTC stat=0x{:08X} mask=0x{:08X}", mem.intc_stat, mem.intc_mask);
info!("DMAC ctrl=0x{:08X} stat=0x{:08X}", mem.dmac_ctrl, mem.dmac_stat);
info!(
    "COP0 EE Status=0x{:08X} Cause=0x{:08X} EPC=0x{:08X}",
    ee.cop0[12], ee.cop0[13], ee.cop0[14]
);
info!(
    "COP0 IOP Status=0x{:08X} Cause=0x{:08X} EPC=0x{:08X}",
    iop.cop0[12], iop.cop0[13], iop.cop0[14]
);
info!(
    "SIF main=0x{:08X} sub=0x{:08X} msflag=0x{:08X} smflag=0x{:08X}",
    mem.sif_mainaddr, mem.sif_subaddr, mem.sif_msflag, mem.sif_smflag
);
info!("SIO lcr=0x{:08X} ier=0x{:08X}", mem.sio_lcr, mem.sio_ier);

info!("=== Регистры EE ===");
for i in 0..32 {
    if ee.gpr[i] != 0 {
        info!("r{:02} = 0x{:016X}", i, ee.gpr[i]);
    }
}
info!("HI=0x{:016X} LO=0x{:016X}", ee.hi, ee.lo);
info!("FCR31=0x{:08X}", ee.fcr31);
    info!("=== RDRAM[0x00007500..0x00007540] ===");
    hexdump(&mem, 0x0000_7500, 0x40);

    info!("=== RDRAM[0x00005EE0..0x00005F80] ===");
    hexdump(&mem, 0x0000_5EE0, 0xA0);

    info!("=== RDRAM[0x00006300..0x00006340] ===");
    hexdump(&mem, 0x0000_6300, 0x40);

    info!("=== IOP RAM[0..0x100] ===");
    for addr in (0..0x100u32).step_by(4) {
        let w = mem.iop_read32(addr);
        if w != 0 {
            info!("0x{:08X}: 0x{:08X}", addr, w);
        }
    }

    info!("=== I/O HashMap ({} entries, первые 40) ===", mem.io.len());
    let mut keys: Vec<u32> = mem.io.keys().copied().collect();
    keys.sort();
    for k in keys.iter().take(40) {
        info!("io[0x{:08X}] = 0x{:02X}", k, mem.io[k]);
    }
}
