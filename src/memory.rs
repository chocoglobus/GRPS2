//! Карта памяти PS2 (упрощённая) + INTC + DMAC (+ DMACext) + SIF + IOP RAM.

use log::debug;
use std::collections::HashMap;

pub const RDRAM_SIZE: usize = 32 * 1024 * 1024;
pub const SCRATCHPAD_SIZE: usize = 16 * 1024;
pub const BIOS_SIZE: usize = 4 * 1024 * 1024;
pub const IOP_RAM_SIZE: usize = 2 * 1024 * 1024;

pub const RDRAM_BASE: u32 = 0x0000_0000;
pub const SCRATCHPAD_BASE: u32 = 0x7000_0000;
pub const BIOS_BASE: u32 = 0x1FC0_0000;
pub const IO_BASE: u32 = 0x1000_0000;

// INTC
pub const INTC_STAT_ADDR: u32 = 0x1000_F000;
pub const INTC_MASK_ADDR: u32 = 0x1000_F010;

// DMAC
pub const DMAC_CTRL_ADDR: u32 = 0x1000_E000;
pub const DMAC_STAT_ADDR: u32 = 0x1000_E010;

// DMACext
pub const DMACEXT_BASE: u32 = 0x1000_F500;
pub const DMACEXT_LEN: usize = 0x20;

// SIF
pub const SIF_MAINADDR: u32 = 0x1000_F200;
pub const SIF_SUBADDR:  u32 = 0x1000_F210;
pub const SIF_MSFLAG:   u32 = 0x1000_F220;
pub const SIF_SMFLAG:   u32 = 0x1000_F230;

pub struct Memory {
    pub rdram: Vec<u8>,
    pub scratchpad: Vec<u8>,
    pub bios: Vec<u8>,
    pub iop_ram: Vec<u8>,
    pub io: HashMap<u32, u8>,

    // INTC
    pub intc_stat: u32,
    pub intc_mask: u32,

    // DMAC
    pub dmac_ctrl: u32,
    pub dmac_stat: u32,

    // DMACext
    pub dmac_ext: [u32; DMACEXT_LEN / 4],

    // SIF
    pub sif_mainaddr: u32,
    pub sif_subaddr: u32,
    pub sif_msflag: u32,
    pub sif_smflag: u32,
}

impl Memory {
    pub fn new() -> Self {
        Self {
            rdram: vec![0u8; RDRAM_SIZE],
            scratchpad: vec![0u8; SCRATCHPAD_SIZE],
            bios: vec![0u8; BIOS_SIZE],
            iop_ram: vec![0u8; IOP_RAM_SIZE],
            io: HashMap::new(),
            intc_stat: 0,
            intc_mask: 0,
            dmac_ctrl: 0,
            dmac_stat: 0,
            dmac_ext: [0; DMACEXT_LEN / 4],
            sif_mainaddr: 0,
            sif_subaddr: 0,
            sif_msflag: 0,
            sif_smflag: 0,
        }
    }

    pub fn load_bios(&mut self, path: &str) -> std::io::Result<()> {
        let data = std::fs::read(path)?;
        let len = data.len().min(BIOS_SIZE);
        self.bios[..len].copy_from_slice(&data[..len]);
        debug!("BIOS loaded: {} bytes from {}", len, path);
        Ok(())
    }

    // ----- EE memory -----
    fn translate(addr: u32) -> u32 {
        if addr >= 0x8000_0000 && addr < 0xC000_0000 {
            addr & 0x1FFF_FFFF
        } else {
            addr
        }
    }

    fn read_u32_bytes(reg: u32, base: u32, p: u32) -> u8 {
        let shift = (p - base) * 8;
        ((reg >> shift) & 0xFF) as u8
    }

