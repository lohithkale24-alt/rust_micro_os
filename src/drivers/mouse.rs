use crate::arch::{inb, isr, outb, pic};
use super::graphics;

pub struct MouseState {
    pub x: i32,
    pub y: i32,
    pub left_button: bool,
    pub right_button: bool,
    pub middle_button: bool,
    pub left_clicked: bool,
    pub right_clicked: bool,
}

static mut MOUSE: MouseState = MouseState {
    x: 512,
    y: 384,
    left_button: false,
    right_button: false,
    middle_button: false,
    left_clicked: false,
    right_clicked: false,
};

static mut MAX_X: i32 = 1024;
static mut MAX_Y: i32 = 768;
static mut CYCLE: u8 = 0;
static mut BYTES: [i8; 3] = [0; 3];

unsafe fn mouse_wait(kind: u8) {
    let mut timeout = 100_000u32;
    if kind == 0 {
        while timeout > 0 {
            if (inb(0x64) & 1) == 1 {
                return;
            }
            timeout -= 1;
        }
    } else {
        while timeout > 0 {
            if (inb(0x64) & 2) == 0 {
                return;
            }
            timeout -= 1;
        }
    }
}

unsafe fn mouse_write(val: u8) {
    mouse_wait(1);
    outb(0x64, 0xD4);
    mouse_wait(1);
    outb(0x60, val);
}

unsafe fn mouse_read() -> u8 {
    mouse_wait(0);
    inb(0x60)
}

fn mouse_callback(_regs: &isr::Registers) {
    unsafe {
        let status = inb(0x64);
        if (status & 0x20) == 0 {
            return;
        }
        let b = inb(0x60);

        match CYCLE {
            0 => {
                if (b & 0x08) == 0x08 {
                    BYTES[0] = b as i8;
                    CYCLE = 1;
                }
            }
            1 => {
                BYTES[1] = b as i8;
                CYCLE = 2;
            }
            _ => {
                BYTES[2] = b as i8;
                CYCLE = 0;

                let flags = BYTES[0] as u8;
                let mut dx = BYTES[1] as i32;
                let mut dy = BYTES[2] as i32;

                if (flags & 0x10) != 0 {
                    dx |= !0xFF;
                }
                if (flags & 0x20) != 0 {
                    dy |= !0xFF;
                }

                MOUSE.x = (MOUSE.x + dx).clamp(0, MAX_X - 1);
                MOUSE.y = (MOUSE.y - dy).clamp(0, MAX_Y - 1);

                let prev_left = MOUSE.left_button;
                let prev_right = MOUSE.right_button;

                MOUSE.left_button = (flags & 0x01) != 0;
                MOUSE.right_button = (flags & 0x02) != 0;
                MOUSE.middle_button = (flags & 0x04) != 0;

                if !prev_left && MOUSE.left_button {
                    MOUSE.left_clicked = true;
                }
                if !prev_right && MOUSE.right_button {
                    MOUSE.right_clicked = true;
                }
            }
        }
    }
}

pub fn init(max_x: i32, max_y: i32) {
    unsafe {
        MAX_X = max_x;
        MAX_Y = max_y;
        MOUSE.x = max_x / 2;
        MOUSE.y = max_y / 2;
        MOUSE.left_button = false;
        MOUSE.right_button = false;
        MOUSE.middle_button = false;
        MOUSE.left_clicked = false;
        MOUSE.right_clicked = false;

        mouse_wait(1);
        outb(0x64, 0xA8);

        mouse_wait(1);
        outb(0x64, 0x20);
        let mut status = mouse_read();
        status |= 0x02;
        status &= !0x20;

        mouse_wait(1);
        outb(0x64, 0x60);
        mouse_wait(1);
        outb(0x60, status);

        mouse_write(0xF6);
        let _ = mouse_read();

        mouse_write(0xF4);
        let _ = mouse_read();
    }

    isr::register_handler(44, mouse_callback);
    pic::clear_mask(12);
    pic::clear_mask(2);
}

pub fn snapshot_and_consume_clicks() -> (i32, i32, bool, bool, bool) {
    unsafe {
        crate::arch::cli();
        let x = MOUSE.x;
        let y = MOUSE.y;
        let lb = MOUSE.left_button;
        let lc = MOUSE.left_clicked;
        let rc = MOUSE.right_clicked;
        MOUSE.left_clicked = false;
        MOUSE.right_clicked = false;
        crate::arch::sti();
        (x, y, lb, lc, rc)
    }
}

static CURSOR_SHAPE: [&[u8; 16]; 16] = [
    b"X               ",
    b"XX              ",
    b"X.X             ",
    b"X..X            ",
    b"X...X           ",
    b"X....X          ",
    b"X.....X         ",
    b"X......X        ",
    b"X.......X       ",
    b"X........X      ",
    b"X.....XXXXX     ",
    b"X..X..X         ",
    b"X.X X..X        ",
    b"XX   X..X       ",
    b"X     X..X      ",
    b"       XX       ",
];

pub fn draw_cursor() {
    let (mx, my) = unsafe { (MOUSE.x, MOUSE.y) };
    for (r, row) in CURSOR_SHAPE.iter().enumerate() {
        for (c, &ch) in row.iter().enumerate() {
            if ch == b'X' {
                graphics::putpixel(mx + c as i32, my + r as i32, graphics::COLOR_BLACK);
            } else if ch == b'.' {
                graphics::putpixel(mx + c as i32, my + r as i32, graphics::COLOR_WHITE);
            }
        }
    }
}
