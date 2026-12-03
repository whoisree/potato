.intel_syntax noprefix

.section .multiboot_header, "a"
.align 8
header_start:
    .long 0xE85250D6
    .long 0
    .long header_end - header_start
    .long -(0xE85250D6 + 0 + (header_end - header_start))

    /* framebuffer tag (1024x768x32) */
    .align 8
    .word 5
    .word 1
    .long 20
    .long 1024
    .long 768
    .long 32

    .align 8
    .word 0
    .word 0
    .long 8
header_end:

.section .boot.text, "ax"
.code32
.global _start
.extern kmain

_start:
    cli
    cld

    /* grub passes mb2 info in ebx; stash before cpuid clobbers it */
    mov esi, ebx
    mov esp, offset stack_top

    call check_cpuid
    call check_long_mode
    call setup_page_tables
    call enable_paging

    lgdt [gdt64_pointer]
    push 0x08
    push offset long_mode_start
    retf

check_cpuid:
    pushfd
    pop eax
    mov ecx, eax
    xor eax, 1 << 21
    push eax
    popfd
    pushfd
    pop eax
    push ecx
    popfd
    cmp eax, ecx
    je .no_cpuid
    ret
.no_cpuid:
    mov al, 'C'
    jmp boot_error

check_long_mode:
    mov eax, 0x80000000
    cpuid
    cmp eax, 0x80000001
    jb .no_long_mode

    mov eax, 0x80000001
    cpuid
    test edx, 1 << 29
    jz .no_long_mode
    ret
.no_long_mode:
    mov al, 'L'
    jmp boot_error

setup_page_tables:
    mov edi, offset p4_table
    xor eax, eax
    mov ecx, 6144
    rep stosd

    mov eax, offset p3_table
    or eax, 0b11
    mov [p4_table], eax

    /* identity map 4G so vbe framebuffer in high 32-bit mmio stays reachable */
    mov eax, offset p2_tables
    or eax, 0b11
    mov [p3_table + 0], eax
    add eax, 4096
    mov [p3_table + 8], eax
    add eax, 4096
    mov [p3_table + 16], eax
    add eax, 4096
    mov [p3_table + 24], eax

    xor ecx, ecx
.map_p2_loop:
    mov eax, 0x200000
    mul ecx
    or eax, 0b10000011
    mov [p2_tables + ecx * 8], eax
    mov [p2_tables + ecx * 8 + 4], edx
    inc ecx
    cmp ecx, 2048
    jne .map_p2_loop
    ret

enable_paging:
    mov eax, offset p4_table
    mov cr3, eax

    mov eax, cr4
    or eax, 1 << 5
    mov cr4, eax

    mov ecx, 0xC0000080
    rdmsr
    or eax, 1 << 8
    wrmsr

    mov eax, cr0
    or eax, 1 << 31
    mov cr0, eax
    ret

boot_error:
    mov dword ptr [0xB8000], 0x4F524F45
    mov dword ptr [0xB8004], 0x4F3A4F52
    mov dword ptr [0xB8008], 0x4F204F20
    mov byte  ptr [0xB800A], al
    hlt
    jmp boot_error

.code64
long_mode_start:
    mov ax, 0x10
    mov ds, ax
    mov es, ax
    mov fs, ax
    mov gs, ax
    mov ss, ax

    lea rsp, [rip + stack_top]
    mov edi, esi
    call kmain

.halt:
    cli
    hlt
    jmp .halt

.section .rodata
.align 8
gdt64:
    .quad 0
    .quad (1 << 41) | (1 << 43) | (1 << 44) | (1 << 47) | (1 << 53)
    .quad (1 << 41) | (1 << 44) | (1 << 47)
gdt64_end:

gdt64_pointer:
    .word gdt64_end - gdt64 - 1
    .quad gdt64

.section .bss
.align 4096
p4_table:
    .skip 4096
p3_table:
    .skip 4096
p2_tables:
    .skip 4096 * 4

.align 16
stack_bottom:
    .skip 65536
stack_top:

.section .note.GNU-stack,"",@progbits
