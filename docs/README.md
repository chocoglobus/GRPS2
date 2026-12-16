# GRPS2 — PS2 Emulator (Early WIP)

Эмулятор PlayStation 2 на Rust. Ранняя стадия: EE (R5900) + IOP (R3000A) + BIOS + память + DMA + INTC + Timer0..3 + SIO + MMI.

## Статус

- **EE BIOS**: стартует с `0xBFC0_0000`, проходит TLBWI, RDRAM-тест (`0x9FC41000`), SIO, CACHE, SPECIAL 0x3A (no-op). Застревает в `J . #2` (`0xBFC00598`).
- **IOP (IOPBOOT)**: стартует с `0xBFC0_2000`, выполняет релокации, загружает модули в IOP RAM (`0x000005B0`, `0x00000EC0`, `0x00000EE4`). Работает.
- **Память**: RDRAM 32 MB, Scratchpad 16 KB, BIOS 4 MB, IOP RAM 2 MB. IO: Timer0..3, INTC, DMAC, DMACext, SIO, SIF (заглушки).
- **DMA**: 10 каналов; ch5/6/7 (SIF) копируют RDRAM↔IOP RAM, ch8/9 (SPR), ch0..4 (stub с завершением).
- **Прерывания EE**: `IE=0` (BIOS не включает), `INTC stat=0x1004`, `mask=0x1000`.

## Сборка и запуск

```bash
cd ~/dev/ps2emu
cargo run
