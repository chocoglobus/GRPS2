//! Карта памяти PS2 + INTC + DMAC + DMACext + SIF + IOP RAM + Timer0..3 + SIO + SBUS/VU-заглушки.

use log::{debug, warn};
use std::collections::HashMap;

pub const RDRAM_SIZE: usize = 32 * 1024 * 1024;
pub const SCRATCHPAD_SIZE: usize = 16 * 1024;
pub const BIOS_SIZE: usize = 4 * 1024 * 1024;
pub const IOP_RAM_SIZE: usize = 2 * 1024 * 1024;

pub const RDRAM_BASE: u32 = 0x0000_0000;
pub const SCRATCHPAD_BASE: u32 = 0x7000_0000;
pub const BIOS_BASE: u32 = 0x1FC0_0000;
pub const IO_BASE: u32 = 0x1000_0000;

pub const INTC_STAT_ADDR: u32 = 0x1000_F000;
pub const INTC_MASK_ADDR: u32 = 0x1000_F010;

pub const DMAC_BASE: u32 = 0x1000_8000;
pub const DMAC_CHANNEL_STRIDE: u32 = 0x10;
pub const DMAC_NUM_CHANNELS: usize = 10;
pub const DMAC_CTRL_ADDR: u32 = 0x1000_E000;
pub const DMAC_STAT_ADDR: u32 = 0x1000_E010;
pub const DMAC_PCR_ADDR: u32 = 0x1000_E020;
pub const DMAC_SQWC_ADDR: u32 = 0x1000_E030;
pub const DMAC_RBSR_ADDR: u32 = 0x1000_E040;
pub const DMAC_RBOR_ADDR: u32 = 0x1000_E050;

pub const DMACEXT_BASE: u32 = 0x1000_F500;
pub const DMACEXT_ENABLER: u32 = 0x1000_F520;
pub const DMACEXT_ENABLEW: u32 = 0x1000_F590;
pub const DMACEXT_LEN: usize = 0x100;

pub const SIO_ADDR: u32 = 0x1000_F180;
pub const SIO_LCR: u32 = 0x1000_F100;
pub const SIO_LSR: u32 = 0x1000_F110;
pub const SIO_IER: u32 = 0x1000_F120;
pub const SIO_ISR: u32 = 0x1000_F130;

pub const SIF_MAINADDR: u32 = 0x1000_F200;
pub const SIF_SUBADDR: u32 = 0x1000_F210;
pub const SIF_MSFLAG: u32 = 0x1000_F220;
pub const SIF_SMFLAG: u32 = 0x1000_F230;

pub const TIMER0_COUNT: u32 = 0x1000_0000;
pub const TIMER0_MODE: u32 = 0x1000_0010;
pub const TIMER0_COMP: u32 = 0x1000_0020;
pub const TIMER0_HOLD: u32 = 0x1000_0030;

pub const TIMER1_COUNT: u32 = 0x1000_0800;
pub const TIMER1_MODE: u32 = 0x1000_0810;
pub const TIMER1_COMP: u32 = 0x1000_0820;
pub const TIMER1_HOLD: u32 = 0x1000_0830;

pub const TIMER2_COUNT: u32 = 0x1000_0900;
pub const TIMER2_MODE: u32 = 0x1000_0910;
pub const TIMER2_COMP: u32 = 0x1000_0920;
pub const TIMER2_HOLD: u32 = 0x1000_0930;

pub const TIMER3_COUNT: u32 = 0x1000_0A00;
pub const TIMER3_MODE: u32 = 0x1000_0A10;
pub const TIMER3_COMP: u32 = 0x1000_0A20;
pub const TIMER3_HOLD: u32 = 0x1000_0A30;

pub const UNK_IO_BASE: u32 = 0x1F80_1400;
pub const UNK_IO_END: u32 = 0x1F80_1500;
pub const UNK_IO_1470: u32 = 0x1F80_1470;
pub const UNK_IO_1472: u32 = 0x1F80_1472;

#[derive(Clone, Copy, Default)]
pub struct DmaChannel {
    pub chcr: u32,
    pub madr: u32,
    pub qwc: u32,
    pub tadr: u32,
}

#[derive(Clone, Copy, Default)]
pub struct Timer {
    pub count: u32,
    pub mode: u32,
    pub comp: u32,
    pub hold: u32,
}

