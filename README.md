# GRPS2 — PS2 Emulator (Early WIP)

Эмулятор PlayStation 2 на Rust. Ранняя стадия: EE (R5900) + IOP (R3000A) + BIOS + память + DMA + INTC + Timer0..3 + SIO + частичный VU0/MMI + SIF-регистры.

## Сборка и запуск

cd ~/dev/ps2emu
cargo check
RUST_LOG=info cargo run > run.log 2>&1 &
sleep 5
grep -nE "Unhandled|instr at EPC=|J \. #2|Итог|EE PC=|SIF" run.log | head -n 40

BIOS по умолчанию: `$HOME/storage/shared/ps2/bios/scph10000.bin` (переопределяется `PS2_BIOS`).

## Статус

- EE стартует с `0xBFC00000`, проходит TLBWI, RDRAM-тест (`0x9FC41000`), SIO, CACHE, `SPECIAL 0x3A`, COP2/VU0, 64-битные сдвиги.
- BIOS доходит до цикла ожидания SIF (`0x80005F00..0x80006320`), выставляет `MSFLAG = 0x00010000`.
- `J . #2` (`0xBFC00598`) — 0 входов.
- IOP (IOPBOOT) стартует с `0xBFC02000`, релокации, модули в IOP RAM (`0x5B0`, `0xEC0`, `0xEE4`).
- SIF-регистры (`MAINADDR/SUBADDR/MSFLAG/SMFLAG`) общие для EE и IOP.
- `cargo check` — без ошибок.

## Документация

- [docs/STATUS.md](docs/STATUS.md) — подробное состояние и TODO.