    pub fn read8(&self, addr: u32) -> u8 {
        let p = Self::translate(addr);
        if p < RDRAM_SIZE as u32 {
            return self.rdram[p as usize];
        }
        if (SCRATCHPAD_BASE..SCRATCHPAD_BASE + SCRATCHPAD_SIZE as u32).contains(&p) {
            return self.scratchpad[(p - SCRATCHPAD_BASE) as usize];
        }
        if (BIOS_BASE..BIOS_BASE + BIOS_SIZE as u32).contains(&p) {
            return self.bios[(p - BIOS_BASE) as usize];
        }
        if (INTC_STAT_ADDR..INTC_STAT_ADDR + 4).contains(&p) {
            return Self::read_u32_bytes(self.intc_stat, INTC_STAT_ADDR, p);
        }
        if (INTC_MASK_ADDR..INTC_MASK_ADDR + 4).contains(&p) {
            return Self::read_u32_bytes(self.intc_mask, INTC_MASK_ADDR, p);
        }
        if (DMAC_CTRL_ADDR..DMAC_CTRL_ADDR + 4).contains(&p) {
            return Self::read_u32_bytes(self.dmac_ctrl, DMAC_CTRL_ADDR, p);
        }
        if (DMAC_STAT_ADDR..DMAC_STAT_ADDR + 4).contains(&p) {
            return Self::read_u32_bytes(self.dmac_stat, DMAC_STAT_ADDR, p);
        }
        if (DMACEXT_BASE..DMACEXT_BASE + DMACEXT_LEN as u32).contains(&p) {
            let idx = ((p - DMACEXT_BASE) / 4) as usize;
            let off = (p - DMACEXT_BASE) % 4;
            return ((self.dmac_ext[idx] >> (off * 8)) & 0xFF) as u8;
        }
        if (SIF_MAINADDR..SIF_MAINADDR + 4).contains(&p) {
            return Self::read_u32_bytes(self.sif_mainaddr, SIF_MAINADDR, p);
        }
        if (SIF_SUBADDR..SIF_SUBADDR + 4).contains(&p) {
            return Self::read_u32_bytes(self.sif_subaddr, SIF_SUBADDR, p);
        }
        if (SIF_MSFLAG..SIF_MSFLAG + 4).contains(&p) {
            return Self::read_u32_bytes(self.sif_msflag, SIF_MSFLAG, p);
        }
        if (SIF_SMFLAG..SIF_SMFLAG + 4).contains(&p) {
            return Self::read_u32_bytes(self.sif_smflag, SIF_SMFLAG, p);
        }
        *self.io.get(&p).unwrap_or(&0)
    }

    pub fn write8(&mut self, addr: u32, val: u8) {
        let p = Self::translate(addr);
        if p < RDRAM_SIZE as u32 {
            self.rdram[p as usize] = val;
            return;
        }
        if (SCRATCHPAD_BASE..SCRATCHPAD_BASE + SCRATCHPAD_SIZE as u32).contains(&p) {
            self.scratchpad[(p - SCRATCHPAD_BASE) as usize] = val;
            return;
        }
        if (INTC_STAT_ADDR..INTC_STAT_ADDR + 4).contains(&p) {
            let shift = (p - INTC_STAT_ADDR) * 8;
            self.intc_stat = (self.intc_stat & !(0xFF << shift)) | ((val as u32) << shift);
            return;
        }
        if (INTC_MASK_ADDR..INTC_MASK_ADDR + 4).contains(&p) {
            let shift = (p - INTC_MASK_ADDR) * 8;
            self.intc_mask = (self.intc_mask & !(0xFF << shift)) | ((val as u32) << shift);
            return;
        }
        if (DMAC_CTRL_ADDR..DMAC_CTRL_ADDR + 4).contains(&p) {
            let shift = (p - DMAC_CTRL_ADDR) * 8;
            self.dmac_ctrl = (self.dmac_ctrl & !(0xFF << shift)) | ((val as u32) << shift);
            return;
        }
        if (DMAC_STAT_ADDR..DMAC_STAT_ADDR + 4).contains(&p) {
            let shift = (p - DMAC_STAT_ADDR) * 8;
            let mask = 0xFFu32 << shift;
            self.dmac_stat = (self.dmac_stat & !mask) | ((val as u32) << shift);
            if shift < 16 && val != 0 {
                let ack = (val as u16) << shift;
                self.dmac_stat &= !(ack as u32);
            }
            return;
        }
        if (DMACEXT_BASE..DMACEXT_BASE + DMACEXT_LEN as u32).contains(&p) {
            let idx = ((p - DMACEXT_BASE) / 4) as usize;
            let off = (p - DMACEXT_BASE) % 4;
            let shift = off * 8;
            let mask = 0xFFu32 << shift;
            self.dmac_ext[idx] = (self.dmac_ext[idx] & !mask) | ((val as u32) << shift);
            return;
        }
        if (SIF_MAINADDR..SIF_MAINADDR + 4).contains(&p) {
            let shift = (p - SIF_MAINADDR) * 8;
            self.sif_mainaddr = (self.sif_mainaddr & !(0xFF << shift)) | ((val as u32) << shift);
            return;
        }
        if (SIF_SUBADDR..SIF_SUBADDR + 4).contains(&p) {
            let shift = (p - SIF_SUBADDR) * 8;
            self.sif_subaddr = (self.sif_subaddr & !(0xFF << shift)) | ((val as u32) << shift);
            return;
        }
        if (SIF_MSFLAG..SIF_MSFLAG + 4).contains(&p) {
            let shift = (p - SIF_MSFLAG) * 8;
            self.sif_msflag = (self.sif_msflag & !(0xFF << shift)) | ((val as u32) << shift);
            if (self.sif_msflag & 0x1) != 0 {
                self.sif_smflag |= 0x2 | 0x4;
            }
            return;
        }
        if (SIF_SMFLAG..SIF_SMFLAG + 4).contains(&p) {
            let shift = (p - SIF_SMFLAG) * 8;
            self.sif_smflag = (self.sif_smflag & !(0xFF << shift)) | ((val as u32) << shift);
            return;
        }
        self.io.insert(p, val);
    }

