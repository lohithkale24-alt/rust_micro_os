use core::sync::atomic::{AtomicU32, Ordering};
use super::{hlt, isr, outb, pic};

static TIMER_TICKS: AtomicU32 = AtomicU32::new(0);

fn timer_callback(_regs: &isr::Registers) {
    TIMER_TICKS.fetch_add(1, Ordering::Relaxed);
}

pub fn init(frequency: u32) {
    isr::register_handler(32, timer_callback);

    let divisor = 1_193_180 / frequency.max(1);
    unsafe {
        outb(0x43, 0x36);
        outb(0x40, (divisor & 0xFF) as u8);
        outb(0x40, ((divisor >> 8) & 0xFF) as u8);
    }
    pic::clear_mask(0);
}

#[inline]
pub fn ticks() -> u32 {
    TIMER_TICKS.load(Ordering::Relaxed)
}

#[inline]
pub fn uptime_sec() -> u32 {
    ticks() / 100
}

pub fn sleep_ms(ms: u32) {
    let target = ticks().wrapping_add((ms + 9) / 10);
    while (ticks() as i32 - target as i32) < 0 {
        unsafe {
            hlt();
        }
    }
}
