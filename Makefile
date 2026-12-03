TARGET := x86_64-unknown-none
BUILD_DIR := build
ISO_DIR := $(BUILD_DIR)/isofiles
KERNEL := $(BUILD_DIR)/kernel.elf
ISO := $(BUILD_DIR)/potato.iso

BOOT_ASM := src/arch/x86_64/boot.S
BOOT_OBJ := $(BUILD_DIR)/boot.o
RUST_LIB := target/$(TARGET)/release/libpotato.a

AS := as
LD := ld
CARGO := $(shell which cargo 2>/dev/null || echo $(HOME)/.cargo/bin/cargo)

.PHONY: all iso run clean

all: iso

$(BUILD_DIR):
	mkdir -p $(BUILD_DIR)

$(BOOT_OBJ): $(BOOT_ASM) | $(BUILD_DIR)
	$(AS) --64 $(BOOT_ASM) -o $(BOOT_OBJ)

RUST_SRCS := $(wildcard src/*.rs)

$(RUST_LIB): $(RUST_SRCS) Cargo.toml
	$(CARGO) build --release --target $(TARGET)

$(KERNEL): $(BOOT_OBJ) $(RUST_LIB) linker.ld
	$(LD) -z max-page-size=0x1000 -T linker.ld -o $(KERNEL) $(BOOT_OBJ) $(RUST_LIB)
	grub-file --is-x86-multiboot2 $(KERNEL)

iso: $(KERNEL) iso/boot/grub/grub.cfg
	rm -rf $(ISO_DIR)
	mkdir -p $(ISO_DIR)/boot/grub
	cp $(KERNEL) $(ISO_DIR)/boot/kernel.elf
	cp iso/boot/grub/grub.cfg $(ISO_DIR)/boot/grub/grub.cfg
	grub-mkrescue -o $(ISO) $(ISO_DIR)

run: iso
	qemu-system-x86_64 -cdrom $(ISO)

clean:
	rm -rf $(BUILD_DIR) target