pub struct Memory {
    pub rdram: Vec<u8>,
    pub scratchpad: Vec<u8>,
    pub bios: Vec<u8>,
    pub iop_ram: Vec<u8>,
    pub io: HashMap<u32, u8>,

    pub intc_stat: u32,
    pub intc_mask: u32,

    pub dma_channels: [DmaChannel; DMAC_NUM_CHANNELS],
    pub dmac_ctrl: u32,
    pub dmac_stat: u32,
    pub dmac_pcr: u32,
    pub dmac_sqwc: u32,
    pub dmac_rbsr: u32,
    pub dmac_rbor: u32,
    pub dmac_ext: [u32; DMACEXT_LEN / 4],

    pub sio: u32,
    pub sio_lcr: u32,
    pub sio_ier: u32,

    pub sif_mainaddr: u32,
    pub sif_subaddr: u32,
    pub sif_msflag: u32,
    pub sif_smflag: u32,

    pub timer0_count: u32,
    pub timer0_mode: u32,
    pub timer0_comp: u32,
    pub timer0_hold: u32,

    pub timer1: Timer,
    pub timer2: Timer,
    pub timer3: Timer,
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
            dma_channels: [DmaChannel::default(); DMAC_NUM_CHANNELS],
            dmac_ctrl: 0,
            dmac_stat: 0,
            dmac_pcr: 0,
            dmac_sqwc: 0,
            dmac_rbsr: 0,
            dmac_rbor: 0,
            dmac_ext: [0; DMACEXT_LEN / 4],
            sio: 0,
            sio_lcr: 0,
            sio_ier: 0,
            sif_mainaddr: 0,
            sif_subaddr: 0,
            sif_msflag: 0,
            sif_smflag: 0,
            timer0_count: 0,
            timer0_mode: 0,
            timer0_comp: 0,
            timer0_hold: 0,
            timer1: Timer::default(),
            timer2: Timer::default(),
            timer3: Timer::default(),
        }
    }

    pub fn load_bios(&mut self, path: &str) -> std::io::Result<()> {
        let data = std::fs::read(path)?;
        let len = data.len().min(BIOS_SIZE);
        self.bios[..len].copy_from_slice(&data[..len]);
        debug!("BIOS loaded: {} bytes from {}", len, path);
        Ok(())
    }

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

    fn write_u32_bytes(reg: &mut u32, base: u32, p: u32, val: u8) {
        let shift = (p - base) * 8;
        *reg = (*reg & !(0xFF << shift)) | ((val as u32) << shift);
    }

    fn log_io_read(p: u32, val: u8) {
        if (0x1000_0000..0x1000_0100).contains(&p)
            || (0x1000_E000..0x1000_F600).contains(&p)
            || (UNK_IO_BASE..UNK_IO_END).contains(&p)
            || (0x1F80_0000..0x1F80_2000).contains(&p)
        {
            debug!("IO read8  0x{:08X} -> 0x{:02X}", p, val);
        }
    }

    fn log_io_write(p: u32, val: u8) {
        if (0x1000_0000..0x1000_0100).contains(&p)
            || (0x1000_E000..0x1000_F600).contains(&p)
            || (UNK_IO_BASE..UNK_IO_END).contains(&p)
            || (0x1F80_0000..0x1F80_2000).contains(&p)
        {
            debug!("IO write8 0x{:08X} <- 0x{:02X}", p, val);
        }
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

        if (TIMER0_COUNT..TIMER0_COUNT + 4).contains(&p) {
            let v = Self::read_u32_bytes(self.timer0_count, TIMER0_COUNT, p);
            Self::log_io_read(p, v);
            return v;
        }
        if (TIMER0_MODE..TIMER0_MODE + 4).contains(&p) {
            let v = Self::read_u32_bytes(self.timer0_mode, TIMER0_MODE, p);
            Self::log_io_read(p, v);
            return v;
        }
        if (TIMER0_COMP..TIMER0_COMP + 4).contains(&p) {
            let v = Self::read_u32_bytes(self.timer0_comp, TIMER0_COMP, p);
            Self::log_io_read(p, v);
            return v;
        }
        if (TIMER0_HOLD..TIMER0_HOLD + 4).contains(&p) {
            let v = Self::read_u32_bytes(self.timer0_hold, TIMER0_HOLD, p);
            Self::log_io_read(p, v);
            return v;
        }

        if (TIMER1_COUNT..TIMER1_COUNT + 4).contains(&p) {
            let v = Self::read_u32_bytes(self.timer1.count, TIMER1_COUNT, p);
            Self::log_io_read(p, v);
            return v;
        }
        if (TIMER1_MODE..TIMER1_MODE + 4).contains(&p) {
            let v = Self::read_u32_bytes(self.timer1.mode, TIMER1_MODE, p);
            Self::log_io_read(p, v);
            return v;
        }
        if (TIMER1_COMP..TIMER1_COMP + 4).contains(&p) {
            let v = Self::read_u32_bytes(self.timer1.comp, TIMER1_COMP, p);
            Self::log_io_read(p, v);
            return v;
        }
        if (TIMER1_HOLD..TIMER1_HOLD + 4).contains(&p) {
            let v = Self::read_u32_bytes(self.timer1.hold, TIMER1_HOLD, p);
            Self::log_io_read(p, v);
            return v;
        }

        if (TIMER2_COUNT..TIMER2_COUNT + 4).contains(&p) {
            let v = Self::read_u32_bytes(self.timer2.count, TIMER2_COUNT, p);
            Self::log_io_read(p, v);
            return v;
        }
        if (TIMER2_MODE..TIMER2_MODE + 4).contains(&p) {
            let v = Self::read_u32_bytes(self.timer2.mode, TIMER2_MODE, p);
            Self::log_io_read(p, v);
            return v;
        }
        if (TIMER2_COMP..TIMER2_COMP + 4).contains(&p) {
            let v = Self::read_u32_bytes(self.timer2.comp, TIMER2_COMP, p);
            Self::log_io_read(p, v);
            return v;
        }
        if (TIMER2_HOLD..TIMER2_HOLD + 4).contains(&p) {
            let v = Self::read_u32_bytes(self.timer2.hold, TIMER2_HOLD, p);
            Self::log_io_read(p, v);
            return v;
        }

        if (TIMER3_COUNT..TIMER3_COUNT + 4).contains(&p) {
            let v = Self::read_u32_bytes(self.timer3.count, TIMER3_COUNT, p);
            Self::log_io_read(p, v);
            return v;
        }
        if (TIMER3_MODE..TIMER3_MODE + 4).contains(&p) {
            let v = Self::read_u32_bytes(self.timer3.mode, TIMER3_MODE, p);
            Self::log_io_read(p, v);
            return v;
        }
        if (TIMER3_COMP..TIMER3_COMP + 4).contains(&p) {
            let v = Self::read_u32_bytes(self.timer3.comp, TIMER3_COMP, p);
            Self::log_io_read(p, v);
            return v;
        }
        if (TIMER3_HOLD..TIMER3_HOLD + 4).contains(&p) {
            let v = Self::read_u32_bytes(self.timer3.hold, TIMER3_HOLD, p);
            Self::log_io_read(p, v);
            return v;
        }

        if (INTC_STAT_ADDR..INTC_STAT_ADDR + 4).contains(&p) {
            let v = Self::read_u32_bytes(self.intc_stat, INTC_STAT_ADDR, p);
            Self::log_io_read(p, v);
            return v;
        }
        if (INTC_MASK_ADDR..INTC_MASK_ADDR + 4).contains(&p) {
            let v = Self::read_u32_bytes(self.intc_mask, INTC_MASK_ADDR, p);
            Self::log_io_read(p, v);
            return v;
        }

        if (DMAC_CTRL_ADDR..DMAC_CTRL_ADDR + 4).contains(&p) {
            let v = Self::read_u32_bytes(self.dmac_ctrl, DMAC_CTRL_ADDR, p);
            Self::log_io_read(p, v);
            return v;
        }
        if (DMAC_STAT_ADDR..DMAC_STAT_ADDR + 4).contains(&p) {
            let v = Self::read_u32_bytes(self.dmac_stat, DMAC_STAT_ADDR, p);
            Self::log_io_read(p, v);
            return v;
        }
        if (DMAC_PCR_ADDR..DMAC_PCR_ADDR + 4).contains(&p) {
            let v = Self::read_u32_bytes(self.dmac_pcr, DMAC_PCR_ADDR, p);
            Self::log_io_read(p, v);
            return v;
        }
        if (DMAC_SQWC_ADDR..DMAC_SQWC_ADDR + 4).contains(&p) {
            let v = Self::read_u32_bytes(self.dmac_sqwc, DMAC_SQWC_ADDR, p);
            Self::log_io_read(p, v);
            return v;
        }
        if (DMAC_RBSR_ADDR..DMAC_RBSR_ADDR + 4).contains(&p) {
            let v = Self::read_u32_bytes(self.dmac_rbsr, DMAC_RBSR_ADDR, p);
            Self::log_io_read(p, v);
            return v;
        }
        if (DMAC_RBOR_ADDR..DMAC_RBOR_ADDR + 4).contains(&p) {
            let v = Self::read_u32_bytes(self.dmac_rbor, DMAC_RBOR_ADDR, p);
            Self::log_io_read(p, v);
            return v;
        }

        if (DMAC_BASE..DMAC_BASE + (DMAC_NUM_CHANNELS as u32) * DMAC_CHANNEL_STRIDE).contains(&p) {
            let ch = ((p - DMAC_BASE) / DMAC_CHANNEL_STRIDE) as usize;
            let reg_off = (p - DMAC_BASE) % DMAC_CHANNEL_STRIDE;
            let reg_base = DMAC_BASE + (ch as u32) * DMAC_CHANNEL_STRIDE;
            let ch_ref = &self.dma_channels[ch];
            let v = match reg_off / 4 {
                0 => Self::read_u32_bytes(ch_ref.chcr, reg_base, p),
                1 => Self::read_u32_bytes(ch_ref.madr, reg_base + 4, p),
                2 => Self::read_u32_bytes(ch_ref.qwc, reg_base + 8, p),
                3 => Self::read_u32_bytes(ch_ref.tadr, reg_base + 12, p),
                _ => 0,
            };
            Self::log_io_read(p, v);
            return v;
        }

        if (DMACEXT_BASE..DMACEXT_BASE + DMACEXT_LEN as u32).contains(&p) {
            let idx = ((p - DMACEXT_BASE) / 4) as usize;
            let off = (p - DMACEXT_BASE) % 4;
            let v = ((self.dmac_ext[idx] >> (off * 8)) & 0xFF) as u8;
            Self::log_io_read(p, v);
            return v;
        }

        if (SIO_LSR..SIO_LSR + 4).contains(&p) {
            let v = Self::read_u32_bytes(0x60, SIO_LSR, p);
            Self::log_io_read(p, v);
            return v;
        }
        if (SIO_LCR..SIO_LCR + 4).contains(&p) {
            let v = Self::read_u32_bytes(self.sio_lcr, SIO_LCR, p);
            Self::log_io_read(p, v);
            return v;
        }
        if (SIO_IER..SIO_IER + 4).contains(&p) {
            let v = Self::read_u32_bytes(self.sio_ier, SIO_IER, p);
            Self::log_io_read(p, v);
            return v;
        }
        if (SIO_ISR..SIO_ISR + 4).contains(&p) {
            let v = Self::read_u32_bytes(0x25, SIO_ISR, p);
            Self::log_io_read(p, v);
            return v;
        }
        if (SIO_ADDR..SIO_ADDR + 4).contains(&p) {
            let v = Self::read_u32_bytes(self.sio, SIO_ADDR, p);
            Self::log_io_read(p, v);
            return v;
        }

        if (SIF_MAINADDR..SIF_MAINADDR + 4).contains(&p) {
            let v = Self::read_u32_bytes(self.sif_mainaddr, SIF_MAINADDR, p);
            Self::log_io_read(p, v);
            return v;
        }
        if (SIF_SUBADDR..SIF_SUBADDR + 4).contains(&p) {
            let v = Self::read_u32_bytes(self.sif_subaddr, SIF_SUBADDR, p);
            Self::log_io_read(p, v);
            return v;
        }
        if (SIF_MSFLAG..SIF_MSFLAG + 4).contains(&p) {
            let v = Self::read_u32_bytes(self.sif_msflag, SIF_MSFLAG, p);
            Self::log_io_read(p, v);
            return v;
        }
        if (SIF_SMFLAG..SIF_SMFLAG + 4).contains(&p) {
            let v = Self::read_u32_bytes(self.sif_smflag, SIF_SMFLAG, p);
            Self::log_io_read(p, v);
            return v;
        }

        if (UNK_IO_BASE..UNK_IO_END).contains(&p) {
            let v = if p == UNK_IO_1470 || p == UNK_IO_1472 {
                1
            } else {
                *self.io.get(&p).unwrap_or(&0)
            };
            Self::log_io_read(p, v);
            return v;
        }

        let v = *self.io.get(&p).unwrap_or(&0);
        Self::log_io_read(p, v);
        v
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

    Self::log_io_write(p, val);

    if (TIMER0_COUNT..TIMER0_COUNT + 4).contains(&p) {
        Self::write_u32_bytes(&mut self.timer0_count, TIMER0_COUNT, p, val);
        return;
    }
    if (TIMER0_MODE..TIMER0_MODE + 4).contains(&p) {
        Self::write_u32_bytes(&mut self.timer0_mode, TIMER0_MODE, p, val);
        return;
    }
    if (TIMER0_COMP..TIMER0_COMP + 4).contains(&p) {
        Self::write_u32_bytes(&mut self.timer0_comp, TIMER0_COMP, p, val);
        return;
    }
    if (TIMER0_HOLD..TIMER0_HOLD + 4).contains(&p) {
        Self::write_u32_bytes(&mut self.timer0_hold, TIMER0_HOLD, p, val);
        return;
    }

    if (TIMER1_COUNT..TIMER1_COUNT + 4).contains(&p) {
        Self::write_u32_bytes(&mut self.timer1.count, TIMER1_COUNT, p, val);
        return;
    }
    if (TIMER1_MODE..TIMER1_MODE + 4).contains(&p) {
        Self::write_u32_bytes(&mut self.timer1.mode, TIMER1_MODE, p, val);
        return;
    }
    if (TIMER1_COMP..TIMER1_COMP + 4).contains(&p) {
        Self::write_u32_bytes(&mut self.timer1.comp, TIMER1_COMP, p, val);
        return;
    }
    if (TIMER1_HOLD..TIMER1_HOLD + 4).contains(&p) {
        Self::write_u32_bytes(&mut self.timer1.hold, TIMER1_HOLD, p, val);
        return;
    }

    if (TIMER2_COUNT..TIMER2_COUNT + 4).contains(&p) {
        Self::write_u32_bytes(&mut self.timer2.count, TIMER2_COUNT, p, val);
        return;
    }
    if (TIMER2_MODE..TIMER2_MODE + 4).contains(&p) {
        Self::write_u32_bytes(&mut self.timer2.mode, TIMER2_MODE, p, val);
        return;
    }
    if (TIMER2_COMP..TIMER2_COMP + 4).contains(&p) {
        Self::write_u32_bytes(&mut self.timer2.comp, TIMER2_COMP, p, val);
        return;
    }
    if (TIMER2_HOLD..TIMER2_HOLD + 4).contains(&p) {
        Self::write_u32_bytes(&mut self.timer2.hold, TIMER2_HOLD, p, val);
        return;
    }

    if (TIMER3_COUNT..TIMER3_COUNT + 4).contains(&p) {
        Self::write_u32_bytes(&mut self.timer3.count, TIMER3_COUNT, p, val);
        return;
    }
    if (TIMER3_MODE..TIMER3_MODE + 4).contains(&p) {
        Self::write_u32_bytes(&mut self.timer3.mode, TIMER3_MODE, p, val);
        return;
    }
    if (TIMER3_COMP..TIMER3_COMP + 4).contains(&p) {
        Self::write_u32_bytes(&mut self.timer3.comp, TIMER3_COMP, p, val);
        return;
    }
    if (TIMER3_HOLD..TIMER3_HOLD + 4).contains(&p) {
        Self::write_u32_bytes(&mut self.timer3.hold, TIMER3_HOLD, p, val);
        return;
    }

    if (INTC_STAT_ADDR..INTC_STAT_ADDR + 4).contains(&p) {
        let shift = (p - INTC_STAT_ADDR) * 8;
        let mask = (val as u32) << shift;
        self.intc_stat &= !mask;
        return;
    }
    if (INTC_MASK_ADDR..INTC_MASK_ADDR + 4).contains(&p) {
        let shift = (p - INTC_MASK_ADDR) * 8;
        self.intc_mask &= !(0xFF << shift);
        self.intc_mask |= (val as u32) << shift;
        return;
    }

    if (DMAC_CTRL_ADDR..DMAC_CTRL_ADDR + 4).contains(&p) {
        let shift = (p - DMAC_CTRL_ADDR) * 8;
        self.dmac_ctrl &= !(0xFF << shift);
        self.dmac_ctrl |= (val as u32) << shift;
        return;
    }
    if (DMAC_STAT_ADDR..DMAC_STAT_ADDR + 4).contains(&p) {
        let shift = (p - DMAC_STAT_ADDR) * 8;
        let mask = (val as u32) << shift;
        self.dmac_stat &= !mask;
        return;
    }
    if (DMAC_PCR_ADDR..DMAC_PCR_ADDR + 4).contains(&p) {
        let shift = (p - DMAC_PCR_ADDR) * 8;
        self.dmac_pcr &= !(0xFF << shift);
        self.dmac_pcr |= (val as u32) << shift;
        return;
    }
    if (DMAC_SQWC_ADDR..DMAC_SQWC_ADDR + 4).contains(&p) {
        let shift = (p - DMAC_SQWC_ADDR) * 8;
        self.dmac_sqwc &= !(0xFF << shift);
        self.dmac_sqwc |= (val as u32) << shift;
        return;
    }
    if (DMAC_RBSR_ADDR..DMAC_RBSR_ADDR + 4).contains(&p) {
        let shift = (p - DMAC_RBSR_ADDR) * 8;
        self.dmac_rbsr &= !(0xFF << shift);
        self.dmac_rbsr |= (val as u32) << shift;
        return;
    }
    if (DMAC_RBOR_ADDR..DMAC_RBOR_ADDR + 4).contains(&p) {
        let shift = (p - DMAC_RBOR_ADDR) * 8;
        self.dmac_rbor &= !(0xFF << shift);
        self.dmac_rbor |= (val as u32) << shift;
        return;
    }

    if (DMAC_BASE..DMAC_BASE + (DMAC_NUM_CHANNELS as u32) * DMAC_CHANNEL_STRIDE).contains(&p) {
        let ch = ((p - DMAC_BASE) / DMAC_CHANNEL_STRIDE) as usize;
        let reg_off = (p - DMAC_BASE) % DMAC_CHANNEL_STRIDE;
        let reg_base = DMAC_BASE + (ch as u32) * DMAC_CHANNEL_STRIDE;
        match reg_off / 4 {
            0 => {
                Self::write_u32_bytes(&mut self.dma_channels[ch].chcr, reg_base, p, val);
                if reg_off == 1 && (self.dma_channels[ch].chcr & 0x100) != 0 {
                    self.run_dma_channel(ch);
                }
            }
            1 => Self::write_u32_bytes(&mut self.dma_channels[ch].madr, reg_base + 4, p, val),
            2 => Self::write_u32_bytes(&mut self.dma_channels[ch].qwc, reg_base + 8, p, val),
            3 => Self::write_u32_bytes(&mut self.dma_channels[ch].tadr, reg_base + 12, p, val),
            _ => {}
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

    if (SIO_LCR..SIO_LCR + 4).contains(&p) {
        Self::write_u32_bytes(&mut self.sio_lcr, SIO_LCR, p, val);
        return;
    }
    if (SIO_IER..SIO_IER + 4).contains(&p) {
        Self::write_u32_bytes(&mut self.sio_ier, SIO_IER, p, val);
        return;
    }
    if (SIO_ISR..SIO_ISR + 4).contains(&p) {
        return;
    }

    if (SIO_ADDR..SIO_ADDR + 4).contains(&p) {
        let shift = (p - SIO_ADDR) * 8;
        self.sio &= !(0xFF << shift);
        self.sio |= (val as u32) << shift;
        if shift == 0 && val != 0 {
            debug!("SIO char: {}", val as char);
        }
        return;
    }

    if (SIF_MAINADDR..SIF_MAINADDR + 4).contains(&p) {
        let shift = (p - SIF_MAINADDR) * 8;
        self.sif_mainaddr &= !(0xFF << shift);
        self.sif_mainaddr |= (val as u32) << shift;
        return;
    }
    if (SIF_SUBADDR..SIF_SUBADDR + 4).contains(&p) {
        let shift = (p - SIF_SUBADDR) * 8;
        self.sif_subaddr &= !(0xFF << shift);
        self.sif_subaddr |= (val as u32) << shift;
        return;
    }
    if (SIF_MSFLAG..SIF_MSFLAG + 4).contains(&p) {
        let shift = (p - SIF_MSFLAG) * 8;
        self.sif_msflag &= !(0xFF << shift);
        self.sif_msflag |= (val as u32) << shift;
        if (self.sif_msflag & 0x1) != 0 {
            self.sif_smflag |= 0x2 | 0x4;
        }
        return;
    }
    if (SIF_SMFLAG..SIF_SMFLAG + 4).contains(&p) {
        let shift = (p - SIF_SMFLAG) * 8;
        self.sif_smflag &= !(0xFF << shift);
        self.sif_smflag |= (val as u32) << shift;
        return;
    }

    if (UNK_IO_BASE..UNK_IO_END).contains(&p) {
        if p == UNK_IO_1470 || p == UNK_IO_1472 {
            return;
        }
        self.io.insert(p, val);
        return;
    }

    self.io.insert(p, val);
}
    fn run_dma_channel(&mut self, ch: usize) {
        let chcr = self.dma_channels[ch].chcr;
        let madr = self.dma_channels[ch].madr;
        let qwc = self.dma_channels[ch].qwc & 0xFFFF;
        let tadr = self.dma_channels[ch].tadr;
        let bytes = (qwc as usize) * 16;

        let dmae = (self.dmac_ctrl & 1) != 0;
        let dir = (chcr & 0x01) != 0;
        let tie = (chcr & 0x40) != 0;

        if !dmae {
            warn!("DMA ch{}: DMAE=0, запуск проигнорирован (chcr=0x{:08X})", ch, chcr);
            return;
        }

        debug!("DMA ch{}: madr=0x{:08X} tadr=0x{:08X} qwc={} bytes={} chcr=0x{:08X} dir={} tie={}",
               ch, madr, tadr, qwc, bytes, chcr, dir, tie);

        match ch {
            0 | 1 | 2 | 3 | 4 => {
                debug!("DMA ch{}: VIF/GIF/IPU stub (madr=0x{:08X}, qwc={})", ch, madr, qwc);
                // Завершаем DMA (ставим dmac_stat), чтобы BIOS не завис в ожидании
            }
            5 => {
                let src = (tadr as usize) & (IOP_RAM_SIZE - 1);
                let dst = (madr as usize) & 0x01FF_FFFF;
                let len = bytes
                    .min(IOP_RAM_SIZE.saturating_sub(src))
                    .min(RDRAM_SIZE.saturating_sub(dst));
                if len > 0 {
                    self.rdram[dst..dst + len].copy_from_slice(&self.iop_ram[src..src + len]);
                }
                debug!("DMA SIF0 ch5: {} bytes IOP_RAM[0x{:08X}] -> RDRAM[0x{:08X}]", len, src, dst);
            }
            6 | 7 => {
                let src = (madr as usize) & 0x01FF_FFFF;
                let dst = (tadr as usize) & (IOP_RAM_SIZE - 1);
                let len = bytes
                    .min(RDRAM_SIZE.saturating_sub(src))
                    .min(IOP_RAM_SIZE.saturating_sub(dst));
                if len > 0 {
                    self.iop_ram[dst..dst + len].copy_from_slice(&self.rdram[src..src + len]);
                }
                debug!("DMA SIF{} ch{}: {} bytes RDRAM[0x{:08X}] -> IOP_RAM[0x{:08X}]",
                       ch - 5, ch, len, src, dst);
            }
            8 => {
                let src = (madr as usize) & (SCRATCHPAD_SIZE - 1);
                let dst = (tadr as usize) & 0x01FF_FFFF;
                let len = bytes
                    .min(SCRATCHPAD_SIZE.saturating_sub(src))
                    .min(RDRAM_SIZE.saturating_sub(dst));
                if len > 0 {
                    self.rdram[dst..dst + len].copy_from_slice(&self.scratchpad[src..src + len]);
                }
                debug!("DMA SPR ch8: {} bytes SCRATCHPAD[0x{:08X}] -> RDRAM[0x{:08X}]", len, src, dst);
            }
            9 => {
                let src = (madr as usize) & 0x01FF_FFFF;
                let dst = (tadr as usize) & (SCRATCHPAD_SIZE - 1);
                let len = bytes
                    .min(RDRAM_SIZE.saturating_sub(src))
                    .min(SCRATCHPAD_SIZE.saturating_sub(dst));
                if len > 0 {
                    self.scratchpad[dst..dst + len].copy_from_slice(&self.rdram[src..src + len]);
                }
                debug!("DMA SPR ch9: {} bytes RDRAM[0x{:08X}] -> SCRATCHPAD[0x{:08X}]", len, src, dst);
            }
            _ => {
                warn!("DMA ch{}: неизвестный канал", ch);
            }
        }

        self.dma_channels[ch].chcr &= !0x100;
        self.dmac_stat |= 1 << ch;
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
        let mask = (self.dmac_ctrl >> 16) & 0xFFFF;
        (status & mask) != 0 && (self.dmac_ctrl & 1) != 0
    }

    pub fn tick_timer0(&mut self) {
        if (self.timer0_mode & 0x80) == 0 {
            return;
        }
        let old = self.timer0_count;
        self.timer0_count = self.timer0_count.wrapping_add(1);
        if old == 0xFFFF_FFFF && self.timer0_count == 0 {
            self.timer0_mode |= 0x1000;
            self.intc_stat |= 1 << 9;
        }
        if (self.timer0_mode & 0x40) != 0 && self.timer0_count == self.timer0_comp {
            self.timer0_mode |= 0x800;
            self.intc_stat |= 1 << 9;
            if (self.timer0_mode & 0x04) != 0 {
                self.timer0_count = 0;
            }
        }
    }

    pub fn tick_timer1(&mut self) {
        if (self.timer1.mode & 0x80) == 0 {
            return;
        }
        let old = self.timer1.count;
        self.timer1.count = self.timer1.count.wrapping_add(1);
        if old == 0xFFFF_FFFF && self.timer1.count == 0 {
            self.timer1.mode |= 0x1000;
            self.intc_stat |= 1 << 10;
        }
        if (self.timer1.mode & 0x40) != 0 && self.timer1.count == self.timer1.comp {
            self.timer1.mode |= 0x800;
            self.intc_stat |= 1 << 10;
            if (self.timer1.mode & 0x04) != 0 {
                self.timer1.count = 0;
            }
        }
    }

    pub fn tick_timer2(&mut self) {
        if (self.timer2.mode & 0x80) == 0 {
            return;
        }
        let old = self.timer2.count;
        self.timer2.count = self.timer2.count.wrapping_add(1);
        if old == 0xFFFF_FFFF && self.timer2.count == 0 {
            self.timer2.mode |= 0x1000;
            self.intc_stat |= 1 << 11;
        }
        if (self.timer2.mode & 0x40) != 0 && self.timer2.count == self.timer2.comp {
            self.timer2.mode |= 0x800;
            self.intc_stat |= 1 << 11;
            if (self.timer2.mode & 0x04) != 0 {
                self.timer2.count = 0;
            }
        }
    }

    pub fn tick_timer3(&mut self) {
        if (self.timer3.mode & 0x80) == 0 {
            return;
        }
        let old = self.timer3.count;
        self.timer3.count = self.timer3.count.wrapping_add(1);
        if old == 0xFFFF_FFFF && self.timer3.count == 0 {
            self.timer3.mode |= 0x1000;
            self.intc_stat |= 1 << 12;
        }
        if (self.timer3.mode & 0x40) != 0 && self.timer3.count == self.timer3.comp {
            self.timer3.mode |= 0x800;
            self.intc_stat |= 1 << 12;
            if (self.timer3.mode & 0x04) != 0 {
                self.timer3.count = 0;
            }
        }
    }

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
        if (BIOS_BASE..BIOS_BASE + BIOS_SIZE as u32).contains(&p) {
            return self.bios[(p - BIOS_BASE) as usize];
        }
        *self.io.get(&p).unwrap_or(&0)
    }

    pub fn iop_write8(&mut self, addr: u32, val: u8) {
        let p = Self::iop_translate(addr);
        if p < IOP_RAM_SIZE as u32 {
            self.iop_ram[p as usize] = val;
            return;
        }
        if (BIOS_BASE..BIOS_BASE + BIOS_SIZE as u32).contains(&p) {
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
