# Changelog

## 2026-12-15/16 — сессия отладки

### Память (`memory.rs`)
- Добавлены **Timer1, Timer2, Timer3** (поля, read8/write8, tick_timer1/2/3).
- Биты INTC: Timer0 → 9, Timer1 → 10, Timer2 → 11, Timer3 → 12.
- **INTC_STAT** — write-1-to-clear; **DMAC_STAT** — write-1-to-clear.
- **dmac_pending** — маска из `dmac_ctrl >> 16` (было `dmac_stat >> 16`).
- **SIO**:
  - `SIO_ISR` (`0x1000F130`) → `0x25`.
  - `SIO_LSR` (`0x1000F110`) → `0x60`.
  - `SIO_LCR`/`SIO_IER` → поля.
  - `SIO_ADDR` → `self.sio`, `debug!("SIO char")`.
- **SBUS/VU**: `0x1F801470/1472` → возвращают `1`.
- **DMA**: `run_dma_channel` для ch0..4 ставит `dmac_stat |= 1 << ch` (завершение).
- **IOP-маппинг**: `iop_read8` → IOP RAM → BIOS → `io`.
- **Timer0..3**: overflow/compare → `intc_stat |= 1 << (9+N)`.

### EE (`ee.rs`)
- **CACHE** (`op=0x2F`) — no-op (было `EXC_RI`).
- **SPECIAL 0x3A** — no-op (было `EXC_RI`).
- **ERET** (`COP0 CO funct=0x18`) — восстановление PC из EPC.
- **TLBWI/TLBR/TLBWR/TLBP** — заглушки (не ERET).
- **MMI**: полная реализация MMI0 (PADD/PSUB/PAND/POR/...), MMI1/2/3 (PCPYLD/PCPYUD).
- **SPECIAL 0x3C/0x3E/0x3F**: MADD/MSUB, PMFHL/PMFHI/PMFLO/PMTHI/PMTLO.
- **Q**: QMFC2/QMTC2.

### IOP (`iop.rs`)
- Старт с **`0xBFC0_2000`** (IOPBOOT).
- **RFE** (COP0 funct=0x10) — сброс ERL/EXL.
- Логирование релокаций (`0xBFC0207C`).
- Принудительное включение Timer0 (CUE=1) на шаге > 10000.

### `main.rs`
- Патч `v0 = 0` на `0xBFC0088C` (временный).
- VBlank + `0x1000` в `intc_stat` каждые 500k шагов.
- Логирование `J . #1` (`0xBFC00928`), `J . #2` (`0xBFC00598`), `0x80007518`, обработчика исключения `0xBFC00704`.
- Дамп RDRAM `0x00007500..0x00007540`.

### Найдено
- **IOPBOOT** стартует с `0xBFC02000` (`b +9` → `0x2028`), таблица релокаций на `0xBFC024A8` (22 записи, конец на `0x2558`).
- **RDRAM-тест** (`0x9FC41000`): SIO_ISR = `0x25`, SIO_LSR = `0x60`, delay-loops, SBUS `0x1F801470/1472`, Timer0 COUNT.
- **`0x80007518`** — `SPECIAL 0x3A` (неизвестная инструкция, не MTSAB/MTSAH).
- **`J . #2` (`0xBFC00598`)** — бесконечный цикл после `0x80007518`; `IE=0`, `INTC stat=0x1004`, `mask=0x1000`.

### Текущее состояние
- BIOS застревает в `J . #2` (`0xBFC00598`).
- IOP работает (IOPBOOT + модули), но EE не видит результата (SIF — заглушка).
- Нужно: понять, почему BIOS уходит в `J . #2`, и включить IE (или понять, почему BIOS его не включает).