    pub fn read16(&self, addr: u32) -> u16 {
        (self.read8(addr) as u16) | ((self.read8(addr + 1) as u16) << 8)
    }

    pub fn read32(&self, addr: u32) -> u32 {
        (self.read8(addr) as u32)
            | ((self.read8(addr + 1) as u32) << 8)
            | ((self.read8(addr + 2) as u32) << 16)
            | ((self.read8(addr + 3) as u32) << 24)
    }

    pub fn write16(&mut self, addr: u32, val: u16) {
        self.write8(addr, val as u8);
        self.write8(addr + 1, (val >> 8) as u8);
    }

    pub fn write32(&mut self, addr: u32, val: u32) {
        self.write8(addr, val as u8);
        self.write8(addr + 1, (val >> 8) as u8);
        self.write8(addr + 2, (val >> 16) as u8);
        self.write8(addr + 3, (val >> 24) as u8);
    }

    pub fn intc_pending(&self) -> bool {
        (self.intc_stat & self.intc_mask) != 0
    }

    pub fn dmac_pending(&self) -> bool {
        let status = self.dmac_stat & 0xFFFF;
        let mask = self.dmac_stat >> 16;
        (status & mask) != 0 && (self.dmac_ctrl & 1) != 0
    }

    // ----- IOP memory -----
    fn iop_translate(addr: u32) -> u32 {
        if addr >= 0x8000_0000 && addr < 0xC000_0000 {
            addr & 0x1FFF_FFFF
        } else {
            addr
        }
    }

    pub fn iop_read8(&self, addr: u32) -> u8 {
        let p = Self::iop_translate(addr);
        if p < IOP_RAM_SIZE as u32 {
            return self.iop_ram[p as usize];
        }
        *self.io.get(&p).unwrap_or(&0)
    }

    pub fn iop_write8(&mut self, addr: u32, val: u8) {
        let p = Self::iop_translate(addr);
        if p < IOP_RAM_SIZE as u32 {
            self.iop_ram[p as usize] = val;
            return;
        }
        self.io.insert(p, val);
    }

    pub fn iop_read16(&self, addr: u32) -> u16 {
        (self.iop_read8(addr) as u16) | ((self.iop_read8(addr + 1) as u16) << 8)
    }

    pub fn iop_read32(&self, addr: u32) -> u32 {
        (self.iop_read8(addr) as u32)
            | ((self.iop_read8(addr + 1) as u32) << 8)
            | ((self.iop_read8(addr + 2) as u32) << 16)
            | ((self.iop_read8(addr + 3) as u32) << 24)
    }

    pub fn iop_write16(&mut self, addr: u32, val: u16) {
        self.iop_write8(addr, val as u8);
        self.iop_write8(addr + 1, (val >> 8) as u8);
    }

    pub fn iop_write32(&mut self, addr: u32, val: u32) {
        self.iop_write8(addr, val as u8);
        self.iop_write8(addr + 1, (val >> 8) as u8);
        self.iop_write8(addr + 2, (val >> 16) as u8);
        self.iop_write8(addr + 3, (val >> 24) as u8);
    }
}

