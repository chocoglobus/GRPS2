//! I/O Processor (IOP) — MIPS R3000A (как в PS1).
//! 32-bit GPR, HI/LO, PC, delay slots, COP0 (минимум).

use log::{debug, info, warn};
use std::collections::VecDeque;
use crate::memory::Memory;

pub const EXC_INT: u32 = 0;
pub const EXC_ADEL: u32 = 4;
pub const EXC_ADES: u32 = 5;
pub const EXC_SYSCALL: u32 = 8;
pub const EXC_BREAK: u32 = 9;
pub const EXC_RI: u32 = 10;
pub const EXC_OV: u32 = 12;

pub struct Iop {
    pub gpr: [u32; 32],
    pub hi: u32,
    pub lo: u32,
    pub pc: u32,
    pub next_pc: u32,

    pub in_delay_slot: bool,
    pub pending_target: Option<u32>,

    pub cop0: [u32; 32],
    pub cycle_count: u64,

    exception_occurred: bool,
    pc_history: VecDeque<u32>,
    reset_logged: bool,
    loop_logged: u32,
}

impl Iop {
    pub fn new() -> Self {
        let mut cpu = Self {
            gpr: [0; 32],
            hi: 0,
            lo: 0,
            pc: 0xBFC0_2000,
            next_pc: 0xBFC0_2004,
            in_delay_slot: false,
            pending_target: None,
            cop0: [0; 32],
            cycle_count: 0,
            exception_occurred: false,
            pc_history: VecDeque::with_capacity(16),
            reset_logged: false,
            loop_logged: 0,
        };
        cpu.cop0[12] = 0x0000_0000;
        cpu.cop0[15] = 0x0000_0002; // PRId: R3000A
        cpu
    }

    fn set_branch(&mut self, target: u32) {
        if self.in_delay_slot {
            warn!("IOP: branch inside delay slot at PC=0x{:08X}", self.pc);
        }
        self.pending_target = Some(target);
    }

    fn raise_exception(&mut self, code: u32, bad_addr: Option<u32>) {
        self.cop0[14] = if self.in_delay_slot {
            self.pc.wrapping_sub(4)
        } else {
            self.pc
        };

        let mut cause = self.cop0[13] & !(0x1F << 2);
        cause |= (code & 0x1F) << 2;
        if self.in_delay_slot {
            cause |= 1 << 31;
        } else {
            cause &= !(1 << 31);
        }
        self.cop0[13] = cause;

        if let Some(addr) = bad_addr {
            self.cop0[8] = addr;
        }

        self.in_delay_slot = false;
        self.pending_target = None;
        self.exception_occurred = true;

        let bev = (self.cop0[12] >> 22) & 1;
        self.pc = if bev != 0 { 0xBFC0_0180 } else { 0x8000_0080 };
        self.next_pc = self.pc.wrapping_add(4);
    }

    fn valid_pc(pc: u32) -> bool {
        (0xBFC0_0000..0xC000_0000).contains(&pc)
            || (0x9FC0_0000..0xA000_0000).contains(&pc)
            || (0x0000_0000..0x0020_0000).contains(&pc)
            || (0x8000_0000..0x8020_0000).contains(&pc)
            || (0xA000_0000..0xA020_0000).contains(&pc)
    }

