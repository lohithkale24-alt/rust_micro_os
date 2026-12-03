#![no_std]
#![no_main]
#![allow(static_mut_refs)]

extern crate alloc;

pub mod apps;
pub mod arch;
pub mod drivers;
pub mod fs;
pub mod games;
pub mod gui;
pub mod mem;
pub mod net;

use core::panic::PanicInfo;
use arch::{gdt, hlt, idt, isr, pic, sti, timer, MultibootInfo};
use drivers::{e1000, graphics, keyboard, mouse, pci};

#[panic_handler]
fn panic(_info: &PanicInfo) -> ! {
    unsafe {
        arch::cli();
        loop {
            hlt();
        }
    }
}

#[no_mangle]
pub extern "C" fn kmain(_magic: u32, mbi: *const MultibootInfo) -> ! {
    gdt::init();
    idt::init();
    pic::remap(32, 40);
    isr::init();

    unsafe {
        mem::init(0x0100_0000, 16 * 1024 * 1024);
    }

    timer::init(100);
    keyboard::init();
    graphics::init(mbi);
    mouse::init(graphics::width() as i32, graphics::height() as i32);

    unsafe {
        sti();
    }

    pci::scan();
    let nic = pci::find_device(e1000::E1000_VENDOR_INTEL, e1000::E1000_DEV_82540EM)
        .or_else(|| pci::find_device(e1000::E1000_VENDOR_INTEL, e1000::E1000_DEV_82545EM))
        .or_else(|| pci::find_device(e1000::E1000_VENDOR_INTEL, e1000::E1000_DEV_82543GC));

    if let Some(dev) = nic {
        e1000::init(&dev);
    }

    net::init();
    fs::init();
    gui::init();
    apps::sysinfo_open();
    apps::terminal_open();

    loop {
        net::poll();

        while let Some(key) = keyboard::getchar() {
            gui::handle_keyboard(key);
        }

        gui::handle_mouse();
        gui::render_all();

        unsafe {
            hlt();
        }
    }
}
