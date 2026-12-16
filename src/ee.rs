//! Emotion Engine (EE) — MIPS R5900.

use log::{debug, warn};
use std::collections::HashSet;
use crate::memory::Memory;

pub const EXC_INT: u32 = 0;
pub const EXC_ADEL: u32 = 4;
pub const EXC_ADES: u32 = 5;
pub const EXC_SYSCALL: u32 = 8;
pub const EXC_BREAK: u32 = 9;
pub const EXC_RI: u32 = 10;
pub const EXC_OV: u32 = 12;

pub struct Ee {
    pub gpr: [u64; 32],
    pub hi128: [u64; 32],
    pub vu0: [[u64; 2]; 32],
    pub vu0_ctrl: [u32; 32],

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
            vu0_ctrl: [0; 32],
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
            let link = matches!(rt, 0x10 | 0x11 | 0x13 | 0x1F);
            let likely = matches!(rt, 0x02 | 0x03 | 0x12 | 0x13 | 0x1F);
            let cond = match rt {
                0x00 | 0x10 => (self.gpr[rs] as i64) < 0,
                0x01 | 0x11 | 0x1F => (self.gpr[rs] as i64) >= 0,
                0x02 | 0x12 | 0x13 => (self.gpr[rs] as i64) < 0,
                0x03 => (self.gpr[rs] as i64) >= 0,
                _ => {
                    warn!("Unknown REGIMM rt=0x{:X} at PC=0x{:08X}", rt, self.pc);
                    false
                }
            };
            if cond {
                if link {
                    self.gpr[31] = (self.pc as u64).wrapping_add(8);
                }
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
        0x04 => {
            if self.gpr[rs] == self.gpr[rt] {
                let t = (self.pc as i32 + 4 + (simm as i32) * 4) as u32;
                self.set_branch(t);
            }
        }
        0x05 => {
            if self.gpr[rs] != self.gpr[rt] {
                let t = (self.pc as i32 + 4 + (simm as i32) * 4) as u32;
                self.set_branch(t);
            }
        }
        0x06 => {
            if (self.gpr[rs] as i64) <= 0 {
                let t = (self.pc as i32 + 4 + (simm as i32) * 4) as u32;
                self.set_branch(t);
            }
        }
        0x07 => {
            if (self.gpr[rs] as i64) > 0 {
                let t = (self.pc as i32 + 4 + (simm as i32) * 4) as u32;
                self.set_branch(t);
            }
        }
        0x14 => {
            if self.gpr[rs] == self.gpr[rt] {
                let t = (self.pc as i32 + 4 + (simm as i32) * 4) as u32;
                self.set_branch(t);
            } else {
                self.skip_delay_slot = true;
            }
        }
        0x15 => {
            if self.gpr[rs] != self.gpr[rt] {
                let t = (self.pc as i32 + 4 + (simm as i32) * 4) as u32;
                self.set_branch(t);
            } else {
                self.skip_delay_slot = true;
            }
        }
        0x16 => {
            if (self.gpr[rs] as i64) <= 0 {
                let t = (self.pc as i32 + 4 + (simm as i32) * 4) as u32;
                self.set_branch(t);
            } else {
                self.skip_delay_slot = true;
            }
        }
        0x17 => {
            if (self.gpr[rs] as i64) > 0 {
                let t = (self.pc as i32 + 4 + (simm as i32) * 4) as u32;
                self.set_branch(t);
            } else {
                self.skip_delay_slot = true;
            }
        }
        0x09 => self.gpr[rt] = (self.gpr[rs] as i32).wrapping_add(simm as i32) as i64 as u64,
        0x0A => self.gpr[rt] = if (self.gpr[rs] as i64) < simm { 1 } else { 0 },
        0x0B => self.gpr[rt] = if (self.gpr[rs] as u64) < (simm as u64) { 1 } else { 0 },
        0x0C => self.gpr[rt] = (self.gpr[rs] as u32 & imm as u32) as i32 as i64 as u64,
        0x0D => self.gpr[rt] = (self.gpr[rs] as u32 | imm as u32) as i32 as i64 as u64,
        0x0E => self.gpr[rt] = (self.gpr[rs] as u32 ^ imm as u32) as i32 as i64 as u64,
        0x0F => self.gpr[rt] = ((imm as u32) << 16) as i32 as i64 as u64,
        0x10 => self.execute_cop0(rs, rt, rd, funct),
        0x11 => self.execute_cop1(rs, rt, rd, sa, funct),
        0x12 => self.execute_cop2(rs, rt, rd, sa, funct, instr),
        0x1A => {
            let a = self.gpr[rs].wrapping_add(simm as u64) as u32;
            let shift = ((a & 7) * 8) as u32;
            let word = mem.read32(a & !7);
            let val = if shift == 0 {
                (word as u64) | (self.gpr[rt] & 0xFFFF_FFFF_0000_0000)
            } else {
                let mask = (1u64 << (64 - shift)) - 1;
                ((word as u64) << shift) | (self.gpr[rt] & mask)
            };
            self.gpr[rt] = val;
        }
        0x1B => {
            let a = self.gpr[rs].wrapping_add(simm as u64) as u32;
            let shift = ((a & 7) * 8) as u32;
            let word = mem.read32(a & !7);
            let val = if shift == 0 {
                ((word as u64) << 32) | (self.gpr[rt] & 0xFFFF_FFFF)
            } else {
                let mask = (1u64 << shift) - 1;
                ((word as u64) >> (32 - shift)) | (self.gpr[rt] & !mask)
            };
            self.gpr[rt] = val;
        }
        0x1C..=0x1F => self.execute_mmi(op, rs, rt, rd, sa, funct, instr),
        0x2F => {
            debug!("CACHE at PC=0x{:08X} instr=0x{:08X}", self.pc, instr);
        }
        0x3C..=0x3E => self.execute_q(op, rs, rt, rd, sa, funct, instr),
        0x3F => {
            let a = self.gpr[rs].wrapping_add(simm as u64) as u32;
            let val = self.gpr[rt];
            mem.write32(a, val as u32);
            mem.write32(a.wrapping_add(4), (val >> 32) as u32);
        }
        0x20 => {
            let a = self.gpr[rs].wrapping_add(simm as u64) as u32;
            self.gpr[rt] = mem.read8(a) as i8 as i64 as u64;
        }
        0x21 => {
            let a = self.gpr[rs].wrapping_add(simm as u64) as u32;
            self.gpr[rt] = mem.read16(a) as i16 as i64 as u64;
        }
        0x22 => {
            let a = self.gpr[rs].wrapping_add(simm as u64) as u32;
            let shift = ((a & 3) * 8) as u32;
            let word = mem.read32(a & !3) as u64;
            let val = if shift == 0 {
                word | (self.gpr[rt] & 0xFFFF_FFFF_0000_0000)
            } else {
                let mask = (1u64 << (32 - shift)) - 1;
                (word << shift) | (self.gpr[rt] & mask)
            };
            self.gpr[rt] = val as u32 as i32 as i64 as u64;
        }
        0x23 => {
            let a = self.gpr[rs].wrapping_add(simm as u64) as u32;
            self.gpr[rt] = mem.read32(a) as i32 as i64 as u64;
        }
        0x24 => {
            let a = self.gpr[rs].wrapping_add(simm as u64) as u32;
            self.gpr[rt] = mem.read8(a) as u64;
        }
        0x25 => {
            let a = self.gpr[rs].wrapping_add(simm as u64) as u32;
            self.gpr[rt] = mem.read16(a) as u64;
        }
        0x26 => {
            let a = self.gpr[rs].wrapping_add(simm as u64) as u32;
            let shift = ((a & 3) * 8) as u32;
            let word = mem.read32(a & !3) as u64;
            let val = if shift == 0 {
                (word << 32) | (self.gpr[rt] & 0xFFFF_FFFF)
            } else {
                let mask = (1u64 << shift) - 1;
                (word >> (32 - shift)) | (self.gpr[rt] & !mask)
            };
            self.gpr[rt] = val as u32 as i32 as i64 as u64;
        }
        0x27 => {
            let a = self.gpr[rs].wrapping_add(simm as u64) as u32;
            self.gpr[rt] = mem.read32(a) as u64;
        }
        0x28 => {
            let a = self.gpr[rs].wrapping_add(simm as u64) as u32;
            mem.write8(a, self.gpr[rt] as u8);
        }
        0x29 => {
            let a = self.gpr[rs].wrapping_add(simm as u64) as u32;
            mem.write16(a, self.gpr[rt] as u16);
        }
        0x2A => {
            let a = self.gpr[rs].wrapping_add(simm as u64) as u32;
            let shift = ((a & 3) * 8) as u32;
            let word = mem.read32(a & !3) as u64;
            let val = if shift == 0 {
                self.gpr[rt] as u32 as u64
            } else {
                let mask = (1u64 << (32 - shift)) - 1;
                (word & !mask) | ((self.gpr[rt] & mask) << shift)
            };
            mem.write32(a & !3, val as u32);
        }
        0x2B => {
            let a = self.gpr[rs].wrapping_add(simm as u64) as u32;
            mem.write32(a, self.gpr[rt] as u32);
        }
        0x2C => {
            let a = self.gpr[rs].wrapping_add(simm as u64) as u32;
            let shift = ((a & 7) * 8) as u32;
            let lo = mem.read32(a & !7) as u64;
            let hi = mem.read32((a & !7).wrapping_add(4)) as u64;
            let dword = lo | (hi << 32);
            let val = if shift == 0 {
                self.gpr[rt]
            } else {
                let mask = (1u64 << (64 - shift)) - 1;
                (dword & !mask) | ((self.gpr[rt] & mask) << shift)
            };
            mem.write32(a & !7, val as u32);
            mem.write32((a & !7).wrapping_add(4), (val >> 32) as u32);
        }
        0x2D => {
            let a = self.gpr[rs].wrapping_add(simm as u64) as u32;
            let shift = ((a & 7) * 8) as u32;
            let lo = mem.read32(a & !7) as u64;
            let hi = mem.read32((a & !7).wrapping_add(4)) as u64;
            let dword = lo | (hi << 32);
            let val = if shift == 0 {
                self.gpr[rt]
            } else {
                let mask = (1u64 << (64 - shift)) - 1;
                (dword & mask) | ((self.gpr[rt] & !mask) >> (64 - shift))
            };
            mem.write32(a & !7, val as u32);
            mem.write32((a & !7).wrapping_add(4), (val >> 32) as u32);
        }
        0x2E => {
            let a = self.gpr[rs].wrapping_add(simm as u64) as u32;
            let shift = ((a & 3) * 8) as u32;
            let word = mem.read32(a & !3) as u64;
            let val = if shift == 0 {
                self.gpr[rt] as u32 as u64
            } else {
                let mask = (1u64 << shift) - 1;
                (word & !mask) | ((self.gpr[rt] & mask) >> (32 - shift))
            };
            mem.write32(a & !3, val as u32);
        }
        0x31 => {
            let a = self.gpr[rs].wrapping_add(simm as u64) as u32;
            self.fpr[rt] = mem.read32(a);
        }
        0x37 => {
            let a = self.gpr[rs].wrapping_add(simm as u64) as u32;
            let lo = mem.read32(a) as u64;
            let hi = mem.read32(a.wrapping_add(4)) as u64;
            self.gpr[rt] = lo | (hi << 32);
        }
        0x39 => {
            let a = self.gpr[rs].wrapping_add(simm as u64) as u32;
            mem.write32(a, self.fpr[rt]);
        }
        _ => {
            warn!("Unhandled opcode 0x{:02X} at PC=0x{:08X} instr=0x{:08X}", op, self.pc, instr);
            self.raise_exception(EXC_RI, None);
        }
    }
}
fn execute_cop0(&mut self, rs: usize, rt: usize, rd: usize, funct: u32) {
    match rs {
        0x00 => self.gpr[rt] = (self.cop0[rd] as i32 as i64) as u64,
        0x04 => self.cop0[rd] = self.gpr[rt] as u32,
        0x10 => match funct {
            0x18 => {
                let erl = (self.cop0[12] >> 2) & 1;
                self.cop0[12] &= !(1 << 1);
                let new_pc = if erl != 0 { 0x8000_0000 } else { self.cop0[14] };
                self.pc = new_pc;
                self.next_pc = new_pc.wrapping_add(4);
            }
            0x01 => debug!("TLBR at PC=0x{:08X} (stub)", self.pc),
            0x02 => debug!("TLBWI at PC=0x{:08X} (stub)", self.pc),
            0x06 => debug!("TLBWR at PC=0x{:08X} (stub)", self.pc),
            0x08 => debug!("TLBP at PC=0x{:08X} (stub)", self.pc),
            0x20 => debug!("WAIT at PC=0x{:08X} (stub)", self.pc),
            0x38 => self.cop0[12] &= !1,
            0x39 => self.cop0[12] |= 1,
            _ => warn!("Unhandled COP0 CO funct=0x{:02X} at PC=0x{:08X}", funct, self.pc),
        },
        _ => warn!("Unhandled COP0 rs=0x{:X} at PC=0x{:08X}", rs, self.pc),
    }
}

