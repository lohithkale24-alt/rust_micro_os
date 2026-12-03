use super::outb;

#[repr(C)]
pub struct Registers {
    pub ds: u32,
    pub edi: u32,
    pub esi: u32,
    pub ebp: u32,
    pub esp: u32,
    pub ebx: u32,
    pub edx: u32,
    pub ecx: u32,
    pub eax: u32,
    pub int_no: u32,
    pub err_code: u32,
    pub eip: u32,
    pub cs: u32,
    pub eflags: u32,
    pub useresp: u32,
    pub ss: u32,
}

pub type IsrHandler = fn(&Registers);

static mut INTERRUPT_HANDLERS: [Option<IsrHandler>; 256] = [None; 256];

pub fn init() {
    unsafe {
        for h in INTERRUPT_HANDLERS.iter_mut() {
            *h = None;
        }
    }
}

pub fn register_handler(n: u8, handler: IsrHandler) {
    unsafe {
        INTERRUPT_HANDLERS[n as usize] = Some(handler);
    }
}

#[no_mangle]
pub extern "C" fn isr_handler(regs: &Registers) {
    unsafe {
        if let Some(handler) = INTERRUPT_HANDLERS[regs.int_no as usize] {
            handler(regs);
        }
    }
}

#[no_mangle]
pub extern "C" fn irq_handler(regs: &Registers) {
    unsafe {
        if regs.int_no >= 40 {
            outb(0xA0, 0x20);
        }
        outb(0x20, 0x20);

        if let Some(handler) = INTERRUPT_HANDLERS[regs.int_no as usize] {
            handler(regs);
        }
    }
}
