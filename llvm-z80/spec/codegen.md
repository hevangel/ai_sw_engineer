# Z80 codegen design (as built)

Backend: upstream llvm-z80, GlobalISel only (IRTranslator → legalizer →
RegBankSelect, single GPR bank → InstructionSelect → standard RA →
custom late passes: accumulator copies, push/pop spills, static frame
alloc, branch cleanup, pre-emit peephole). No SelectionDAG fallback;
abort on GlobalISel failure. Lineage: llvm-mos, including its core-LLVM
patches for narrow types.

Rust pipeline (the house avr-none route, as llvm-i8008):

1. `cargo +nightly rustc --target avr-none -Zbuild-std=core`, fat LTO,
   opt-level=z, panic=abort, `--emit=llvm-ir` — one whole-program module.
   avr-none is the closest stock target: little-endian, 16-bit pointers.
2. `rust/retarget_ir.py` rewrites triple/datalayout to
   `z80-unknown-none-elf` and drops code `addrspace(1)`; refuses AVR
   intrinsics, `__flash`/`progmem`, `addrspacecast`.
3. llvm-z80 `llc -O2 -function-sections` → object; asm stubs assembled
   with `clang --target=z80-unknown-none-elf`; `ld.lld` with the system
   linker script + `z80_rt.a`; `llvm-objcopy -O binary` for flat images.

Known limits: shadow registers not allocatable; no Z180/eZ80/Z80N/R800;
no I/O-port address space; young backend — pin releases, oracle per
title, report miscompiles upstream.
