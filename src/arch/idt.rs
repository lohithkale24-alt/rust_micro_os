use core::arch::global_asm;

#[repr(C, packed)]
#[derive(Clone, Copy)]
struct IdtEntry {
    base_low: u16,
    sel: u16,
    always0: u8,
    flags: u8,
    base_high: u16,
}

#[repr(C, packed)]
struct IdtPtr {
    limit: u16,
    base: u32,
}

static mut IDT: [IdtEntry; 256] = [IdtEntry {
    base_low: 0,
    sel: 0,
    always0: 0,
    flags: 0,
    base_high: 0,
}; 256];

#[no_mangle]
static mut g_idt_ptr: IdtPtr = IdtPtr { limit: 0, base: 0 };

global_asm!(
    r#"
.section .text

.macro ISR_NOERRCODE num
.global isr\num
isr\num:
    pushl $0
    pushl $\num
    jmp isr_common_stub
.endm

.macro ISR_ERRCODE num
.global isr\num
isr\num:
    pushl $\num
    jmp isr_common_stub
.endm

.macro IRQ num, irq_num
.global irq\num
irq\num:
    pushl $0
    pushl $\irq_num
    jmp irq_common_stub
.endm

ISR_NOERRCODE 0
ISR_NOERRCODE 1
ISR_NOERRCODE 2
ISR_NOERRCODE 3
ISR_NOERRCODE 4
ISR_NOERRCODE 5
ISR_NOERRCODE 6
ISR_NOERRCODE 7
ISR_ERRCODE   8
ISR_NOERRCODE 9
ISR_ERRCODE   10
ISR_ERRCODE   11
ISR_ERRCODE   12
ISR_ERRCODE   13
ISR_ERRCODE   14
ISR_NOERRCODE 15
ISR_NOERRCODE 16
ISR_ERRCODE   17
ISR_NOERRCODE 18
ISR_NOERRCODE 19
ISR_NOERRCODE 20
ISR_NOERRCODE 21
ISR_NOERRCODE 22
ISR_NOERRCODE 23
ISR_NOERRCODE 24
ISR_NOERRCODE 25
ISR_NOERRCODE 26
ISR_NOERRCODE 27
ISR_NOERRCODE 28
ISR_NOERRCODE 29
ISR_ERRCODE   30
ISR_NOERRCODE 31

IRQ 0, 32
IRQ 1, 33
IRQ 2, 34
IRQ 3, 35
IRQ 4, 36
IRQ 5, 37
IRQ 6, 38
IRQ 7, 39
IRQ 8, 40
IRQ 9, 41
IRQ 10, 42
IRQ 11, 43
IRQ 12, 44
IRQ 13, 45
IRQ 14, 46
IRQ 15, 47

.extern isr_handler
isr_common_stub:
    pusha
    mov %ds, %ax
    pushl %eax
    mov $0x10, %ax
    mov %ax, %ds
    mov %ax, %es
    mov %ax, %fs
    mov %ax, %gs

    pushl %esp
    call isr_handler
    addl $4, %esp

    popl %eax
    mov %ax, %ds
    mov %ax, %es
    mov %ax, %fs
    mov %ax, %gs
    popa
    addl $8, %esp
    iret

.extern irq_handler
irq_common_stub:
    pusha
    mov %ds, %ax
    pushl %eax
    mov $0x10, %ax
    mov %ax, %ds
    mov %ax, %es
    mov %ax, %fs
    mov %ax, %gs

    pushl %esp
    call irq_handler
    addl $4, %esp

    popl %eax
    mov %ax, %ds
    mov %ax, %es
    mov %ax, %fs
    mov %ax, %gs
    popa
    addl $8, %esp
    iret

.global idt_flush
.extern g_idt_ptr
idt_flush:
    lidt g_idt_ptr
    ret
"#,
    options(att_syntax)
);

extern "C" {
    fn idt_flush();
    fn isr0(); fn isr1(); fn isr2(); fn isr3();
    fn isr4(); fn isr5(); fn isr6(); fn isr7();
    fn isr8(); fn isr9(); fn isr10(); fn isr11();
    fn isr12(); fn isr13(); fn isr14(); fn isr15();
    fn isr16(); fn isr17(); fn isr18(); fn isr19();
    fn isr20(); fn isr21(); fn isr22(); fn isr23();
    fn isr24(); fn isr25(); fn isr26(); fn isr27();
    fn isr28(); fn isr29(); fn isr30(); fn isr31();
    fn irq0(); fn irq1(); fn irq2(); fn irq3();
    fn irq4(); fn irq5(); fn irq6(); fn irq7();
    fn irq8(); fn irq9(); fn irq10(); fn irq11();
    fn irq12(); fn irq13(); fn irq14(); fn irq15();
}

pub fn set_gate(num: u8, base: u32, sel: u16, flags: u8) {
    unsafe {
        IDT[num as usize] = IdtEntry {
            base_low: (base & 0xFFFF) as u16,
            sel,
            always0: 0,
            flags,
            base_high: ((base >> 16) & 0xFFFF) as u16,
        };
    }
}

pub fn init() {
    unsafe {
        g_idt_ptr.limit = (core::mem::size_of::<IdtEntry>() * 256 - 1) as u16;
        g_idt_ptr.base = core::ptr::addr_of!(IDT) as u32;

        let isrs: [unsafe extern "C" fn(); 32] = [
            isr0, isr1, isr2, isr3, isr4, isr5, isr6, isr7,
            isr8, isr9, isr10, isr11, isr12, isr13, isr14, isr15,
            isr16, isr17, isr18, isr19, isr20, isr21, isr22, isr23,
            isr24, isr25, isr26, isr27, isr28, isr29, isr30, isr31,
        ];
        for (i, &f) in isrs.iter().enumerate() {
            set_gate(i as u8, f as usize as u32, 0x08, 0x8E);
        }

        let irqs: [unsafe extern "C" fn(); 16] = [
            irq0, irq1, irq2, irq3, irq4, irq5, irq6, irq7,
            irq8, irq9, irq10, irq11, irq12, irq13, irq14, irq15,
        ];
        for (i, &f) in irqs.iter().enumerate() {
            set_gate((32 + i) as u8, f as usize as u32, 0x08, 0x8E);
        }

        idt_flush();
    }
}