    pub fn step(&mut self, mem: &mut Memory) {
        self.cycle_count += 1;
        self.cop0[9] = self.cop0[9].wrapping_add(1);
        self.exception_occurred = false;

        if !Self::valid_pc(self.pc) {
            if !self.reset_logged {
                self.reset_logged = true;
                warn!("IOP PC вышел за пределы валидных регионов: 0x{:08X} — сброс на 0xBFC0_2000", self.pc);
                warn!("IOP история PC (последние 16):");
                for hist_pc in &self.pc_history {
                    warn!("  IOP 0x{:08X}  instr=0x{:08X}", hist_pc, mem.iop_read32(*hist_pc));
                }
                warn!("IOP ra=0x{:08X} sp=0x{:08X} cop0[12]=0x{:08X} cop0[13]=0x{:08X}",
                      self.gpr[31], self.gpr[29], self.cop0[12], self.cop0[13]);
            }
            self.pc = 0xBFC0_2000;
            self.next_pc = 0xBFC0_2004;
            self.in_delay_slot = false;
            self.pending_target = None;
            self.pc_history.clear();
        }

        self.pc_history.push_back(self.pc);
        if self.pc_history.len() > 16 {
            self.pc_history.pop_front();
        }

        // Логируем цикл релокации IOPBOOT (0xBFC0207C) — первые 20 итераций
        if self.pc == 0xBFC0_207C && self.loop_logged < 20 {
            self.loop_logged += 1;
            info!("IOP reloc loop #{}: t0=0x{:08X} t1=0x{:08X} t2=0x{:08X}",
                  self.loop_logged, self.gpr[8], self.gpr[9], self.gpr[10]);
        }

        let status = self.cop0[12];
        let exl = (status >> 1) & 1;
        let erl = (status >> 2) & 1;
        let ie = status & 1;
        if exl == 0 && erl == 0 && ie == 1 {
            let intc_ok = (status & 0x400) != 0 && mem.intc_pending();
            if intc_ok {
                self.cop0[13] |= 1 << 10;
                self.raise_exception(EXC_INT, None);
                return;
            }
        }

        let instr = mem.iop_read32(self.pc);
        let in_ds = self.in_delay_slot;
        debug!("IOP PC=0x{:08X} instr=0x{:08X} ds={}", self.pc, instr, in_ds);

        let delayed_target = if in_ds { self.pending_target.take() } else { None };

        self.execute(instr, mem);

        if self.exception_occurred {
            self.gpr[0] = 0;
            return;
        }

        if let Some(target) = delayed_target {
            self.pc = target;
            self.next_pc = target.wrapping_add(4);
            self.in_delay_slot = false;
        } else if let Some(target) = self.pending_target.take() {
            self.pc = self.pc.wrapping_add(4);
            self.next_pc = self.pc.wrapping_add(4);
            self.pending_target = Some(target);
            self.in_delay_slot = true;
        } else {
            self.pc = self.pc.wrapping_add(4);
            self.next_pc = self.pc.wrapping_add(4);
            self.in_delay_slot = false;
        }

        self.gpr[0] = 0;
    }

