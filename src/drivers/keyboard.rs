use core::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use crate::arch::{inb, isr, pic};

pub const KEY_UP: u8 = 0x80;
pub const KEY_DOWN: u8 = 0x81;
pub const KEY_LEFT: u8 = 0x82;
pub const KEY_RIGHT: u8 = 0x83;

const KBD_BUF_SIZE: usize = 256;
static mut KBD_BUFFER: [u8; KBD_BUF_SIZE] = [0; KBD_BUF_SIZE];
static KBD_HEAD: AtomicUsize = AtomicUsize::new(0);
static KBD_TAIL: AtomicUsize = AtomicUsize::new(0);

static SHIFT_PRESSED: AtomicBool = AtomicBool::new(false);
static CTRL_PRESSED: AtomicBool = AtomicBool::new(false);
static CAPS_LOCK: AtomicBool = AtomicBool::new(false);
static EXTENDED_NEXT: AtomicBool = AtomicBool::new(false);

static KBD_US_LOWER: [u8; 128] = [
    0, 27, b'1', b'2', b'3', b'4', b'5', b'6', b'7', b'8', b'9', b'0', b'-', b'=', b'\x08',
    b'\t', b'q', b'w', b'e', b'r', b't', b'y', b'u', b'i', b'o', b'p', b'[', b']', b'\n',
    0, b'a', b's', b'd', b'f', b'g', b'h', b'j', b'k', b'l', b';', b'\'', b'`',
    0, b'\\', b'z', b'x', b'c', b'v', b'b', b'n', b'm', b',', b'.', b'/',
    0, b'*', 0, b' ', 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, b'-', 0, 0, 0, b'+',
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0,
];

static KBD_US_UPPER: [u8; 128] = [
    0, 27, b'!', b'@', b'#', b'$', b'%', b'^', b'&', b'*', b'(', b')', b'_', b'+', b'\x08',
    b'\t', b'Q', b'W', b'E', b'R', b'T', b'Y', b'U', b'I', b'O', b'P', b'{', b'}', b'\n',
    0, b'A', b'S', b'D', b'F', b'G', b'H', b'J', b'K', b'L', b':', b'"', b'~',
    0, b'|', b'Z', b'X', b'C', b'V', b'B', b'N', b'M', b'<', b'>', b'?',
    0, b'*', 0, b' ', 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, b'-', 0, 0, 0, b'+',
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0,
];

fn keyboard_callback(_regs: &isr::Registers) {
    let scancode = unsafe { inb(0x60) };

    if scancode == 0xE0 {
        EXTENDED_NEXT.store(true, Ordering::Relaxed);
        return;
    }

    let is_ext = EXTENDED_NEXT.swap(false, Ordering::Relaxed);

    if (scancode & 0x80) != 0 {
        let released = scancode & 0x7F;
        if !is_ext {
            if released == 0x2A || released == 0x36 {
                SHIFT_PRESSED.store(false, Ordering::Relaxed);
            } else if released == 0x1D {
                CTRL_PRESSED.store(false, Ordering::Relaxed);
            }
        }
        return;
    }

    if !is_ext {
        if scancode == 0x2A || scancode == 0x36 {
            SHIFT_PRESSED.store(true, Ordering::Relaxed);
            return;
        }
        if scancode == 0x1D {
            CTRL_PRESSED.store(true, Ordering::Relaxed);
            return;
        }
        if scancode == 0x3A {
            let cur = CAPS_LOCK.load(Ordering::Relaxed);
            CAPS_LOCK.store(!cur, Ordering::Relaxed);
            return;
        }
    }

    let ch = match scancode {
        0x48 => KEY_UP,
        0x50 => KEY_DOWN,
        0x4B => KEY_LEFT,
        0x4D => KEY_RIGHT,
        _ if !is_ext => {
            let shift = SHIFT_PRESSED.load(Ordering::Relaxed) ^ CAPS_LOCK.load(Ordering::Relaxed);
            if shift {
                KBD_US_UPPER[scancode as usize]
            } else {
                KBD_US_LOWER[scancode as usize]
            }
        }
        0x1C => b'\n',
        0x35 => b'/',
        _ => 0,
    };

    if ch != 0 {
        let head = KBD_HEAD.load(Ordering::Relaxed);
        let tail = KBD_TAIL.load(Ordering::Acquire);
        let next = (head + 1) % KBD_BUF_SIZE;
        if next != tail {
            unsafe {
                KBD_BUFFER[head] = ch;
            }
            KBD_HEAD.store(next, Ordering::Release);
        }
    }
}

pub fn init() {
    isr::register_handler(33, keyboard_callback);
    pic::clear_mask(1);
}

#[inline]
pub fn has_key() -> bool {
    KBD_HEAD.load(Ordering::Acquire) != KBD_TAIL.load(Ordering::Acquire)
}

pub fn getchar() -> Option<u8> {
    let head = KBD_HEAD.load(Ordering::Acquire);
    let tail = KBD_TAIL.load(Ordering::Relaxed);
    if head == tail {
        return None;
    }
    let ch = unsafe { KBD_BUFFER[tail] };
    KBD_TAIL.store((tail + 1) % KBD_BUF_SIZE, Ordering::Release);
    Some(ch)
}
