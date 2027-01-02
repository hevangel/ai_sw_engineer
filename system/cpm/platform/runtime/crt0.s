    .section .text.entry,"ax",@progbits
    .globl _entry
_entry:
    ; clear BSS
    ld hl, __bss_start
    ld de, __bss_end
    or a
    sbc hl, de
    jr z, 1f
    ld hl, __bss_start
    ld (hl), 0
    ld de, __bss_start + 1
    ld bc, __bss_size - 1
    ldir
1:
    call _rust_main
    ld c, 0
    call 0x0005
    halt

    .section .text,"ax",@progbits
    .globl _bdos
_bdos:
    ; sdcccall(1): HL=func, DE=arg, return HL
    ld c, l
    call 0x0005
    ret