    fn execute(&mut self, instr: u32, mem: &mut Memory) {
        let op = (instr >> 26) & 0x3F;
        let rs = ((instr >> 21) & 0x1F) as usize;
        let rt = ((instr >> 16) & 0x1F) as usize;
        let rd = ((instr >> 11) & 0x1F) as usize;
        let sa = (instr >> 6) & 0x1F;
        let funct = instr & 0x3F;
        let imm = (instr & 0xFFFF) as u16;
        let simm = imm as i16 as i32;

        match op {
            0x00 => self.execute_special(rs, rt, rd, sa, funct),
            0x01 => {
                let link = matches!(rt, 0x10 | 0x11 | 0x1F);
                let cond = match rt {
                    0x00 | 0x10 => (self.gpr[rs] as i32) < 0,
                    0x01 | 0x11 | 0x1F => (self.gpr[rs] as i32) >= 0,
                    _ => { warn!("IOP unknown REGIMM rt=0x{:X}", rt); false }
                };
                if cond {
                    if link { self.gpr[31] = self.pc.wrapping_add(8); }
                    let target = (self.pc as i32 + 4 + simm * 4) as u32;
                    self.set_branch(target);
                }
            }
            0x02 => {
                let target = ((self.pc + 4) & 0xF000_0000) | ((instr & 0x03FF_FFFF) << 2);
                self.set_branch(target);
            }
            0x03 => {
                self.gpr[31] = self.pc.wrapping_add(8);
                let target = ((self.pc + 4) & 0xF000_0000) | ((instr & 0x03FF_FFFF) << 2);
                self.set_branch(target);
            }
            0x04 => { if self.gpr[rs] == self.gpr[rt] { let t = (self.pc as i32 + 4 + simm * 4) as u32; self.set_branch(t); } }
            0x05 => { if self.gpr[rs] != self.gpr[rt] { let t = (self.pc as i32 + 4 + simm * 4) as u32; self.set_branch(t); } }
            0x06 => { if (self.gpr[rs] as i32) <= 0 { let t = (self.pc as i32 + 4 + simm * 4) as u32; self.set_branch(t); } }
            0x07 => { if (self.gpr[rs] as i32) > 0 { let t = (self.pc as i32 + 4 + simm * 4) as u32; self.set_branch(t); } }
            0x08 => {
                let a = self.gpr[rs] as i32;
                match a.checked_add(simm) {
                    Some(r) => self.gpr[rt] = r as u32,
                    None => { self.gpr[rt] = a.wrapping_add(simm) as u32; self.raise_exception(EXC_OV, None); }
                }
            }
            0x09 => self.gpr[rt] = (self.gpr[rs] as i32).wrapping_add(simm) as u32,
            0x0A => self.gpr[rt] = if (self.gpr[rs] as i32) < simm { 1 } else { 0 },
            0x0B => self.gpr[rt] = if self.gpr[rs] < (simm as u32) { 1 } else { 0 },
            0x0C => self.gpr[rt] = self.gpr[rs] & (imm as u32),
            0x0D => self.gpr[rt] = self.gpr[rs] | (imm as u32),
            0x0E => self.gpr[rt] = self.gpr[rs] ^ (imm as u32),
            0x0F => self.gpr[rt] = (imm as u32) << 16,
            0x10 => self.execute_cop0(rs, rt, rd, funct),
            0x20 => { let a = self.gpr[rs].wrapping_add(simm as u32); self.gpr[rt] = mem.iop_read8(a) as i8 as i32 as u32; }
            0x21 => { let a = self.gpr[rs].wrapping_add(simm as u32); self.gpr[rt] = mem.iop_read16(a) as i16 as i32 as u32; }
            0x23 => { let a = self.gpr[rs].wrapping_add(simm as u32); self.gpr[rt] = mem.iop_read32(a); }
            0x24 => { let a = self.gpr[rs].wrapping_add(simm as u32); self.gpr[rt] = mem.iop_read8(a) as u32; }
            0x25 => { let a = self.gpr[rs].wrapping_add(simm as u32); self.gpr[rt] = mem.iop_read16(a) as u32; }
            0x28 => { let a = self.gpr[rs].wrapping_add(simm as u32); mem.iop_write8(a, self.gpr[rt] as u8); }
            0x29 => { let a = self.gpr[rs].wrapping_add(simm as u32); mem.iop_write16(a, self.gpr[rt] as u16); }
            0x2B => { let a = self.gpr[rs].wrapping_add(simm as u32); mem.iop_write32(a, self.gpr[rt]); }
            _ => {
                warn!("IOP unhandled opcode 0x{:02X} at PC=0x{:08X}", op, self.pc);
                self.raise_exception(EXC_RI, None);
            }
        }
    }

