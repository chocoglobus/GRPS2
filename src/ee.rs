//! Emotion Engine (EE) — MIPS R5900.
//! 128-bit GPR, VU0 (COP2), delay slots, branch-likely, MOVZ/MOVN,
//! COP0, FPU (COP1), LD/SD (fixed), знаковое расширение 32->64, INTC/DMAC.

use log::{debug, warn};
use std::collections::HashSet;
use crate::memory::Memory;

pub const EXC_INT: u32 = 0;
pub const EXC_ADEL: u32 = 4;
pub const EXC_ADES: u32 = 5;
pub const EXC_SYSCALL: u32 = 8;
pub const EXC_BREAK: u32 = 9;
pub const EXC_RI: u32 = 10;

pub struct Ee {
    pub gpr: [u64; 32],
    pub hi128: [u64; 32],
    pub vu0: [[u64; 2]; 32],

    pub fpr: [u32; 32],
    pub fcr31: u32,

    pub hi: u64,
    pub lo: u64,
    pub pc: u32,
    pub next_pc: u32,

    pub in_delay_slot: bool,
    pub pending_target: Option<u32>,
    pub skip_delay_slot: bool,

    pub cop0: [u32; 32],
    pub cycle_count: u64,

    exception_occurred: bool,
    seen_mmi: HashSet<u32>,
}

impl Ee {
    pub fn new() -> Self {
        let mut cpu = Self {
            gpr: [0; 32],
            hi128: [0; 32],
            vu0: [[0; 2]; 32],
            fpr: [0; 32],
            fcr31: 0,
            hi: 0,
            lo: 0,
            pc: 0xBFC0_0000,
            next_pc: 0xBFC0_0004,
            in_delay_slot: false,
            pending_target: None,
            skip_delay_slot: false,
            cop0: [0; 32],
            cycle_count: 0,
            exception_occurred: false,
            seen_mmi: HashSet::new(),
        };
        cpu.cop0[12] = 0x7040_0004;
        cpu.cop0[15] = 0x0000_2E20;
        cpu
    }

