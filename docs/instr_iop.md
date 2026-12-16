# Инструкции IOP (R3000A)

## SPECIAL (op=0x00)

| funct | Инструкция | Статус |
|-------|------------|--------|
| 0x00 | SLL | ✅ |
| 0x02 | SRL | ✅ |
| 0x03 | SRA | ✅ |
| 0x04 | SLLV | ✅ |
| 0x06 | SRLV | ✅ |
| 0x07 | SRAV | ✅ |
| 0x08 | JR | ✅ |
| 0x09 | JALR | ✅ |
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

## REGIMM (op=0x01)

| rt | Инструкция | Статус |
|----|------------|--------|
| 0x00 | BLTZ | ✅ |
| 0x01 | BGEZ | ✅ |
| 0x10 | BLTZAL | ✅ |
| 0x11 | BGEZAL | ✅ |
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
| 0x08 | ADDI | ✅ (EXC_OV) |
| 0x09 | ADDIU | ✅ |
| 0x0A | SLTI | ✅ |
| 0x0B | SLTIU | ✅ |
| 0x0C | ANDI | ✅ |
| 0x0D | ORI | ✅ |
| 0x0E | XORI | ✅ |
| 0x0F | LUI | ✅ |
| 0x10 | COP0 | ✅ |
| 0x20 | LB | ✅ |
| 0x21 | LH | ✅ |
| 0x23 | LW | ✅ |
| 0x24 | LBU | ✅ |
| 0x25 | LHU | ✅ |
| 0x28 | SB | ✅ |
| 0x29 | SH | ✅ |
| 0x2B | SW | ✅ |

## COP0

| rs | Инструкция | Статус |
|----|------------|--------|
| 0x00 | MFC0 | ✅ |
| 0x04 | MTC0 | ✅ |
| 0x10 | RFE (funct=0x10) | ✅ |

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
