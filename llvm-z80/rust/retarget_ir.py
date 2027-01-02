import re, sys
src = open(sys.argv[1]).read()
for tok in ("llvm.avr.", "__flash", "progmem", "addrspacecast"):
    if tok in src: sys.exit(f"REFUSED {tok}")
src = re.sub(r'target triple = "[^"]*"', 'target triple = "z80-unknown-none-elf"', src)
src = re.sub(r'target datalayout = "[^"]*"',
  'target datalayout = "e-m:o-p:16:8-i16:8-i32:8-i64:8-i128:8-f16:8-f32:8-f64:8-f128:8-ve-a:8-n8:16"', src)
src = src.replace(" addrspace(1)", "")
open(sys.argv[2], "w").write(src)
print("retargeted ok")
