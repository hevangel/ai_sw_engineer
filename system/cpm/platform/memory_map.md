# CP/M 2.2 memory map

| Start | End | Size | Kind | Use |
|---|---|---|---|---|
| 0x0000 | 0x0002 | 3 | RAM | warm-boot jump to BIOS |
| 0x0003 | 0x0003 | 1 | RAM | IOBYTE |
| 0x0004 | 0x0004 | 1 | RAM | current drive/user |
| 0x0005 | 0x0007 | 3 | RAM | BDOS entry jump (`CALL 0x0005`); word at 0x0006 = top of TPA |
| 0x0008 | 0x003F | 56 | RAM | RST vectors / interrupt area |
| 0x0040 | 0x004F | 16 | RAM | BIOS scratch |
| 0x0050 | 0x005B | 12 | RAM | reserved |
| 0x005C | 0x007F | 36 | RAM | default FCB (parsed from command tail) |
| 0x0080 | 0x00FF | 128 | RAM | default DMA buffer / command tail |
| 0x0100 | TPA top | ~55 KiB typ. | RAM | Transient Program Area: `.COM` image, data, BSS, stack (SP set by CCP) |
| TPA top | 0xFFFF | varies | RAM | CCP, BDOS, BIOS (machine-dependent) |

## Budgets

- Image: `.COM` loaded at 0x0100; code+data+BSS+stack must fit below
  TPA top (read at runtime from 0x0006 if a title needs the bound).
- Stack: provided by CCP at entry; crt0 does not switch stacks.

Source: CP/M 2.2 Interface Guide (page-zero layout, TPA, FCB/DMA).
