ENTRY(_start)

SECTIONS
{
    /* Load kernel at 1 MiB */
    . = 1M;

    .boot ALIGN(4K) :
    {
        /* Multiboot2 header must be within the first 32 KiB of the kernel image */
        KEEP(*(.multiboot_header))
        *(.boot.text)
    }

    .text ALIGN(4K) :
    {
        *(.text .text.*)
    }

    .rodata ALIGN(4K) :
    {
        *(.rodata .rodata.*)
    }

    .data ALIGN(4K) :
    {
        *(.data .data.*)
    }

    .bss ALIGN(4K) :
    {
        *(COMMON)
        *(.bss .bss.*)
    }

    /DISCARD/ :
    {
        *(.eh_frame)
        *(.comment)
        *(.note.*)
    }
}
