/* The emulated board "mps2-an500": a Cortex-M7 with 4 MB at 0 and 4 MB at 0x20000000. */
ENTRY(reset)
MEMORY { CODE (rx) : ORIGIN = 0x00000000, LENGTH = 4M  RAM (rwx) : ORIGIN = 0x20000000, LENGTH = 4M }
_stack_top = ORIGIN(RAM) + LENGTH(RAM);
SECTIONS {
  .vectors : { KEEP(*(.vectors)) } > CODE
  .text : { *(.text .text.*) } > CODE
  .rodata : { *(.rodata .rodata.*) . = ALIGN(4); } > CODE
  .data : { _data = .; *(.data .data.*) . = ALIGN(4); _edata = .; } > RAM AT > CODE
  _data_load = LOADADDR(.data);
  .bss (NOLOAD) : { . = ALIGN(4); _bss = .; *(.bss .bss.*) . = ALIGN(4); _ebss = .; } > RAM
  /DISCARD/ : { *(.ARM.exidx*) *(.ARM.extab*) }
}
