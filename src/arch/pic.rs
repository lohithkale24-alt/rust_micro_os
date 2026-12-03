use super::{inb, io_wait, outb};

const PIC1_CMD: u16 = 0x20;
const PIC1_DATA: u16 = 0x21;
const PIC2_CMD: u16 = 0xA0;
const PIC2_DATA: u16 = 0xA1;
const PIC_EOI: u8 = 0x20;

pub fn remap(offset1: u8, offset2: u8) {
    unsafe {
        let a1 = inb(PIC1_DATA);
        let a2 = inb(PIC2_DATA);

        outb(PIC1_CMD, 0x11);
        io_wait();
        outb(PIC2_CMD, 0x11);
        io_wait();

        outb(PIC1_DATA, offset1);
        io_wait();
        outb(PIC2_DATA, offset2);
        io_wait();

        outb(PIC1_DATA, 4);
        io_wait();
        outb(PIC2_DATA, 2);
        io_wait();

        outb(PIC1_DATA, 0x01);
        io_wait();
        outb(PIC2_DATA, 0x01);
        io_wait();

        outb(PIC1_DATA, a1);
        outb(PIC2_DATA, a2);
    }
}

pub fn send_eoi(irq: u8) {
    unsafe {
        if irq >= 8 {
            outb(PIC2_CMD, PIC_EOI);
        }
        outb(PIC1_CMD, PIC_EOI);
    }
}

pub fn clear_mask(mut irq: u8) {
    unsafe {
        let port = if irq < 8 {
            PIC1_DATA
        } else {
            irq -= 8;
            PIC2_DATA
        };
        let value = inb(port) & !(1 << irq);
        outb(port, value);
    }
}

pub fn set_mask(mut irq: u8) {
    unsafe {
        let port = if irq < 8 {
            PIC1_DATA
        } else {
            irq -= 8;
            PIC2_DATA
        };
        let value = inb(port) | (1 << irq);
        outb(port, value);
    }
}
