# Systems

One folder per historical machine. Each holds the machine's `platform/` (memory map, I/O, boot, linker script, runtime/HAL), a host Rust `emulator/` for complete-machine execution, and one subfolder per software title reimplemented in Rust. Working emulators: [Busicom 141-PF](busicom_141pf/emulator/README.md), the [IBM PC 5150](ibm_pc/emulator/README.md) (it boots the original BIOS and PC DOS 1.00, natively and [in the browser](ibm_pc/web/README.md)), the [Atari 400/800 first slice](atari_400_800/emulator/README.md) and the [DEC PDP-1](pdp1_am29xx/emulator/README.md) (it runs Spacewar! 3.1); emulators for the other listed systems remain planned.

| System | Year | CPU | LLVM backend | HW simulator in ai_hw_engineer | Software titles | Folder |
|---|---|---|---|---|---|---|
| Busicom 141-PF calculator | 1971 | Intel 4004 | `llvm-i4004` | `system/busicom_141pf` (4004/4001/4002/4003 RTL) | [firmware](busicom_141pf/firmware/) (M5: 4,095 B ROM, 42/42 on RTL and chips) | [busicom_141pf/](busicom_141pf/) |
| Micral N | 1973 | Intel 8008 | `llvm-i8008` | `system/micral_n` (8008 RTL; our Micral N harness in `platform/sim`) | [boot](micral_n/boot/) (241 B), [monitor](micral_n/monitor/) (2 KiB ROM, 7/7), [shooting_stars](micral_n/shooting_stars/) (4/4), [basic](micral_n/basic/) (SCELBAL, 10/10) | [micral_n/](micral_n/) |
| Apple II | 1977 | MOS 6502 | `llvm-mos6502` | `system/apple_ii` (in progress), `design/mos_6502` | — | planned |
| Atari 400/800 | 1979 | MOS 6502 (Atari "SALLY" 6502C) | `llvm-mos6502` | `design/mos_6502` (CPU only; whole machine planned, [ai_engineer#355](https://github.com/hevangel/ai_engineer/issues/355)) | — | [atari_400_800/](atari_400_800/) (emulator first slice: CPU passes Klaus Dormann via its bus; no video/audio/DMA yet) |
| Atari 2600 (VCS) | 1977 | MOS 6507 | `llvm-mos6502` | `design/mos_6502` (CPU only) | — | planned |
| IBM PC 5150 | 1981 | Intel 8088 | `llvm-i8086` | `system/ibm_pc`, `system/ibm_pc_xt_5160` | [CHKDSK](ibm_pc/chkdsk/README.md) (Rust, identical to the original on 24 test disks) | [ibm_pc/](ibm_pc/) (emulator boots the original BIOS and PC DOS 1.00 and matches the RTL; `llvm-i8086` has the assembler, disassembler, linker, a rustc `i8086-unknown-none` target and Rust programs; compiler profile in [ibm_pc/toolchain/](ibm_pc/toolchain/README.md)) |
| IBM PC XT 5160 | 1983 | Intel 8088 | `llvm-i8086` | `system/ibm_pc_xt_5160` (boots PC DOS 2.00) | [SORT](ibm_pc_xt_5160/sort/README.md), [FIND](ibm_pc_xt_5160/find/README.md), [COMP](ibm_pc_xt_5160/comp/README.md), [TREE](ibm_pc_xt_5160/tree/README.md), [MORE](ibm_pc_xt_5160/more/README.md), [CHKDSK 2.00](ibm_pc_xt_5160/chkdsk/README.md), [FORMAT](ibm_pc_xt_5160/format/README.md), [DISKCOPY](ibm_pc_xt_5160/diskcopy/README.md), [DISKCOMP](ibm_pc_xt_5160/diskcomp/README.md), [EDLIN](ibm_pc_xt_5160/edlin/README.md), [DEBUG](ibm_pc_xt_5160/debug/README.md), [ASSIGN](ibm_pc_xt_5160/assign/README.md), [PRINT](ibm_pc_xt_5160/print/README.md), [GRAPHICS](ibm_pc_xt_5160/graphics/README.md) (Rust, each identical to the original on all its cases (16, 22, 10, 9, 10, 15, 12, 7, 8, 14, 12, 8, 10, 11) on MartyPC and the Rust emulator) | [ibm_pc_xt_5160/](ibm_pc_xt_5160/) (compiler profile, ai_sw_engineer#59: reuses the 5150 toolchain; six images run on MartyPC's 5160 under the original XT BIOS and PC DOS 2.00) |
| DEC PDP-1 | 1959 | PDP-1 (18-bit; Am2901/Am2910 reconstruction in ai_hw_engineer) | `llvm-pdp1` (planned, gated on ai_engineer#185) | `system/pdp1_am29xx` (Am29xx RTL) | — (Spacewar! 3.1 runs as an original image) | [pdp1_am29xx/](pdp1_am29xx/) (emulator agrees with the RTL instruction by instruction and on Spacewar!'s 72,818 display points; paper-tape and FIO-DEC tools) |
| IBM PS/2 Model 30 | 1987 | Intel 8086 | `llvm-i8086` | — | — | [ibm_ps2_model30/](ibm_ps2_model30/) (compiler profile, ai_sw_engineer#60: six images run on 86Box's Model 30 under the original BIOS and PC DOS 3.30) |
| Commodore 64 | 1982 | MOS 6510 | `llvm-mos6502` | `design/mos_6502` (CPU only) | — | planned |
| Apple IIe | 1983 | MOS 6502 (65C02 from 1985 Enhanced IIe) | `llvm-mos6502` | `design/apple_iie_mmu`, `apple_iie_iou`, `apple_iie_pal` | — | planned |
| CP/M 2.2 | 1979 (CP/M 1.0: 1974) | Zilog Z80 | `llvm-z80` | — (no CP/M machine; oracle is external/iz-cpm on iz80) | — (smoke program in llvm-z80/rust/smoke) | [cpm/](cpm/) (scaffolded 2027-01-01; Rust `.COM` spike-qualified on iz-cpm) |
| Nintendo Entertainment System | 1983 (Famicom) / 1985 (NES) | Ricoh 2A03 (6502 core, no decimal mode) | `llvm-mos6502` | `design/mos_6502` (CPU only) | — | planned |

Year sources: dates follow the [Computer History Museum timeline](https://www.computerhistory.org/timeline/computers/) and the system overview each `system/<name>/README.md` cites; month-level claims are made only in those READMEs with their sources. Where `ai_hw_engineer` has only a CPU core, the whole-machine oracle comes from a third-party emulator in `external/` until the machine is built there.

## Layout

```text
system/<system>/
├── README.md          — machine history, sources, CPU, memory, software list
├── emulator/          — host Rust system library, executable, spec and replay tests
├── platform/          — shared by every title on this machine
│   ├── README.md
│   ├── memory_map.md  — ROM/RAM/I/O address map and budgets
│   ├── io_map.md      — ports, soft switches, peripheral behavior
│   ├── link.ld        — linker script for the target image
│   └── runtime/       — crt0/reset vector, HAL implementation for the real machine
└── <software>/        — see _template/software/ and spec/repository.md
```

Create with `./scripts/new_system.sh <system> <chip>` and `./scripts/new_software.sh <system> <software>`.