    fn execute_cop0(&mut self, rs: usize, rt: usize, rd: usize, _funct: u32) {
        match rs {
            0x00 => self.gpr[rt] = self.cop0[rd],
            0x04 => self.cop0[rd] = self.gpr[rt],
            0x10 => {
                let erl = (self.cop0[12] >> 2) & 1;
                self.cop0[12] &= !(1 << 1);
                if erl != 0 {
                    self.cop0[12] &= !(1 << 2);
                }
            }
            _ => warn!("IOP unhandled COP0 rs=0x{:X}", rs),
        }
    }
    fn execute_special(&mut self, rs: usize, rt: usize, rd: usize, sa: u32, funct: u32) {
        match funct {
            0x00 => self.gpr[rd] = (self.gpr[rt] as u32) << sa,
            0x02 => self.gpr[rd] = (self.gpr[rt] as u32) >> sa,
            0x03 => self.gpr[rd] = ((self.gpr[rt] as i32) >> sa) as u32,
            0x04 => self.gpr[rd] = (self.gpr[rt] as u32) << (self.gpr[rs] & 0x1F),
            0x06 => self.gpr[rd] = (self.gpr[rt] as u32) >> (self.gpr[rs] & 0x1F),
            0x07 => { let sh = self.gpr[rs] & 0x1F; self.gpr[rd] = ((self.gpr[rt] as i32) >> sh) as u32; }
            0x08 => { let t = self.gpr[rs]; self.set_branch(t); }
            0x09 => { let t = self.gpr[rs]; self.gpr[rd] = self.pc.wrapping_add(8); self.set_branch(t); }
            0x0C => self.raise_exception(EXC_SYSCALL, None),
            0x0D => self.raise_exception(EXC_BREAK, None),
            0x0F => {}
            0x10 => self.gpr[rd] = self.hi,
            0x11 => self.hi = self.gpr[rs],
            0x12 => self.gpr[rd] = self.lo,
            0x13 => self.lo = self.gpr[rs],
            0x18 => {
                let a = self.gpr[rs] as i32 as i64;
                let b = self.gpr[rt] as i32 as i64;
                let r = a.wrapping_mul(b);
                self.lo = r as u32;
                self.hi = (r >> 32) as u32;
            }
            0x19 => {
                let a = self.gpr[rs] as u32 as u64;
                let b = self.gpr[rt] as u32 as u64;
                let r = a.wrapping_mul(b);
                self.lo = r as u32;
                self.hi = (r >> 32) as u32;
            }
            0x1A => {
                let a = self.gpr[rs] as i32;
                let b = self.gpr[rt] as i32;
                if b != 0 {
                    if a == i32::MIN && b == -1 {
                        self.lo = i32::MIN as u32;
                        self.hi = 0;
                    } else {
                        self.lo = (a / b) as u32;
                        self.hi = (a % b) as u32;
                    }
                }
            }
            0x1B => {
                let a = self.gpr[rs];
                let b = self.gpr[rt];
                if b != 0 {
                    self.lo = a / b;
                    self.hi = a % b;
                }
            }
            0x20 => {
                let a = self.gpr[rs] as i32;
                let b = self.gpr[rt] as i32;
                match a.checked_add(b) {
                    Some(r) => self.gpr[rd] = r as u32,
                    None => { self.gpr[rd] = a.wrapping_add(b) as u32; self.raise_exception(EXC_OV, None); }
                }
            }
            0x21 => self.gpr[rd] = self.gpr[rs].wrapping_add(self.gpr[rt]),
            0x22 => {
                let a = self.gpr[rs] as i32;
                let b = self.gpr[rt] as i32;
                match a.checked_sub(b) {
                    Some(r) => self.gpr[rd] = r as u32,
                    None => { self.gpr[rd] = a.wrapping_sub(b) as u32; self.raise_exception(EXC_OV, None); }
                }
            }
            0x23 => self.gpr[rd] = self.gpr[rs].wrapping_sub(self.gpr[rt]),
            0x24 => self.gpr[rd] = self.gpr[rs] & self.gpr[rt],
            0x25 => self.gpr[rd] = self.gpr[rs] | self.gpr[rt],
            0x26 => self.gpr[rd] = self.gpr[rs] ^ self.gpr[rt],
            0x27 => self.gpr[rd] = !(self.gpr[rs] | self.gpr[rt]),
            0x2A => self.gpr[rd] = if (self.gpr[rs] as i32) < (self.gpr[rt] as i32) { 1 } else { 0 },
            0x2B => self.gpr[rd] = if self.gpr[rs] < self.gpr[rt] { 1 } else { 0 },
            _ => {
                warn!("IOP unhandled SPECIAL funct 0x{:02X} at PC=0x{:08X}", funct, self.pc);
                self.raise_exception(EXC_RI, None);
            }
        }
    }
}
