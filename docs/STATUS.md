# GRPS2 — статус (2026-12-16/17)

## Сделано

### EE (R5900)
- 64-bit GPR, `hi128`, delay slots, branch-likely.
- COP0: `MFC0/MTC0`, `ERET`, TLB stubs, `WAIT`, `DI/EI`.
- COP1 (FPU): S-формат, `MFC1/CFC1/MTC1/CTC1`.
- COP2 (VU0): `MFC2/MTC2`, `CFC2/CTC2`, `QMFC2/QMTC2`, CO-формат (no-op).
- MMI0/M1/M2/M3 — частично; Q (VU0) — `QMFC2/QMTC2`.
- Невыровненные: `LWL/LWR/SWL/SWR`, `LDL/LDR/SDL/SDR`, `LWU`.
- 64-битные сдвиги: `DSLL/DSRL/DSRA/DSLL32/DSRL32/DSRA32`.
- `MTSAB/MTSAH` — no-op; `SPECIAL 0x3A` — no-op; `CACHE` — no-op.
- Исключения: INT/ADEL/ADES/SYSCALL/BREAK/RI/OV.

### Память
- RDRAM 32 MB, Scratchpad 16 KB, BIOS 4 MB, IOP RAM 2 MB.
- VU1 code/data (`0x11000000`, `0x11004000`, `0x12000000`), `vu1_data[0x1000] = 0x18`.
- INTC, DMAC (10 каналов), Timer0..3, SIO, SIF.
- SIF-регистры общие для EE и IOP (`read8/write8` и `iop_read8/iop_write8`).

### main.rs
- Диагностика: `0x80007518`, `0xBFC00598`, `0xBFC00704`, дампы RDRAM (`0x7500`, `0x5EE0`, `0x6300`, `0x107B0`).
- Патч `v0 = 0` на `0xBFC0088C` (временный).
- VBlank: `intc_stat |= 0x4 | 0x1000` каждые 500 000 шагов.
- Логирование SIF `MSFLAG/SMFLAG`.

## Текущее состояние

- `EE PC = 0x80005F48` (цикл ожидания `SMFLAG`).
- `MSFLAG = 0x00010000`, `SMFLAG = 0`.
- `Timer0 mode = 0x0C00` (CUE=0), `INTC stat = 0x1004`, `mask = 0x1000`.
- `COP0 EE Status = 0x70030C13`, `Cause = 0`, `EPC = 0`.
- `J . #2 (0xBFC00598)`: 0 входов.
- `cargo check`: OK.

## TODO

1. IOP → SIF: проверить, читает ли IOP `MSFLAG`, почему не пишет `SMFLAG`.
2. SIF-протокол: FIFO/прерывания (при необходимости).
3. Timer0: BIOS выключает CUE (`mode=0x0C00`).
4. COP1 D-формат, исключения FPU.
5. COP2/VU0: реальное исполнение микроинструкций.
6. MMI2/MMI3: `PMADDUW`, `PSADBH` и др.
7. VIF/GIF/IPU: DMA ch0..4.
8. IOP: CDVD/SPU/SIO2, SIF-менеджер.
9. Прерывания EE: BIOS не включает IE.
10. Убрать временный патч `v0=0` на `0xBFC0088C`.
