# IOPBOOT — заметки

## Где находится

В `scph10000.bin` (4 MB) IOPBOOT начинается по смещению `0x2000` (физически `0x1FC02000`, KSEG1 `0xBFC02000`).

0x2000: 0900 0010   ← b +9 (прыжок на 0x2028)
0x2004: 0000 0000   ← nop (delay slot)
0x2008: a824 c0bf   ← 0xBFC024A8 (таблица релокаций?)
0x200C: 6025 c0bf   ← 0xBFC02560
0x2010: 88e9 0100   ← 0x1E988
0x2014: d8ed 0100   ← 0x1EDD8


## Старт IOP

В `iop.rs` `new()`:
```rust
pc: 0xBFC0_2000,
next_pc: 0xBFC0_2004,

Что делает IOPBOOT

1. Проверка PRId (mfc0 t0, $15, slti at, t0, 0x10).
2. Релокации (0xBFC0207C..0xBFC02094):
   ```
   lw t1, 0(t0)       ← адрес
   lw t2, 4(t0)       ← значение
   beq zero, t1, +4   ← конец таблицы
   sw t2, 0(t1)       ← запись значения по адресу
   b -6
   addiu t0, t0, 8    ← delay slot
   ```
   Таблица на 0xBFC024A8, заканчивается на 0x2558 (нули). 22 записи (адрес, значение).
3. Загрузка модулей в IOP RAM (0x00000000..0x00200000) через loadcore.
4. Модули в IOP RAM: 0x000005B0, 0x00000EC0, 0x00000EE4.

Логирование

В iop.rs в step:

```rust
if self.pc == 0xBFC0_207C && self.loop_logged < 20 {
    self.loop_logged += 1;
    info!("IOP reloc loop #{}: t0=0x{:08X} t1=0x{:08X} t2=0x{:08X}",
          self.loop_logged, self.gpr[8], self.gpr[9], self.gpr[10]);
}
```

Известные PC IOP

· 0xBFC02000 — старт IOPBOOT
· 0xBFC02028 — после b +9
· 0xBFC0207C..0xBFC02094 — цикл релокаций
· 0xBFC5881C, 0xBFC58828, 0xBFC5882C, 0xBFC58830 — ROM (IOP-модули/ядро)
· 0xBFC4B840, 0xBFC4B848 — ROM
· 0xBFC02668 — ROM
· 0x000005B0, 0x00000EC0, 0x00000EE4 — IOP RAM (модули)

Не работает

· SIF (связь EE↔IOP) — регистры есть, FIFO/прерываний нет.
· CDVD, SPU, SIO2 — нет.
· DMA ch5/6/7 (SIF) копируют RDRAM↔IOP RAM, но без SIF-протокола.

Где искать

· IOP-ядро (IOP Realtime Kernel Ver.0.9.1) — строка на 0x3583a.
· .iopmod — 0x1f9b1, 0x21bb1, 0x22bc1, 0x24321, ...
· IOPBOOT — 0x2478, 0x29b0, 0x3c828.
· IOPBTCONF — 0x27a0.
· IOP_SIF_manager — 0x2fc4, 0x3f0de, 0x3ffc0.
· IOP_SIF_rpc_interface — 0x3014, 0x32e8, 0x440ae, 0x45830.

```

---

## 📄 Файл `docs/rdram_test.md` — RDRAM-тест

```markdown
# RDRAM-тест (`0x9FC41000`) — заметки

## Что это

BIOS (EE) копирует в RDRAM (`0x9FC41000`, KSEG0 `0x01C41000`) код, который выполняет RDRAM-тест и SIO (вывод отладочных сообщений). Функция возвращает `0` (успех) или `-1` (ошибка). При `-1` BIOS уходит в `J . #1` (`0xBFC00928`).

## Ход выполнения

1. `0x9FC41000` — пролог (`addiu sp, sp, -0x60`), вызов `0x9FC42AE8`.
2. `0x9FC42AE8..0x9FC42B20` — delay-loop (`v1 = 0x270F` = 9999).
3. `0x9FC42B24` — чтение `0xBF803204` (KSEG1 `0x1F803204`).
4. `0x9FC42F20..0x9FC42FDC` — запись в `0xB20000xx` (KSEG1 `0x120000xx`, VU1/VIF1).
5. `0x9FC4309C..0x9FC430E0` — проверка `v0`, запись `1` в `0xBF801470/1472` (SBUS/VU).
6. `0x9FC430E4..0x9FC43100` — delay-loop (`v1 = 0x22A` = 554).
7. `0x9FC43104..0x9FC43114` — запись `1` в `0xBF801472`, `JR RA`.
8. `0x9FC41024..0x9FC410A0` — цикл ожидания изменения Timer0 COUNT (`[0xB0000000]`), `a1 = 0x70000000` (scratchpad). Зацикливается, если Timer0 не тикает.
9. `0x9FC433E8..0x9FC434D0` — вывод строки через SIO (SIO_ISR `0x1000F130`, SIO_LSR `0x1000F110`, SIO_LCR `0x1000F100`, SIO_ADDR `0x1000F180`). Сравнение символа с `0x25` (`%`).
10. `0x9FC43928` — цикл вывода строки (`bne v0, zero, -0x11B`).
11. `0x9FC43948` — `JR RA`.
12. `0x9FC411D8` — `b +0x1C`, delay slot `0x9FC411DC: li v0, -1`.
13. `0x9FC4125C` — `JR RA` (возврат с `v0 = -1`).
14. `0xBFC0088C` — `BLTZ v0, +0x26` → `J . #1` (`0xBFC00928`).

## Что проверяет

- **SIO_ISR** (`0x1000F130`) — `0x25` в старшем байте.
- **SIO_LSR** (`0x1000F110`) — `0x60`.
- **SIO_ADDR** (`0x1000F180`) — запись символа.
- **SBUS/VU** (`0x1F801470/1472`) — запись `1` (читаем `1`).
- **Timer0 COUNT** (`0x10000000`) — ожидание изменения.
- **VU1/VIF1** (`0x12000000`) — чтение/запись (заглушка).

## Что сделано

- SIO_ISR → `0x25`.
- SIO_LSR → `0x60`.
- SIO_ADDR → `self.sio`, `debug!("SIO char")`.
- SIO_LCR/IER → поля.
- SBUS `0x1F801470/1472` → `1`.
- Timer0..3 — эмулируются.
- CACHE (op=0x2F) — no-op.
- SPECIAL 0x3A — no-op.

## Текущая проблема

BIOS застревает в `J . #2` (`0xBFC00598`) после `0x80007518` (SPECIAL 0x3A no-op).

- `INTC stat = 0x1004`, `INTC mask = 0x1000`, `IE=0`.
- `DMAC ctrl = 1`, `DMAC stat = 0` — DMA не запускается.
- Патч `v0 = 0` на `0xBFC0088C` — временный.

## Подозрения

- Функция `0x9FC41000` возвращает `-1` намеренно (проверка не прошла).
- `0x80007518` (SPECIAL 0x3A) — неизвестная инструкция (не MTSAB/MTSAH), вероятно, BIOS выполняет данные как код (или код с ошибкой).