fn execute_cop1(&mut self, rs: usize, rt: usize, rd: usize, sa: u32, funct: u32) {
    match rs {
        0x00 => self.gpr[rt] = (self.fpr[rd] as i32 as i64) as u64,
        0x02 => {
            if rd == 31 {
                self.gpr[rt] = (self.fcr31 as i32 as i64) as u64;
            } else if rd == 0 {
                self.gpr[rt] = 0x0000_2E20;
            } else {
                self.gpr[rt] = 0;
            }
        }
        0x04 => self.fpr[rt] = self.gpr[rd] as u32,
        0x06 => {
            if rd == 31 {
                self.fcr31 = self.gpr[rt] as u32;
            }
        }
        0x10 => match funct {
            0x00 => {
                let a = f32::from_bits(self.fpr[rd]);
                let b = f32::from_bits(self.fpr[rt]);
                self.fpr[sa as usize] = (a + b).to_bits();
            }
            0x01 => {
                let a = f32::from_bits(self.fpr[rd]);
                let b = f32::from_bits(self.fpr[rt]);
                self.fpr[sa as usize] = (a - b).to_bits();
            }
            0x02 => {
                let a = f32::from_bits(self.fpr[rd]);
                let b = f32::from_bits(self.fpr[rt]);
                self.fpr[sa as usize] = (a * b).to_bits();
            }
            0x03 => {
                let a = f32::from_bits(self.fpr[rd]);
                let b = f32::from_bits(self.fpr[rt]);
                self.fpr[sa as usize] = (a / b).to_bits();
            }
            0x04 => {
                let a = f32::from_bits(self.fpr[rd]);
                self.fpr[sa as usize] = a.sqrt().to_bits();
            }
            0x05 => {
                let a = f32::from_bits(self.fpr[rd]);
                self.fpr[sa as usize] = a.abs().to_bits();
            }
            0x06 => self.fpr[sa as usize] = self.fpr[rd],
            0x07 => {
                let a = f32::from_bits(self.fpr[rd]);
                self.fpr[sa as usize] = (-a).to_bits();
            }
            0x0D => {
                let v = self.fpr[rd] as i32;
                self.fpr[sa as usize] = (v as f32).to_bits();
            }
            0x18 => {
                let v = self.fpr[rd] as i32 as f32;
                self.fpr[sa as usize] = v.to_bits();
            }
            0x24 => {
                let a = f32::from_bits(self.fpr[rd]);
                self.fpr[sa as usize] = (a.round() as i32) as u32;
            }
            0x20 => self.fpr[sa as usize] = self.fpr[rd],
            0x30..=0x3F => {
                let a = f32::from_bits(self.fpr[rd]);
                let b = f32::from_bits(self.fpr[rt]);
                let ordered_eq = a == b;
                let ordered_lt = a < b;
                let ordered_le = a <= b;
                let unordered = a.is_nan() || b.is_nan();
                let cond = match funct & 0xF {
                    0x0 => false,
                    0x1 => unordered,
                    0x2 => ordered_eq,
                    0x3 => unordered || ordered_eq,
                    0x4 => ordered_lt,
                    0x5 => unordered || ordered_lt,
                    0x6 => ordered_le,
                    0x7 => unordered || ordered_le,
                    _ => false,
                };
                if cond {
                    self.fcr31 |= 1 << 23;
                } else {
                    self.fcr31 &= !(1 << 23);
                }
            }
            _ => warn!("Unhandled COP1 funct 0x{:02X} at PC=0x{:08X}", funct, self.pc),
        },
        _ => warn!("Unhandled COP1 rs=0x{:X} at PC=0x{:08X}", rs, self.pc),
    }
}

