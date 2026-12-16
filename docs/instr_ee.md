# Инструкции EE (R5900)

## SPECIAL (op=0x00)

| funct | Инструкция | Статус |
|-------|------------|--------|
| 0x00 | SLL | ✅ |
| 0x02 | SRL | ✅ |
| 0x03 | SRA | ✅ |
| 0x04 | SLLV | ✅ (маска & 0x1F) |
| 0x06 | SRLV | ✅ |
| 0x07 | SRAV | ✅ (маска & 0x1F) |
| 0x08 | JR | ✅ |
| 0x09 | JALR | ✅ |
| 0x0A | MOVZ | ✅ |
| 0x0B | MOVN | ✅ |
| 0x0C | SYSCALL | ✅ |
| 0x0D | BREAK | ✅ |
| 0x0F | SYNC | ✅ (no-op) |
| 0x10 | MFHI | ✅ |
| 0x11 | MTHI | ✅ |
| 0x12 | MFLO | ✅ |
| 0x13 | MTLO | ✅ |
| 0x18 | MULT | ✅ |
| 0x19 | MULTU | ✅ |
| 0x1A | DIV | ✅ (i32::MIN / -1) |
| 0x1B | DIVU | ✅ |
| 0x20 | ADD | ✅ (EXC_OV) |
| 0x21 | ADDU | ✅ |
| 0x22 | SUB | ✅ (EXC_OV) |
| 0x23 | SUBU | ✅ |
| 0x24 | AND | ✅ |
| 0x25 | OR | ✅ |
| 0x26 | XOR | ✅ |
| 0x27 | NOR | ✅ |
| 0x2A | SLT | ✅ |
| 0x2B | SLTU | ✅ |
| 0x2C | DADD | ✅ (EXC_OV) |
| 0x2D | DADDU | ✅ |
| 0x2E | DSUB | ✅ (EXC_OV) |
| 0x2F | DSUBU | ✅ |
| 0x38 | QFSRV | ✅ |
| 0x3A | (неизвестно) | ✅ no-op |
| 0x3C | MADD/MADDU | ✅ |
| 0x3E | PMFHL/PMFHI/PMFLO/PMTHI/PMTLO | ✅ |
| 0x3F | MSUB/MSUBU | ✅ |

## REGIMM (op=0x01)

| rt | Инструкция | Статус |
|----|------------|--------|
| 0x00 | BLTZ | ✅ |
| 0x01 | BGEZ | ✅ |
| 0x02 | BLTZL | ✅ |
| 0x03 | BGEZL | ✅ |
| 0x10 | BLTZAL | ✅ |
| 0x11 | BGEZAL | ✅ |
| 0x12 | BLTZALL | ✅ |
| 0x13 | BGEZALL | ✅ |
| 0x1F | BGEZALL | ✅ |

## Основные

| op | Инструкция | Статус |
|----|------------|--------|
| 0x02 | J | ✅ |
| 0x03 | JAL | ✅ |
| 0x04 | BEQ | ✅ |
| 0x05 | BNE | ✅ |
| 0x06 | BLEZ | ✅ |
| 0x07 | BGTZ | ✅ |
| 0x09 | ADDIU | ✅ |
| 0x0A | SLTI | ✅ |
| 0x0B | SLTIU | ✅ |
| 0x0C | ANDI | ✅ |
| 0x0D | ORI | ✅ |
| 0x0E | XORI | ✅ |
| 0x0F | LUI | ✅ |
| 0x10 | COP0 | ✅ |
| 0x11 | COP1 | ✅ |
| 0x14 | BEQL | ✅ |
| 0x15 | BNEL | ✅ |
| 0x16 | BLEZL | ✅ |
| 0x17 | BGTZL | ✅ |
| 0x1C..0x1F | MMI0..3 | ✅ (частично) |
| 0x20 | LB | ✅ |
| 0x21 | LH | ✅ |
| 0x23 | LW | ✅ |
| 0x24 | LBU | ✅ |
| 0x25 | LHU | ✅ |
| 0x28 | SB | ✅ |
| 0x29 | SH | ✅ |
| 0x2B | SW | ✅ |
| 0x2F | CACHE | ✅ no-op |
| 0x31 | LWC1 | ✅ |
| 0x37 | LD | ✅ |
| 0x39 | SWC1 | ✅ |
| 0x3C..0x3E | Q (VU0) | ⚠️ частично |
| 0x3F | SD | ✅ |

## COP0

| rs | Инструкция | Статус |
|----|------------|--------|
| 0x00 | MFC0 | ✅ |
| 0x04 | MTC0 | ✅ |
| 0x10 | CO: ERET (funct=0x18), TLBWI/TLBR/TLBWR/TLBP (заглушки), WAIT, DI/EI | ✅ |

## COP1

| rs | Инструкция | Статус |
|----|------------|--------|
| 0x00 | MFC1 | ✅ |
| 0x02 | CFC1 | ✅ |
| 0x04 | MTC1 | ✅ |
| 0x06 | CTC1 | ✅ |
| 0x10 | S-формат: ADD.S/SUB.S/MUL.S/DIV.S/SQRT.S/ABS.S/MOV.S/NEG.S/CVT.W.S/TRUNC.W.S/C.cond.S | ✅ |

## MMI

- **MMI0 (0x1C)**: PADDW/PADDH/PADDB, PSUBW/PSUBH/PSUBB, PADDSW/PADDSH/PADDUB/PADDUH/PADDUW, PSUBSW/PSUBSH/PSUBUB/PSUBUH/PSUBUW, PAND/POR/PXOR/PNOR, PCEQW/PCEQH/PCEQB, PCGTW/PCGTH/PCGTB, PMAXW/PMAXH, PMINW/PMINH, PEXTLW/PEXTLH/PEXTLB, PPACW/PPACH/PPACB, PEXTUB/PEXTUH/PEXTUW, PSLLH/PSRLH/PSRAH (funct 0x28..0x2A и 0x34..0x37), PSLLW/PSRLW/PSRAW (funct 0x2B..0x2D и 0x3C..0x3F), PMFHL/PMTHL (funct 0x30/0x31) — ✅
- **MMI1 (0x1D)**: PABSW/PABSH, PCPYLD/PCPYUD — ✅
- **MMI2 (0x1E)**: PCPYLD/PCPYUD — ✅ (остальное — заглушки)
- **MMI3 (0x1F)**: PCPYLD/PCPYUD — ✅ (остальное — заглушки)

## Q (VU0, op=0x3C..0x3E)

| rs | Инструкция | Статус |
|----|------------|--------|
| 0x1A | QMFC2 | ✅ |
| 0x1D | QMTC2 | ✅ |
| 0x02/0x03/0x07 | — | ✅ (no-op) |

## Исключения

| Код | Исключение | Статус |
|-----|------------|--------|
| 0 | INT | ✅ |
| 4 | ADEL | ✅ |
| 5 | ADES | ✅ |
| 8 | SYSCALL | ✅ |
| 9 | BREAK | ✅ |
| 10 | RI | ✅ |
| 12 | OV | ✅ |