    fn set_branch(&mut self, target: u32) {
        if self.in_delay_slot {
            warn!("Branch inside delay slot at PC=0x{:08X}", self.pc);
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

        let bev = (self.cop0[12] >> 22) & 1;
        let vector = if bev == 1 { 0xBFC0_0380 } else { 0x8000_0180 };

        self.in_delay_slot = false;
        self.pending_target = None;
        self.skip_delay_slot = false;
        self.exception_occurred = true;

        self.pc = vector;
        self.next_pc = vector.wrapping_add(4);
    }

    pub fn step(&mut self, mem: &mut Memory) {
        self.cycle_count += 1;
        self.cop0[9] = self.cop0[9].wrapping_add(1);

        let status = self.cop0[12];
        let exl = (status >> 1) & 1;
        let erl = (status >> 2) & 1;
        let ie = status & 1;
        if exl == 0 && erl == 0 && ie == 1 {
            let intc_ok = (status & 0x400) != 0 && mem.intc_pending();
            let dmac_ok = (status & 0x800) != 0 && mem.dmac_pending();
            if intc_ok || dmac_ok {
                self.cop0[13] |= 1 << 10;
                self.raise_exception(EXC_INT, None);
                return;
            }
        }

        self.exception_occurred = false;

        let instr = mem.read32(self.pc);
        let in_ds = self.in_delay_slot;
        debug!("PC=0x{:08X} instr=0x{:08X} ds={}", self.pc, instr, in_ds);

        let delayed_target = if in_ds { self.pending_target.take() } else { None };

        self.execute(instr, mem);

        if self.exception_occurred {
            self.gpr[0] = 0;
            self.hi128[0] = 0;
            return;
        }

        if self.skip_delay_slot {
            self.skip_delay_slot = false;
            self.pc = self.pc.wrapping_add(8);
            self.next_pc = self.pc.wrapping_add(4);
            self.in_delay_slot = false;
            self.pending_target = None;
            self.gpr[0] = 0;
            self.hi128[0] = 0;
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
        self.hi128[0] = 0;
    }
fn execute(&mut self, instr: u32, mem: &mut Memory) {
    let op = (instr >> 26) & 0x3F;
    let rs = ((instr >> 21) & 0x1F) as usize;
    let rt = ((instr >> 16) & 0x1F) as usize;
    let rd = ((instr >> 11) & 0x1F) as usize;
    let sa = (instr >> 6) & 0x1F;
    let funct = instr & 0x3F;
    let imm = (instr & 0xFFFF) as u16;
    let simm = imm as i16 as i32 as i64;

    match op {
        0x00 => self.execute_special(rs, rt, rd, sa, funct),
        0x01 => {
            let link = matches!(rt, 0x10 | 0x11 | 0x1F);
            let likely = matches!(rt, 0x02 | 0x03 | 0x12 | 0x13);
            let cond = match rt {
                0x00 | 0x10 => (self.gpr[rs] as i64) < 0,
                0x01 | 0x11 | 0x1F => (self.gpr[rs] as i64) >= 0,
                0x02 | 0x12 => (self.gpr[rs] as i64) < 0,
                0x03 | 0x13 => (self.gpr[rs] as i64) >= 0,
                _ => { warn!("Unknown REGIMM rt=0x{:X} at PC=0x{:08X}", rt, self.pc); false }
            };
            if cond {
                if link { self.gpr[31] = (self.pc as u64).wrapping_add(8); }
                let target = (self.pc as i32 + 4 + (simm as i32) * 4) as u32;
                self.set_branch(target);
            } else if likely {
                self.skip_delay_slot = true;
            }
        }
        0x02 => {
            let target = ((self.pc + 4) & 0xF000_0000) | ((instr & 0x03FF_FFFF) << 2);
            self.set_branch(target);
        }
        0x03 => {
            self.gpr[31] = (self.pc as u64).wrapping_add(8);
            let target = ((self.pc + 4) & 0xF000_0000) | ((instr & 0x03FF_FFFF) << 2);
            self.set_branch(target);
        }
        0x04 => { if self.gpr[rs] == self.gpr[rt] { let t = (self.pc as i32 + 4 + (simm as i32) * 4) as u32; self.set_branch(t); } }
        0x05 => { if self.gpr[rs] != self.gpr[rt] { let t = (self.pc as i32 + 4 + (simm as i32) * 4) as u32; self.set_branch(t); } }
        0x06 => { if (self.gpr[rs] as i64) <= 0 { let t = (self.pc as i32 + 4 + (simm as i32) * 4) as u32; self.set_branch(t); } }
        0x07 => { if (self.gpr[rs] as i64) > 0 { let t = (self.pc as i32 + 4 + (simm as i32) * 4) as u32; self.set_branch(t); } }

        0x14 => { if self.gpr[rs] == self.gpr[rt] { let t = (self.pc as i32 + 4 + (simm as i32) * 4) as u32; self.set_branch(t); } else { self.skip_delay_slot = true; } }
        0x15 => { if self.gpr[rs] != self.gpr[rt] { let t = (self.pc as i32 + 4 + (simm as i32) * 4) as u32; self.set_branch(t); } else { self.skip_delay_slot = true; } }
        0x16 => { if (self.gpr[rs] as i64) <= 0 { let t = (self.pc as i32 + 4 + (simm as i32) * 4) as u32; self.set_branch(t); } else { self.skip_delay_slot = true; } }
        0x17 => { if (self.gpr[rs] as i64) > 0 { let t = (self.pc as i32 + 4 + (simm as i32) * 4) as u32; self.set_branch(t); } else { self.skip_delay_slot = true; } }

        0x09 => self.gpr[rt] = (self.gpr[rs] as i32).wrapping_add(simm as i32) as i64 as u64,
        0x0A => self.gpr[rt] = if (self.gpr[rs] as i64) < simm { 1 } else { 0 },
        0x0B => self.gpr[rt] = if (self.gpr[rs] as u64) < (simm as u64) { 1 } else { 0 },
        0x0C => self.gpr[rt] = (self.gpr[rs] as u32 & imm as u32) as i32 as i64 as u64,
        0x0D => self.gpr[rt] = (self.gpr[rs] as u32 | imm as u32) as i32 as i64 as u64,
        0x0E => self.gpr[rt] = (self.gpr[rs] as u32 ^ imm as u32) as i32 as i64 as u64,
        0x0F => self.gpr[rt] = ((imm as u32) << 16) as i32 as i64 as u64,
        0x10 => self.execute_cop0(rs, rt, rd, funct),
        0x11 => self.execute_cop1(rs, rt, rd, sa, funct),
        0x1C..=0x1F => self.execute_mmi(op, rs, rt, rd, sa, funct, instr),
        0x3C..=0x3E => self.execute_q(op, rs, rt, rd, sa, funct, instr),

        0x3F => { // SD — store doubleword
            let a = self.gpr[rs].wrapping_add(simm as u64) as u32;
            let val = self.gpr[rt];
            mem.write32(a, val as u32);
            mem.write32(a.wrapping_add(4), (val >> 32) as u32);
        }

        0x20 => { let a = self.gpr[rs].wrapping_add(simm as u64) as u32; self.gpr[rt] = mem.read8(a) as i8 as i64 as u64; }
        0x21 => { let a = self.gpr[rs].wrapping_add(simm as u64) as u32; self.gpr[rt] = mem.read16(a) as i16 as i64 as u64; }
        0x23 => { let a = self.gpr[rs].wrapping_add(simm as u64) as u32; self.gpr[rt] = mem.read32(a) as i32 as i64 as u64; }
        0x24 => { let a = self.gpr[rs].wrapping_add(simm as u64) as u32; self.gpr[rt] = mem.read8(a) as u64; }
        0x25 => { let a = self.gpr[rs].wrapping_add(simm as u64) as u32; self.gpr[rt] = mem.read16(a) as u64; }
        0x28 => { let a = self.gpr[rs].wrapping_add(simm as u64) as u32; mem.write8(a, self.gpr[rt] as u8); }
        0x29 => { let a = self.gpr[rs].wrapping_add(simm as u64) as u32; mem.write16(a, self.gpr[rt] as u16); }
        0x2B => { let a = self.gpr[rs].wrapping_add(simm as u64) as u32; mem.write32(a, self.gpr[rt] as u32); }
        0x31 => { let a = self.gpr[rs].wrapping_add(simm as u64) as u32; self.fpr[rt] = mem.read32(a); }
        0x37 => { // LD — load doubleword
            let a = self.gpr[rs].wrapping_add(simm as u64) as u32;
            let lo = mem.read32(a) as u64;
            let hi = mem.read32(a.wrapping_add(4)) as u64;
            self.gpr[rt] = lo | (hi << 32);
        }
        0x39 => { let a = self.gpr[rs].wrapping_add(simm as u64) as u32; mem.write32(a, self.fpr[rt]); }
        _ => {
            warn!("Unhandled opcode 0x{:02X} at PC=0x{:08X} instr=0x{:08X}", op, self.pc, instr);
            self.raise_exception(EXC_RI, None);
        }
    }
}

fn execute_cop0(&mut self, rs: usize, rt: usize, rd: usize, _funct: u32) {
    match rs {
        0x00 => self.gpr[rt] = (self.cop0[rd] as i32 as i64) as u64,
        0x04 => self.cop0[rd] = self.gpr[rt] as u32,
        0x10 => self.cop0[12] &= !(1 << 1),
        _ => warn!("Unhandled COP0 rs=0x{:X} at PC=0x{:08X}", rs, self.pc),
    }
}

fn execute_cop1(&mut self, rs: usize, rt: usize, rd: usize, sa: u32, funct: u32) {
    match rs {
        0x00 => { self.gpr[rt] = (self.fpr[rd] as i32 as i64) as u64; }
        0x02 => {
            if rd == 31 { self.gpr[rt] = (self.fcr31 as i32 as i64) as u64; }
            else if rd == 0 { self.gpr[rt] = 0x0000_2E20; }
            else { self.gpr[rt] = 0; }
        }
        0x04 => { self.fpr[rt] = self.gpr[rd] as u32; }
        0x06 => { if rd == 31 { self.fcr31 = self.gpr[rt] as u32; } }
        0x10 => {
            match funct {
                0x00 => { let a = f32::from_bits(self.fpr[rd]); let b = f32::from_bits(self.fpr[rt]); self.fpr[sa as usize] = (a + b).to_bits(); }
                0x01 => { let a = f32::from_bits(self.fpr[rd]); let b = f32::from_bits(self.fpr[rt]); self.fpr[sa as usize] = (a - b).to_bits(); }
                0x02 => { let a = f32::from_bits(self.fpr[rd]); let b = f32::from_bits(self.fpr[rt]); self.fpr[sa as usize] = (a * b).to_bits(); }
                0x03 => { let a = f32::from_bits(self.fpr[rd]); let b = f32::from_bits(self.fpr[rt]); self.fpr[sa as usize] = (a / b).to_bits(); }
                0x04 => { let a = f32::from_bits(self.fpr[rd]); self.fpr[sa as usize] = a.sqrt().to_bits(); }
                0x05 => { let a = f32::from_bits(self.fpr[rd]); self.fpr[sa as usize] = a.abs().to_bits(); }
                0x06 => { self.fpr[sa as usize] = self.fpr[rd]; }
                0x07 => { let a = f32::from_bits(self.fpr[rd]); self.fpr[sa as usize] = (-a).to_bits(); }
                0x0D => { let v = self.fpr[rd] as i32; self.fpr[sa as usize] = (v as f32).to_bits(); }
                0x24 => { let a = f32::from_bits(self.fpr[rd]); self.fpr[sa as usize] = (a as i32) as u32; }
                0x20 => { self.fpr[sa as usize] = self.fpr[rd]; }
                0x30..=0x3F => {
                    let a = f32::from_bits(self.fpr[rd]);
                    let b = f32::from_bits(self.fpr[rt]);
                    let cond = match funct {
                        0x30 => false,
                        0x31 => false,
                        0x32 => a == b,
                        0x33 => a == b,
                        0x34 => a < b,
                        0x35 => a < b,
                        0x36 => a <= b,
                        0x37 => a <= b,
                        0x38 => false,
                        0x39 => false,
                        0x3A => a == b,
                        0x3B => a == b,
                        0x3C => a < b,
                        0x3D => a < b,
                        0x3E => a <= b,
                        0x3F => a <= b,
                        _ => false,
                    };
                    if cond { self.fcr31 |= 1 << 23; } else { self.fcr31 &= !(1 << 23); }
                }
                _ => { warn!("Unhandled COP1 funct 0x{:02X} at PC=0x{:08X}", funct, self.pc); }
            }
        }
        _ => warn!("Unhandled COP1 rs=0x{:X} at PC=0x{:08X}", rs, self.pc),
    }
}
    fn execute_mmi(&mut self, op: u32, _rs: usize, _rt: usize, _rd: usize, _sa: u32, funct: u32, instr: u32) {
        if self.seen_mmi.insert(instr) {
            warn!("MMI op=0x{:02X} funct=0x{:02X} instr=0x{:08X} at PC=0x{:08X}", op, funct, instr, self.pc);
        }
    }

    fn execute_q(&mut self, op: u32, rs: usize, rt: usize, rd: usize, _sa: u32, funct: u32, instr: u32) {
        match rs {
            0x1A => { let v = self.vu0[rd & 0x1F]; self.gpr[rt] = v[0]; self.hi128[rt] = v[1]; }
            0x1D => { let v = [self.gpr[rt], self.hi128[rt]]; self.vu0[rd & 0x1F] = v; }
            0x02 | 0x03 | 0x07 => {}
            _ => {
                if self.seen_mmi.insert(instr) {
                    warn!("Q-op=0x{:02X} rs=0x{:02X} rt=0x{:02X} funct=0x{:02X} instr=0x{:08X} at PC=0x{:08X}",
                          op, rs, rt, funct, instr, self.pc);
                }
            }
        }
    }

    fn execute_special(&mut self, rs: usize, rt: usize, rd: usize, sa: u32, funct: u32) {
        match funct {
            0x00 => self.gpr[rd] = ((self.gpr[rt] as u32).wrapping_shl(sa)) as i32 as i64 as u64,
            0x02 => self.gpr[rd] = ((self.gpr[rt] as u32).wrapping_shr(sa)) as i32 as i64 as u64,
            0x03 => self.gpr[rd] = ((self.gpr[rt] as i32) >> sa) as i64 as u64,
            0x04 => self.gpr[rd] = ((self.gpr[rt] as u32).wrapping_shl(self.gpr[rs] as u32)) as i32 as i64 as u64,
            0x06 => self.gpr[rd] = ((self.gpr[rt] as u32).wrapping_shr(self.gpr[rs] as u32)) as i32 as i64 as u64,
            0x07 => { let sh = self.gpr[rs] as u32; self.gpr[rd] = ((self.gpr[rt] as i32) >> sh) as i64 as u64; }

            0x08 => {
                let target = self.gpr[rs] as u32;
                if target < 0x1000 {
                    warn!("JR to low address 0x{:08X} at PC=0x{:08X} (ra=0x{:08X})",
                          target, self.pc, self.gpr[31] as u32);
                }
                self.set_branch(target);
            }
            0x09 => {
                let target = self.gpr[rs] as u32;
                if target < 0x1000 {
                    warn!("JALR to low address 0x{:08X} at PC=0x{:08X}", target, self.pc);
                }
                self.gpr[rd] = (self.pc as u64).wrapping_add(8);
                self.set_branch(target);
            }

            0x0A => { if self.gpr[rt] == 0 { self.gpr[rd] = self.gpr[rs]; } }
            0x0B => { if self.gpr[rt] != 0 { self.gpr[rd] = self.gpr[rs]; } }
            0x0C => self.raise_exception(EXC_SYSCALL, None),
            0x0D => self.raise_exception(EXC_BREAK, None),
            0x0F => {}
            0x10 => self.gpr[rd] = self.hi,
            0x11 => self.hi = self.gpr[rs],
            0x12 => self.gpr[rd] = self.lo,
            0x13 => self.lo = self.gpr[rs],
            0x18 => { let a = self.gpr[rs] as i32 as i64; let b = self.gpr[rt] as i32 as i64; let r = a.wrapping_mul(b); self.lo = r as u64; self.hi = ((r >> 32) as i32 as i64) as u64; }
            0x19 => { let a = self.gpr[rs] as u32 as u64; let b = self.gpr[rt] as u32 as u64; let r = a.wrapping_mul(b); self.lo = r & 0xFFFF_FFFF; self.hi = (r >> 32) & 0xFFFF_FFFF; }
            0x1A => { let a = self.gpr[rs] as i32; let b = self.gpr[rt] as i32; if b != 0 { self.lo = (a / b) as i64 as u64; self.hi = (a % b) as i64 as u64; } }
            0x1B => { let a = self.gpr[rs] as u32; let b = self.gpr[rt] as u32; if b != 0 { self.lo = (a / b) as u64; self.hi = (a % b) as u64; } }
            0x20 => self.gpr[rd] = (self.gpr[rs] as i32).wrapping_add(self.gpr[rt] as i32) as i64 as u64,
            0x21 => self.gpr[rd] = (self.gpr[rs] as i32).wrapping_add(self.gpr[rt] as i32) as i64 as u64,
            0x22 => self.gpr[rd] = (self.gpr[rs] as i32).wrapping_sub(self.gpr[rt] as i32) as i64 as u64,
            0x23 => self.gpr[rd] = (self.gpr[rs] as i32).wrapping_sub(self.gpr[rt] as i32) as i64 as u64,
            0x24 => self.gpr[rd] = ((self.gpr[rs] as u32) & (self.gpr[rt] as u32)) as i32 as i64 as u64,
            0x25 => self.gpr[rd] = ((self.gpr[rs] as u32) | (self.gpr[rt] as u32)) as i32 as i64 as u64,
            0x26 => self.gpr[rd] = ((self.gpr[rs] as u32) ^ (self.gpr[rt] as u32)) as i32 as i64 as u64,
            0x27 => self.gpr[rd] = (!((self.gpr[rs] as u32) | (self.gpr[rt] as u32))) as i32 as i64 as u64,
            0x2A => self.gpr[rd] = if (self.gpr[rs] as i64) < (self.gpr[rt] as i64) { 1 } else { 0 },
            0x2B => self.gpr[rd] = if (self.gpr[rs] as u64) < (self.gpr[rt] as u64) { 1 } else { 0 },
            0x2C => self.gpr[rd] = (self.gpr[rs] as i64).wrapping_add(self.gpr[rt] as i64) as u64,
            0x2D => self.gpr[rd] = self.gpr[rs].wrapping_add(self.gpr[rt]),
            0x2E => self.gpr[rd] = (self.gpr[rs] as i64).wrapping_sub(self.gpr[rt] as i64) as u64,
            0x2F => self.gpr[rd] = self.gpr[rs].wrapping_sub(self.gpr[rt]),
            0x38 => {
                let a = [self.gpr[rs], self.hi128[rs]];
                let b = [self.gpr[rt], self.hi128[rt]];
                let shift = sa & 0x7F;
                if shift < 64 {
                    self.vu0[0] = [
                        (b[0] >> shift) | (b[1] << (64 - shift)),
                        (b[1] >> shift) | (a[0] << (64 - shift)),
                    ];
                } else {
                    let s = shift - 64;
                    self.vu0[0] = [b[1] >> s, a[0] >> s];
                }
            }
            0x3C | 0x3F => {
                if self.seen_mmi.insert(funct) {
                    warn!("SPECIAL funct 0x{:02X} (unimplemented) at PC=0x{:08X}", funct, self.pc);
                }
            }
            _ => {
                warn!("Unhandled SPECIAL funct 0x{:02X} at PC=0x{:08X}", funct, self.pc);
                self.raise_exception(EXC_RI, None);
            }
        }
    }
}