fn execute_cop2(&mut self, rs: usize, rt: usize, _rd: usize, _sa: u32, _funct: u32, instr: u32) {
    let rd = ((instr >> 11) & 0x1F) as usize;
    match rs {
        0x00 => {
            let v = self.vu0[rd & 0x1F];
            self.gpr[rt] = (v[0] as i32 as i64) as u64;
        }
        0x01 => {
            let v = self.vu0[rd & 0x1F];
            self.gpr[rt] = v[0];
            self.hi128[rt] = v[1];
        }
        0x02 => {
            let val = self.vu0_ctrl[rd & 0x1F];
            self.gpr[rt] = (val as i32 as i64) as u64;
        }
        0x04 => {
            let val = self.gpr[rt] as u32 as u64;
            self.vu0[rd & 0x1F][0] = val;
        }
        0x05 => {
            let val = [self.gpr[rt], self.hi128[rt]];
            self.vu0[rd & 0x1F] = val;
        }
        0x06 => {
            self.vu0_ctrl[rd & 0x1F] = self.gpr[rt] as u32;
        }
        0x10..=0x1F => {
            debug!("COP2 VU0 CO-format instr=0x{:08X} at PC=0x{:08X}", instr, self.pc);
        }
        _ => {
            warn!("Unhandled COP2 rs=0x{:X} instr=0x{:08X} at PC=0x{:08X}", rs, instr, self.pc);
            self.raise_exception(EXC_RI, None);
        }
    }
}
fn execute_q(&mut self, op: u32, rs: usize, rt: usize, rd: usize, _sa: u32, funct: u32, instr: u32) {
    match rs {
        0x1A => {
            let v = self.vu0[rd & 0x1F];
            self.gpr[rt] = v[0];
            self.hi128[rt] = v[1];
        }
        0x1D => {
            let v = [self.gpr[rt], self.hi128[rt]];
            self.vu0[rd & 0x1F] = v;
        }
        0x02 | 0x03 | 0x07 => {}
        _ => {
            if self.seen_mmi.insert(instr) {
                warn!(
                    "Q-op=0x{:02X} rs=0x{:02X} rt=0x{:02X} funct=0x{:02X} instr=0x{:08X} at PC=0x{:08X}",
                    op, rs, rt, funct, instr, self.pc
                );
            }
        }
    }
}

