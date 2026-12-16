# Карта памяти и IO

## Основные регионы

| Регион | Адрес | Размер |
|--------|-------|--------|
| RDRAM | `0x0000_0000` | 32 MB |
| Scratchpad | `0x7000_0000` | 16 KB |
| BIOS | `0x1FC0_0000` | 4 MB |
| IOP RAM | `0x0000_0000` (IOP) | 2 MB |
| EE IO | `0x1000_0000` | — |
| IOP IO | `0x1F80_0000` | — |

## KSEG

- `0x8000_0000..0xC000_0000` → `addr & 0x1FFF_FFFF` (физический).
- `0xBFC0_0000` → `0x1FC0_0000` (BIOS).
- `0x9FC0_0000` → `0x1FC0_0000` (BIOS, KSEG0).
- `0x9FC4_0000` → `0x01C4_0000` (RDRAM).

## EE IO

| Адрес | Регистр | Примечание |
|-------|---------|------------|
| `0x1000_0000` | Timer0 COUNT | |
| `0x1000_0010` | Timer0 MODE | |
| `0x1000_0020` | Timer0 COMP | |
| `0x1000_0030` | Timer0 HOLD | |
| `0x1000_0800` | Timer1 COUNT | |
| `0x1000_0900` | Timer2 COUNT | |
| `0x1000_0A00` | Timer3 COUNT | |
| `0x1000_8000` | DMAC ch0..9 | stride 0x10 |
| `0x1000_E000` | DMAC CTRL | |
| `0x1000_E010` | DMAC STAT | write-1-to-clear |
| `0x1000_E020` | DMAC PCR | |
| `0x1000_E030` | DMAC SQWC | |
| `0x1000_E040` | DMAC RBSR | |
| `0x1000_E050` | DMAC RBOR | |
| `0x1000_F000` | INTC STAT | write-1-to-clear |
| `0x1000_F010` | INTC MASK | |
| `0x1000_F100` | SIO LCR | |
| `0x1000_F110` | SIO LSR | `0x60` |
| `0x1000_F120` | SIO IER | |
| `0x1000_F130` | SIO ISR | `0x25` |
| `0x1000_F180` | SIO ADDR | `self.sio` |
| `0x1000_F200` | SIF MAINADDR | |
| `0x1000_F210` | SIF SUBADDR | |
| `0x1000_F220` | SIF MSFLAG | |
| `0x1000_F230` | SIF SMFLAG | |
| `0x1000_F500` | DMACext base | 0x100 |
| `0x1000_F520` | DMACext ENABLER | |
| `0x1000_F590` | DMACext ENABLEW | |
| `0x1F80_1470` | SBUS/VU | возвращает `1` |
| `0x1F80_1472` | SBUS/VU | возвращает `1` |

## INTC биты

| Бит | Источник |
|-----|----------|
| 0 | GS / VBlank0 |
| 1 | SBUS |
| 2 | VBLANK start |
| 3 | VBLANK end |
| 4 | VIF0 |
| 5 | VIF1 |
| 6 | VU0 |
| 7 | VU1 |
| 8 | IPU |
| 9 | Timer0 |
| 10 | Timer1 |
| 11 | Timer2 |
| 12 | Timer3 |
| 13 | SFIFO |
| 14 | VU0 watchdog |

## DMAC каналы

| Канал | Назначение | Статус |
|-------|------------|--------|
| 0 | VIF0 | stub (завершение) |
| 1 | VIF1 | stub (завершение) |
| 2 | GIF | stub (завершение) |
| 3 | fromIPU | stub (завершение) |
| 4 | toIPU | stub (завершение) |
| 5 | SIF0 (IOP→EE) | копирует IOP RAM → RDRAM |
| 6 | SIF1 (EE→IOP) | копирует RDRAM → IOP RAM |
| 7 | SIF2 (EE→IOP) | копирует RDRAM → IOP RAM |
| 8 | fromSPR | scratchpad → RDRAM |
| 9 | toSPR | RDRAM → scratchpad |

## IOP-маппинг

- `iop_translate(addr)`: `0x8000_0000..0xC000_0000` → `addr & 0x1FFF_FFFF`.
- `iop_read8`: IOP RAM (`0..0x200000`) → BIOS (`0x1FC00000..0x20000000`) → `io`.
- `iop_write8`: IOP RAM → BIOS (игнор) → `io`.

## Патчи

- `v0 = 0` на `0xBFC0088C` (если `v0 < 0`).
- VBlank + `0x1000` в `intc_stat` каждые 500k шагов.
- Принудительное `timer0_mode |= 0x80` (если BIOS не включил CUE) — на шаге > 10000.
