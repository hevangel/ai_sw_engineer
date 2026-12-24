# pdp1_am29xx emulator oracle

Expected output comes from the Am29xx RTL in `$AI_HW_ENGINEER/system/pdp1_am29xx`
(primary oracle), never from this emulator.

- `images/`: our own small test programs, as source (`.pdp1`, assembled
  with ai_hw_engineer's `scripts/pdp1asm.py`) and as RIM tapes made with
  `pdp1-tape hex2rim`. `tty.pdp1` is ai_hw_engineer's `tests/tty.pdp1`.
- `transcripts/`: `> hex` typed ASCII, `< hex` printed ASCII, `#`
  comments; `# image:` names the tape. Each file says how its expected
  output was produced.
- `spacewar_points.txt`: the Type 30 points the RTL plotted for Spacewar!
  3.1 with no player input (count, FNV-1a hash, first 64 points). The
  tape itself is not committed; see the catalog in `../../README.md`.