fn execute_special(&mut self, rs: usize, rt: usize, rd: usize, sa: u32, funct: u32) {
    match funct {
        0x00 => self.gpr[rd] = ((self.gpr[rt] as u32).wrapping_shl(sa)) as i32 as i64 as u64,
        0x02 => self.gpr[rd] = ((self.gpr[rt] as u32).wrapping_shr(sa)) as i32 as i64 as u64,
        0x03 => self.gpr[rd] = ((self.gpr[rt] as i32) >> sa) as i64 as u64,
        0x04 => {
            let sh = (self.gpr[rs] as u32) & 0x1F;
            self.gpr[rd] = ((self.gpr[rt] as u32).wrapping_shl(sh)) as i32 as i64 as u64;
        }
        0x06 => {
            let sh = (self.gpr[rs] as u32) & 0x1F;
            self.gpr[rd] = ((self.gpr[rt] as u32).wrapping_shr(sh)) as i32 as i64 as u64;
        }
        0x07 => {
            let sh = (self.gpr[rs] as u32) & 0x1F;
            self.gpr[rd] = ((self.gpr[rt] as i32) >> sh) as i64 as u64;
        }
        0x08 => {
            let target = self.gpr[rs] as u32;
            if target < 0x1000 {
                warn!(
                    "JR to low address 0x{:08X} at PC=0x{:08X} (ra=0x{:08X})",
                    target, self.pc, self.gpr[31] as u32
                );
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
        0x0A => {
            if self.gpr[rt] == 0 {
                self.gpr[rd] = self.gpr[rs];
            }
        }
        0x0B => {
            if self.gpr[rt] != 0 {
                self.gpr[rd] = self.gpr[rs];
            }
        }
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
            self.lo = (r as u32 as i32 as i64) as u64;
            self.hi = ((r >> 32) as i32 as i64) as u64;
        }
        0x19 => {
            let a = self.gpr[rs] as u32 as u64;
            let b = self.gpr[rt] as u32 as u64;
            let r = a.wrapping_mul(b);
            self.lo = (r & 0xFFFF_FFFF) as u64;
            self.hi = (r >> 32) & 0xFFFF_FFFF;
        }
        0x1A => {
            let a = self.gpr[rs] as i32;
            let b = self.gpr[rt] as i32;
            if b != 0 {
                if a == i32::MIN && b == -1 {
                    self.lo = (i32::MIN as i64) as u64;
                    self.hi = 0;
                } else {
                    self.lo = (a / b) as i64 as u64;
                    self.hi = (a % b) as i64 as u64;
                }
            }
        }
        0x1B => {
            let a = self.gpr[rs] as u32;
            let b = self.gpr[rt] as u32;
            if b != 0 {
                self.lo = (a / b) as u64;
                self.hi = (a % b) as u64;
            }
        }
        0x20 => {
            let a = self.gpr[rs] as i32;
            let b = self.gpr[rt] as i32;
            match a.checked_add(b) {
                Some(r) => self.gpr[rd] = r as i64 as u64,
                None => {
                    self.gpr[rd] = a.wrapping_add(b) as i64 as u64;
                    self.raise_exception(EXC_OV, None);
                }
            }
        }
        0x21 => self.gpr[rd] = (self.gpr[rs] as i32).wrapping_add(self.gpr[rt] as i32) as i64 as u64,
        0x22 => {
            let a = self.gpr[rs] as i32;
            let b = self.gpr[rt] as i32;
            match a.checked_sub(b) {
                Some(r) => self.gpr[rd] = r as i64 as u64,
                None => {
                    self.gpr[rd] = a.wrapping_sub(b) as i64 as u64;
                    self.raise_exception(EXC_OV, None);
                }
            }
        }
        0x23 => self.gpr[rd] = (self.gpr[rs] as i32).wrapping_sub(self.gpr[rt] as i32) as i64 as u64,
        0x24 => self.gpr[rd] = ((self.gpr[rs] as u32) & (self.gpr[rt] as u32)) as i32 as i64 as u64,
        0x25 => self.gpr[rd] = ((self.gpr[rs] as u32) | (self.gpr[rt] as u32)) as i32 as i64 as u64,
        0x26 => self.gpr[rd] = ((self.gpr[rs] as u32) ^ (self.gpr[rt] as u32)) as i32 as i64 as u64,
        0x27 => self.gpr[rd] = (!((self.gpr[rs] as u32) | (self.gpr[rt] as u32))) as i32 as i64 as u64,
        0x28 => {
            debug!("MTSAB (no-op) at PC=0x{:08X}", self.pc);
        }
        0x29 => {
            debug!("MTSAH (no-op) at PC=0x{:08X}", self.pc);
        }
        0x2A => self.gpr[rd] = if (self.gpr[rs] as i64) < (self.gpr[rt] as i64) { 1 } else { 0 },
        0x2B => self.gpr[rd] = if (self.gpr[rs] as u64) < (self.gpr[rt] as u64) { 1 } else { 0 },
        0x2C => {
            let a = self.gpr[rs] as i64;
            let b = self.gpr[rt] as i64;
            match a.checked_add(b) {
                Some(r) => self.gpr[rd] = r as u64,
                None => {
                    self.gpr[rd] = a.wrapping_add(b) as u64;
                    self.raise_exception(EXC_OV, None);
                }
            }
        }
        0x2D => self.gpr[rd] = self.gpr[rs].wrapping_add(self.gpr[rt]),
        0x2E => {
            let a = self.gpr[rs] as i64;
            let b = self.gpr[rt] as i64;
            match a.checked_sub(b) {
                Some(r) => self.gpr[rd] = r as u64,
                None => {
                    self.gpr[rd] = a.wrapping_sub(b) as u64;
                    self.raise_exception(EXC_OV, None);
                }
            }
        }
        0x2F => self.gpr[rd] = self.gpr[rs].wrapping_sub(self.gpr[rt]),
        0x38 => {
            self.gpr[rd] = self.gpr[rt].wrapping_shl(sa);
        }
        0x3A => {
            self.gpr[rd] = self.gpr[rt].wrapping_shr(sa);
        }
        0x3B => {
            self.gpr[rd] = ((self.gpr[rt] as i64) >> sa) as u64;
        }
        0x3C => {
            self.gpr[rd] = self.gpr[rt].wrapping_shl(sa + 32);
        }
        0x3E => {
            self.gpr[rd] = self.gpr[rt].wrapping_shr(sa + 32);
        }
        0x3F => {
            self.gpr[rd] = ((self.gpr[rt] as i64) >> (sa + 32)) as u64;
        }
        _ => {
            warn!("Unhandled SPECIAL funct 0x{:02X} at PC=0x{:08X}", funct, self.pc);
            self.raise_exception(EXC_RI, None);
        }
    }
}

fn execute_mmi(&mut self, op: u32, rs: usize, rt: usize, rd: usize, sa: u32, funct: u32, instr: u32) {
    let s128 = [self.gpr[rs], self.hi128[rs]];
    let t128 = [self.gpr[rt], self.hi128[rt]];

    fn words(v: [u64; 2]) -> [u32; 4] {
        [
            (v[0] & 0xFFFF_FFFF) as u32,
            (v[0] >> 32) as u32,
            (v[1] & 0xFFFF_FFFF) as u32,
            (v[1] >> 32) as u32,
        ]
    }
    fn from_words(w: [u32; 4]) -> [u64; 2] {
        [
            (w[0] as u64) | ((w[1] as u64) << 32),
            (w[2] as u64) | ((w[3] as u64) << 32),
        ]
    }
    fn halves(v: [u64; 2]) -> [u16; 8] {
        [
            (v[0] & 0xFFFF) as u16,
            (v[0] >> 16) as u16,
            (v[0] >> 32) as u16,
            (v[0] >> 48) as u16,
            (v[1] & 0xFFFF) as u16,
            (v[1] >> 16) as u16,
            (v[1] >> 32) as u16,
            (v[1] >> 48) as u16,
        ]
    }
    fn from_halves(h: [u16; 8]) -> [u64; 2] {
        [
            (h[0] as u64)
                | ((h[1] as u64) << 16)
                | ((h[2] as u64) << 32)
                | ((h[3] as u64) << 48),
            (h[4] as u64)
                | ((h[5] as u64) << 16)
                | ((h[6] as u64) << 32)
                | ((h[7] as u64) << 48),
        ]
    }
    fn bytes(v: [u64; 2]) -> [u8; 16] {
        let mut out = [0u8; 16];
        for i in 0..8 {
            out[i] = ((v[0] >> (i * 8)) & 0xFF) as u8;
            out[8 + i] = ((v[1] >> (i * 8)) & 0xFF) as u8;
        }
        out
    }
    fn from_bytes(b: [u8; 16]) -> [u64; 2] {
        let mut v = [0u64; 2];
        for i in 0..8 {
            v[0] |= (b[i] as u64) << (i * 8);
            v[1] |= (b[8 + i] as u64) << (i * 8);
        }
        v
    }

    let mut out: Option<[u64; 2]> = None;

    match op {
        0x1C => match funct {
            0x00 => {
                let a = words(s128);
                let b = words(t128);
                let mut o = [0u32; 4];
                for i in 0..4 {
                    o[i] = a[i].wrapping_add(b[i]);
                }
                out = Some(from_words(o));
            }
            0x01 => {
                let a = words(s128);
                let b = words(t128);
                let mut o = [0u32; 4];
                for i in 0..4 {
                    o[i] = a[i].wrapping_sub(b[i]);
                }
                out = Some(from_words(o));
            }
            0x02 => {
                let a = words(s128);
                let b = words(t128);
                let mut o = [0u32; 4];
                for i in 0..4 {
                    o[i] = if (a[i] as i32) > (b[i] as i32) {
                        0xFFFF_FFFF
                    } else {
                        0
                    };
                }
                out = Some(from_words(o));
            }
            0x03 => {
                let a = words(s128);
                let b = words(t128);
                let mut o = [0u32; 4];
                for i in 0..4 {
                    o[i] = if (a[i] as i32) > (b[i] as i32) {
                        a[i]
                    } else {
                        b[i]
                    };
                }
                out = Some(from_words(o));
            }
            0x04 => {
                let a = halves(s128);
                let b = halves(t128);
                let mut o = [0u16; 8];
                for i in 0..8 {
                    o[i] = a[i].wrapping_add(b[i]);
                }
                out = Some(from_halves(o));
            }
            0x05 => {
                let a = halves(s128);
                let b = halves(t128);
                let mut o = [0u16; 8];
                for i in 0..8 {
                    o[i] = a[i].wrapping_sub(b[i]);
                }
                out = Some(from_halves(o));
            }
            0x06 => {
                let a = halves(s128);
                let b = halves(t128);
                let mut o = [0u16; 8];
                for i in 0..8 {
                    o[i] = if (a[i] as i16) > (b[i] as i16) {
                        0xFFFF
                    } else {
                        0
                    };
                }
                out = Some(from_halves(o));
            }
            0x07 => {
                let a = halves(s128);
                let b = halves(t128);
                let mut o = [0u16; 8];
                for i in 0..8 {
                    o[i] = if (a[i] as i16) > (b[i] as i16) {
                        a[i]
                    } else {
                        b[i]
                    };
                }
                out = Some(from_halves(o));
            }
            0x08 => {
                let a = bytes(s128);
                let b = bytes(t128);
                let mut o = [0u8; 16];
                for i in 0..16 {
                    o[i] = a[i].wrapping_add(b[i]);
                }
                out = Some(from_bytes(o));
            }
            0x09 => {
                let a = bytes(s128);
                let b = bytes(t128);
                let mut o = [0u8; 16];
                for i in 0..16 {
                    o[i] = a[i].wrapping_sub(b[i]);
                }
                out = Some(from_bytes(o));
            }
            0x0A => {
                let a = bytes(s128);
                let b = bytes(t128);
                let mut o = [0u8; 16];
                for i in 0..16 {
                    o[i] = if (a[i] as i8) > (b[i] as i8) {
                        0xFF
                    } else {
                        0
                    };
                }
                out = Some(from_bytes(o));
            }
0x0B => {
    let a = words(s128);
    let b = words(t128);
    let mut o = [0u32; 4];
    for i in 0..4 {
        let r = (a[i] as i64) + (b[i] as i64);
        o[i] = r.clamp(i32::MIN as i64, i32::MAX as i64) as i32 as u32;
    }
    out = Some(from_words(o));
}
0x0C => {
    let a = halves(s128);
    let b = halves(t128);
    let mut o = [0u16; 8];
    for i in 0..8 {
        let r = (a[i] as i32) + (b[i] as i32);
        o[i] = r.clamp(i16::MIN as i32, i16::MAX as i32) as i16 as u16;
    }
    out = Some(from_halves(o));
}
0x0D => {
    let a = bytes(s128);
    let b = bytes(t128);
    let mut o = [0u8; 16];
    for i in 0..16 {
        o[i] = a[i].saturating_add(b[i]);
    }
    out = Some(from_bytes(o));
}
0x0E => {
    let a = halves(s128);
    let b = halves(t128);
    let mut o = [0u16; 8];
    for i in 0..8 {
        o[i] = a[i].saturating_add(b[i]);
    }
    out = Some(from_halves(o));
}
0x0F => {
    let a = words(s128);
    let b = words(t128);
    let mut o = [0u32; 4];
    for i in 0..4 {
        o[i] = a[i].saturating_add(b[i]);
    }
    out = Some(from_words(o));
}
0x10 => out = Some([s128[0] & t128[0], s128[1] & t128[1]]),
0x11 => out = Some([s128[0] | t128[0], s128[1] | t128[1]]),
0x12 => out = Some([s128[0] ^ t128[0], s128[1] ^ t128[1]]),
0x13 => out = Some([!(s128[0] | t128[0]), !(s128[1] | t128[1])]),
0x14 => {
    let a = words(s128);
    let b = words(t128);
    let mut o = [0u32; 4];
    for i in 0..4 {
        o[i] = if a[i] == b[i] { 0xFFFF_FFFF } else { 0 };
    }
    out = Some(from_words(o));
}
0x15 => {
    let a = words(s128);
    let b = words(t128);
    let mut o = [0u32; 4];
    for i in 0..4 {
        o[i] = if (a[i] as i32) < (b[i] as i32) { a[i] } else { b[i] };
    }
    out = Some(from_words(o));
}
0x16 => {
    let a = halves(s128);
    let b = halves(t128);
    let mut o = [0u16; 8];
    for i in 0..8 {
        o[i] = if a[i] == b[i] { 0xFFFF } else { 0 };
    }
    out = Some(from_halves(o));
}
0x17 => {
    let a = halves(s128);
    let b = halves(t128);
    let mut o = [0u16; 8];
    for i in 0..8 {
        o[i] = if (a[i] as i16) < (b[i] as i16) { a[i] } else { b[i] };
    }
    out = Some(from_halves(o));
}
0x18 => {
    let a = bytes(s128);
    let b = bytes(t128);
    let mut o = [0u8; 16];
    for i in 0..16 {
        o[i] = if a[i] == b[i] { 0xFF } else { 0 };
    }
    out = Some(from_bytes(o));
}
0x19 => {
    let a = words(s128);
    let b = words(t128);
    let mut o = [0u32; 4];
    for i in 0..4 {
        o[i] = a[i].saturating_add(b[i]);
    }
    out = Some(from_words(o));
}
0x1A => {
    let a = words(s128);
    let b = words(t128);
    let mut o = [0u32; 4];
    for i in 0..4 {
        o[i] = a[i].saturating_sub(b[i]);
    }
    out = Some(from_words(o));
}
0x1B => {
    let a = bytes(s128);
    let b = bytes(t128);
    let mut o = [0u8; 16];
    for i in 0..16 {
        o[i] = a[i].saturating_sub(b[i]);
    }
    out = Some(from_bytes(o));
}
0x1C => {
    let a = halves(s128);
    let b = halves(t128);
    let mut o = [0u16; 8];
    for i in 0..8 {
        o[i] = a[i].saturating_sub(b[i]);
    }
    out = Some(from_halves(o));
}
0x1D => {
    let a = words(s128);
    let b = words(t128);
    let mut o = [0u32; 4];
    for i in 0..4 {
        let r = (a[i] as i64) - (b[i] as i64);
        o[i] = r.clamp(i32::MIN as i64, i32::MAX as i64) as i32 as u32;
    }
    out = Some(from_words(o));
}
0x1E => {
    let a = halves(s128);
    let b = halves(t128);
    let mut o = [0u16; 8];
    for i in 0..8 {
        let r = (a[i] as i32) - (b[i] as i32);
        o[i] = r.clamp(i16::MIN as i32, i16::MAX as i32) as i16 as u16;
    }
    out = Some(from_halves(o));
}
0x1F => {
    let a = words(s128);
    let b = words(t128);
    out = Some(from_words([a[0], a[1], b[0], b[1]]));
}
0x20 => {
    let a = words(s128);
    let b = words(t128);
    out = Some(from_words([a[0], b[0], a[2], b[2]]));
}
0x21 => {
    let a = halves(s128);
    let b = halves(t128);
    out = Some(from_halves([a[0], a[1], a[2], a[3], b[0], b[1], b[2], b[3]]));
}
0x22 => {
    let a = halves(s128);
    let b = halves(t128);
    out = Some(from_halves([a[0], b[0], a[2], b[2], a[4], b[4], a[6], b[6]]));
}
0x23 => {
    let a = bytes(s128);
    let b = bytes(t128);
    let mut o = [0u8; 16];
    o[..8].copy_from_slice(&a[..8]);
    o[8..].copy_from_slice(&b[..8]);
    out = Some(from_bytes(o));
}
0x24 => {
    let a = bytes(s128);
    let b = bytes(t128);
    let mut o = [0u8; 16];
    for i in 0..8 {
        o[i * 2] = a[i];
        o[i * 2 + 1] = b[i];
    }
    out = Some(from_bytes(o));
}
0x25 => {
    let a = bytes(s128);
    let b = bytes(t128);
    let mut o = [0u8; 16];
    o[..8].copy_from_slice(&a[..8]);
    o[8..].copy_from_slice(&b[..8]);
    out = Some(from_bytes(o));
}
0x26 => {
    let a = halves(s128);
    let b = halves(t128);
    out = Some(from_halves([a[0], a[1], a[2], a[3], b[0], b[1], b[2], b[3]]));
}
0x27 => {
    let a = words(s128);
    let b = words(t128);
    out = Some(from_words([a[0], a[1], b[0], b[1]]));
}
0x28 => {
    let h = halves(t128);
    let sh = sa & 0x1F;
    let mut o = [0u16; 8];
    for i in 0..8 {
        o[i] = if sh >= 16 { 0 } else { h[i].wrapping_shl(sh) };
    }
    out = Some(from_halves(o));
}
0x29 => {
    let h = halves(t128);
    let sh = sa & 0x1F;
    let mut o = [0u16; 8];
    for i in 0..8 {
        o[i] = if sh >= 16 { 0 } else { h[i].wrapping_shr(sh) };
    }
    out = Some(from_halves(o));
}
0x2A => {
    let h = halves(t128);
    let sh = sa & 0x1F;
    let mut o = [0u16; 8];
    for i in 0..8 {
        o[i] = if sh >= 16 {
            if (h[i] as i16) < 0 { 0xFFFF } else { 0 }
        } else {
            ((h[i] as i16) >> sh) as u16
        };
    }
    out = Some(from_halves(o));
}
0x2B => {
    let w = words(t128);
    let sh = sa & 0x1F;
    let mut o = [0u32; 4];
    for i in 0..4 {
        o[i] = if sh >= 32 { 0 } else { w[i].wrapping_shl(sh) };
    }
    out = Some(from_words(o));
}
0x2C => {
    let w = words(t128);
    let sh = sa & 0x1F;
    let mut o = [0u32; 4];
    for i in 0..4 {
        o[i] = if sh >= 32 { 0 } else { w[i].wrapping_shr(sh) };
    }
    out = Some(from_words(o));
}
                0x2D => {
                    let w = words(t128);
                    let sh = sa & 0x1F;
                    let mut o = [0u32; 4];
                    for i in 0..4 {
                        o[i] = if sh >= 32 {
                            if (w[i] as i32) < 0 { 0xFFFF_FFFF } else { 0 }
                        } else {
                            ((w[i] as i32) >> sh) as u32
                        };
                    }
                    out = Some(from_words(o));
                }
                0x30 => {
                    let hi = self.hi;
                    let lo = self.lo;
                    let mode = sa & 0x03;
                    match mode {
                        0 => {
                            let w = [
                                (lo & 0xFFFF_FFFF) as u32,
                                (lo >> 32) as u32,
                                (hi & 0xFFFF_FFFF) as u32,
                                (hi >> 32) as u32,
                            ];
                            out = Some(from_words(w));
                        }
                        1 => {
                            let w = [
                                ((lo >> 32) & 0xFFFF_FFFF) as u32,
                                (lo & 0xFFFF_FFFF) as u32,
                                ((hi >> 32) & 0xFFFF_FFFF) as u32,
                                (hi & 0xFFFF_FFFF) as u32,
                            ];
                            out = Some(from_words(w));
                        }
                        2 => {
                            let sat = |v: u64| -> u32 {
                                let s = v as i64;
                                if s > i32::MAX as i64 {
                                    i32::MAX as u32
                                } else if s < i32::MIN as i64 {
                                    i32::MIN as u32
                                } else {
                                    s as i32 as u32
                                }
                            };
                            out = Some(from_words([sat(lo), sat(lo >> 32), sat(hi), sat(hi >> 32)]));
                        }
                        _ => {
                            let h = [
                                (lo & 0xFFFF) as u16,
                                ((lo >> 16) & 0xFFFF) as u16,
                                ((lo >> 32) & 0xFFFF) as u16,
                                ((lo >> 48) & 0xFFFF) as u16,
                                (hi & 0xFFFF) as u16,
                                ((hi >> 16) & 0xFFFF) as u16,
                                ((hi >> 32) & 0xFFFF) as u16,
                                ((hi >> 48) & 0xFFFF) as u16,
                            ];
                            out = Some(from_halves(h));
                        }
                    }
                }
                0x31 => {
                    let v = [self.gpr[rd], self.hi128[rd]];
                    let w = words(v);
                    self.lo = (w[0] as u64) | ((w[1] as u64) << 32);
                    self.hi = (w[2] as u64) | ((w[3] as u64) << 32);
                }
                0x34 => {
                    let h = halves(t128);
                    let sh = sa & 0x1F;
                    let mut o = [0u16; 8];
                    for i in 0..8 {
                        o[i] = if sh >= 16 { 0 } else { h[i].wrapping_shl(sh) };
                    }
                    out = Some(from_halves(o));
                }
                0x36 => {
                    let h = halves(t128);
                    let sh = sa & 0x1F;
                    let mut o = [0u16; 8];
                    for i in 0..8 {
                        o[i] = if sh >= 16 { 0 } else { h[i].wrapping_shr(sh) };
                    }
                    out = Some(from_halves(o));
                }
                0x37 => {
                    let h = halves(t128);
                    let sh = sa & 0x1F;
                    let mut o = [0u16; 8];
                    for i in 0..8 {
                        o[i] = if sh >= 16 {
                            if (h[i] as i16) < 0 { 0xFFFF } else { 0 }
                        } else {
                            ((h[i] as i16) >> sh) as u16
                        };
                    }
                    out = Some(from_halves(o));
                }
                0x3C => {
                    let w = words(t128);
                    let sh = sa & 0x1F;
                    let mut o = [0u32; 4];
                    for i in 0..4 {
                        o[i] = if sh >= 32 { 0 } else { w[i].wrapping_shl(sh) };
                    }
                    out = Some(from_words(o));
                }
                0x3E => {
                    let w = words(t128);
                    let sh = sa & 0x1F;
                    let mut o = [0u32; 4];
                    for i in 0..4 {
                        o[i] = if sh >= 32 { 0 } else { w[i].wrapping_shr(sh) };
                    }
                    out = Some(from_words(o));
                }
                0x3F => {
                    let w = words(t128);
                    let sh = sa & 0x1F;
                    let mut o = [0u32; 4];
                    for i in 0..4 {
                        o[i] = if sh >= 32 {
                            if (w[i] as i32) < 0 { 0xFFFF_FFFF } else { 0 }
                        } else {
                            ((w[i] as i32) >> sh) as u32
                        };
                    }
                    out = Some(from_words(o));
                }
                _ => {
                    if self.seen_mmi.insert(instr) {
                        warn!(
                            "MMI op=0x1C funct=0x{:02X} instr=0x{:08X} at PC=0x{:08X}",
                            funct, instr, self.pc
                        );
                    }
                }
            },
            0x1D => match funct {
                0x00 => {
                    let w = words(t128);
                    let mut o = [0u32; 4];
                    for i in 0..4 {
                        o[i] = (w[i] as i32).wrapping_abs() as u32;
                    }
                    out = Some(from_words(o));
                }
                0x01 => {
                    let h = halves(t128);
                    let mut o = [0u16; 8];
                    for i in 0..8 {
                        o[i] = (h[i] as i16).wrapping_abs() as u16;
                    }
                    out = Some(from_halves(o));
                }
                0x1E => {
                    self.gpr[rd] = self.gpr[rt];
                    self.hi128[rd] = self.gpr[rs];
                    return;
                }
                0x1F => {
                    self.gpr[rd] = self.hi128[rs];
                    self.hi128[rd] = self.hi128[rt];
                    return;
                }
                _ => {
                    if self.seen_mmi.insert(instr) {
                        warn!(
                            "MMI op=0x1D funct=0x{:02X} instr=0x{:08X} at PC=0x{:08X}",
                            funct, instr, self.pc
                        );
                    }
                }
            },
            0x1E => match funct {
                0x00 | 0x10 | 0x20 | 0x30 => {
                    debug!("MMI2 funct 0x{:02X} (no-op) instr=0x{:08X} at PC=0x{:08X}", funct, instr, self.pc);
                }
                0x1E => {
                    self.gpr[rd] = self.gpr[rt];
                    self.hi128[rd] = self.gpr[rs];
                    return;
                }
                0x1F => {
                    self.gpr[rd] = self.hi128[rs];
                    self.hi128[rd] = self.hi128[rt];
                    return;
                }
                _ => {
                    if self.seen_mmi.insert(instr) {
                        warn!(
                            "MMI op=0x1E funct=0x{:02X} instr=0x{:08X} at PC=0x{:08X}",
                            funct, instr, self.pc
                        );
                    }
                }
            },
            0x1F => match funct {
                0x00 | 0x10 | 0x20 | 0x30 => {
                    debug!("MMI3 funct 0x{:02X} (no-op) instr=0x{:08X} at PC=0x{:08X}", funct, instr, self.pc);
                }
                0x1E => {
                    self.gpr[rd] = self.gpr[rt];
                    self.hi128[rd] = self.gpr[rs];
                    return;
                }
                0x1F => {
                    self.gpr[rd] = self.hi128[rs];
                    self.hi128[rd] = self.hi128[rt];
                    return;
                }
                _ => {
                    if self.seen_mmi.insert(instr) {
                        warn!(
                            "MMI op=0x1F funct=0x{:02X} instr=0x{:08X} at PC=0x{:08X}",
                            funct, instr, self.pc
                        );
                    }
                }
            },
            _ => {
                if self.seen_mmi.insert(instr) {
                    warn!(
                        "MMI op=0x{:02X} funct=0x{:02X} instr=0x{:08X} at PC=0x{:08X}",
                        op, funct, instr, self.pc
                    );
                }
            }
        }

        if let Some(v) = out {
            self.gpr[rd] = v[0];
            self.hi128[rd] = v[1];
        }
    }
}
