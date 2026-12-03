# Makefile for LohithOS (100% Pure Rust Bare-Metal Kernel)
CARGO = cargo
OBJCOPY = llvm-objcopy

all: kernel.elf iso

kernel.elf:
	$(CARGO) build --release
	cp target/i686-unknown-none/release/lohithos kernel.elf
	$(OBJCOPY) -O binary kernel.elf kernel.bin

iso: kernel.elf
	cp kernel.elf iso/boot/kernel.elf
	grub-mkrescue -o lohithos.iso iso

clean:
	$(CARGO) clean
	rm -f kernel.elf kernel.bin lohithos.iso
