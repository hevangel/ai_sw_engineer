/* CP/M 2.2 .COM: loaded at 0x0100 in the TPA, stack provided by CCP. */
ENTRY(_entry)
SECTIONS {
  . = 0x0100;
  .text : { *(.text.entry) *(.text*) *(.rodata*) }
  .data : { *(.data*) }
  .bss : {
    __bss_start = .;
    *(.bss*) *(COMMON)
    __bss_end = .;
  }
  __bss_size = __bss_end - __bss_start;
  /DISCARD/ : { *(.comment) *(.eh_frame*) }
}
