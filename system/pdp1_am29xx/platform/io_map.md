# pdp1_am29xx I/O map

IOT is opcode 35: device = bits 12–17 (`IR & 077`), pulse = bits 6–11,
completion-pulse bit = 04000, wait bit = 010000. A completion pulse is
requested when exactly one of the wait and completion bits is set.

| Device (octal) | Mnemonics | Behaviour in the emulator |
|---|---|---|
| 01 / 02 | `rpa`, `rpb` | read one frame / one binary word (three channel-8 frames); with a completion pulse the data goes to IO at once, without it the reader flag (status bit 1) is set and a break requested |
| 30 | `rrb` | IO ← reader buffer, clear the reader flag |
| 03 | `tyo` | print IO bits 12–17 (FIO-DEC) |
| 04 | `tyi` | IO ← keyboard code, clear the keyboard flag (status bit 3); each key sets program flag 1 and requests a break |
| 05 / 06 | `ppa`, `ppb` | punch IO bits 10–17 / IO bits 0–5 with channel 8 |
| 07 | `dpy` | Type 30 point: x = AC bits 0–9, y = IO bits 0–9 (one's complement, centre origin), intensity from the pulse bits; light pen sets program flag 3 |
| 11 | — | Spacewar! control boxes into IO |
| 33 | `cks` | check status into IO (SIMH bit positions) |
| 54 / 55 / 56 | `lsm`, `esm`, `cbs` | sequence break off / on / clear |
| 74 | `eem`, `lem` | extend mode on / off (IR bit 6) |

Devices not listed (drums, DECtape, line printer, clock, 16-channel break)
halt the emulator as illegal; see `emulator/spec/spec.md`.
