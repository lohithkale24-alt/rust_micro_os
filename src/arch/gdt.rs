use core::arch::global_asm;

#[repr(C, packed)]
#[derive(Clone, Copy)]
struct GdtEntry {
    limit_low: u16,
    base_low: u16,
    base_middle: u8,
    access: u8,
    granularity: u8,
    base_high: u8,
}

#[repr(C, packed)]
struct GdtPtr {
    limit: u16,
    base: u32,
}

static mut GDT: [GdtEntry; 5] = [GdtEntry {
    limit_low: 0,
    base_low: 0,
    base_middle: 0,
    access: 0,
    granularity: 0,
    base_high: 0,
}; 5];

#[no_mangle]
static mut g_gdt_ptr: GdtPtr = GdtPtr { limit: 0, base: 0 };

global_asm!(
    r#"
.section .text
.global gdt_flush
.extern g_gdt_ptr
gdt_flush:
    lgdt g_gdt_ptr
    mov $0x10, %ax
    mov %ax, %ds
    mov %ax, %es
    mov %ax, %fs
    mov %ax, %gs
    mov %ax, %ss
    ljmp $0x08, $.gdt_flush_done
.gdt_flush_done:
    ret
"#,
    options(att_syntax)
);

extern "C" {
    fn gdt_flush();
}

fn set_gate(num: usize, base: u32, limit: u32, access: u8, gran: u8) {
    unsafe {
        GDT[num] = GdtEntry {
            limit_low: (limit & 0xFFFF) as u16,
            base_low: (base & 0xFFFF) as u16,
            base_middle: ((base >> 16) & 0xFF) as u8,
            access,
            granularity: (((limit >> 16) & 0x0F) as u8) | (gran & 0xF0),
            base_high: ((base >> 24) & 0xFF) as u8,
        };
    }
}

pub fn init() {
    unsafe {
        g_gdt_ptr.limit = (core::mem::size_of::<GdtEntry>() * 5 - 1) as u16;
        g_gdt_ptr.base = core::ptr::addr_of!(GDT) as u32;

        set_gate(0, 0, 0, 0, 0);
        set_gate(1, 0, 0xFFFF_FFFF, 0x9A, 0xCF);
        set_gate(2, 0, 0xFFFF_FFFF, 0x92, 0xCF);
        set_gate(3, 0, 0xFFFF_FFFF, 0xFA, 0xCF);
        set_gate(4, 0, 0xFFFF_FFFF, 0xF2, 0xCF);

        gdt_flush();
    }
}
