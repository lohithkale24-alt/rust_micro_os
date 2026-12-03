use core::arch::asm;
use crate::arch::{MultibootInfo, MULTIBOOT_INFO_FRAMEBUFFER};
use super::font::FONT_BITMAP;

pub const COLOR_BLACK: u32 = 0x0000_0000;
pub const COLOR_WHITE: u32 = 0x00FF_FFFF;
pub const COLOR_RED: u32 = 0x00FF_3B30;
pub const COLOR_GREEN: u32 = 0x0034_C759;
pub const COLOR_BLUE: u32 = 0x0000_7AFF;
pub const COLOR_YELLOW: u32 = 0x00FF_CC00;
pub const COLOR_ORANGE: u32 = 0x00FF_9500;
pub const COLOR_PURPLE: u32 = 0x00AF_52DE;
pub const COLOR_GRAY: u32 = 0x008E_8E93;
pub const COLOR_LIGHT_GRAY: u32 = 0x00D1_D1D6;
pub const COLOR_DARK_GRAY: u32 = 0x001C_1C1E;
pub const COLOR_NAVY: u32 = 0x000A_192F;
pub const COLOR_CYAN: u32 = 0x0032_ADE6;
pub const COLOR_TEAL: u32 = 0x0030_B0C7;
pub const COLOR_WINDOW_BG: u32 = 0x00F2_F2F7;
pub const COLOR_WINDOW_BAR: u32 = 0x001A_2634;
pub const COLOR_TASKBAR: u32 = 0x0010_1820;
pub const COLOR_ACCENT: u32 = 0x0000_80FF;

pub struct Framebuffer {
    pub vram: *mut u32,
    pub width: u32,
    pub height: u32,
    pub pitch: u32,
    pub bpp: u8,
}

static mut BACKBUFFER: [u32; 1024 * 768] = [0; 1024 * 768];
static mut FB: Framebuffer = Framebuffer {
    vram: 0xE000_0000 as *mut u32,
    width: 1024,
    height: 768,
    pitch: 1024 * 4,
    bpp: 32,
};

#[inline(always)]
unsafe fn fast_fill_u32(dst: *mut u32, val: u32, count: usize) {
    if count == 0 {
        return;
    }
    asm!(
        "cld",
        "rep stosd",
        inout("edi") dst => _,
        inout("ecx") count => _,
        in("eax") val,
        options(nostack, preserves_flags)
    );
}

#[inline(always)]
unsafe fn fast_copy_u32(dst: *mut u32, src: *const u32, count: usize) {
    if count == 0 {
        return;
    }
    core::ptr::copy_nonoverlapping(src, dst, count);
}

pub fn init(mbi: *const MultibootInfo) {
    unsafe {
        if !mbi.is_null() {
            let info = *mbi;
            if (info.flags & MULTIBOOT_INFO_FRAMEBUFFER) != 0 && info.framebuffer_addr != 0 {
                FB.vram = (info.framebuffer_addr as u32) as *mut u32;
                FB.width = info.framebuffer_width.min(1024);
                FB.height = info.framebuffer_height.min(768);
                FB.pitch = info.framebuffer_pitch;
                FB.bpp = info.framebuffer_bpp;
            }
        }
        clear(COLOR_NAVY);
        flip();
    }
}

#[inline]
pub fn width() -> u32 {
    unsafe { FB.width }
}

#[inline]
pub fn height() -> u32 {
    unsafe { FB.height }
}

pub fn flip() {
    unsafe {
        let w = FB.width as usize;
        let h = FB.height as usize;
        let pitch_dwords = (FB.pitch as usize) / 4;
        if pitch_dwords == w {
            fast_copy_u32(FB.vram, BACKBUFFER.as_ptr(), w * h);
        } else {
            for y in 0..h {
                fast_copy_u32(FB.vram.add(y * pitch_dwords), BACKBUFFER.as_ptr().add(y * w), w);
            }
        }
    }
}

pub fn clear(color: u32) {
    unsafe {
        let total = (FB.width as usize) * (FB.height as usize);
        fast_fill_u32(BACKBUFFER.as_mut_ptr(), color, total);
    }
}

#[inline(always)]
pub fn putpixel(x: i32, y: i32, color: u32) {
    unsafe {
        let w = FB.width as i32;
        let h = FB.height as i32;
        if x >= 0 && x < w && y >= 0 && y < h {
            *BACKBUFFER.as_mut_ptr().add((y * w + x) as usize) = color;
        }
    }
}

pub fn draw_line(mut x0: i32, mut y0: i32, x1: i32, y1: i32, color: u32) {
    let dx = (x1 - x0).abs();
    let dy = (y1 - y0).abs();
    let sx = if x0 < x1 { 1 } else { -1 };
    let sy = if y0 < y1 { 1 } else { -1 };
    let mut err = dx - dy;

    loop {
        putpixel(x0, y0, color);
        if x0 == x1 && y0 == y1 {
            break;
        }
        let e2 = 2 * err;
        if e2 > -dy {
            err -= dy;
            x0 += sx;
        }
        if e2 < dx {
            err += dx;
            y0 += sy;
        }
    }
}

pub fn draw_rect(x: i32, y: i32, w: i32, h: i32, color: u32) {
    if w <= 0 || h <= 0 {
        return;
    }
    fill_rect(x, y, w, 1, color);
    fill_rect(x, y + h - 1, w, 1, color);
    fill_rect(x, y, 1, h, color);
    fill_rect(x + w - 1, y, 1, h, color);
}

pub fn fill_rect(mut x: i32, mut y: i32, mut w: i32, mut h: i32, color: u32) {
    unsafe {
        let fbw = FB.width as i32;
        let fbh = FB.height as i32;
        if x < 0 { w += x; x = 0; }
        if y < 0 { h += y; y = 0; }
        if x + w > fbw { w = fbw - x; }
        if y + h > fbh { h = fbh - y; }
        if w <= 0 || h <= 0 {
            return;
        }

        let base = BACKBUFFER.as_mut_ptr();
        for j in 0..h {
            let row = base.add(((y + j) * fbw + x) as usize);
            fast_fill_u32(row, color, w as usize);
        }
    }
}

pub fn fill_circle(xc: i32, yc: i32, r: i32, color: u32) {
    let r2 = r * r;
    for y in -r..=r {
        for x in -r..=r {
            if x * x + y * y <= r2 {
                putpixel(xc + x, yc + y, color);
            }
        }
    }
}

pub fn draw_gradient_v(x: i32, y: i32, w: i32, h: i32, top_color: u32, bot_color: u32) {
    if h <= 0 || w <= 0 {
        return;
    }
    let r1 = ((top_color >> 16) & 0xFF) as i32;
    let g1 = ((top_color >> 8) & 0xFF) as i32;
    let b1 = (top_color & 0xFF) as i32;

    let r2 = ((bot_color >> 16) & 0xFF) as i32;
    let g2 = ((bot_color >> 8) & 0xFF) as i32;
    let b2 = (bot_color & 0xFF) as i32;

    unsafe {
        let fbw = FB.width as i32;
        let fbh = FB.height as i32;
        let cx = x.max(0);
        let cw = (x + w).min(fbw) - cx;
        if cw <= 0 {
            return;
        }
        let base = BACKBUFFER.as_mut_ptr();

        for j in 0..h {
            let py = y + j;
            if py < 0 || py >= fbh {
                continue;
            }
            let r = (r1 + ((r2 - r1) * j) / h) as u32;
            let g = (g1 + ((g2 - g1) * j) / h) as u32;
            let b = (b1 + ((b2 - b1) * j) / h) as u32;
            let col = (r << 16) | (g << 8) | b;
            let row = base.add((py * fbw + cx) as usize);
            fast_fill_u32(row, col, cw as usize);
        }
    }
}

#[inline]
pub fn draw_char(x: i32, y: i32, c: u8, color: u32, bg_color: u32, transparent: bool) {
    let glyph = &FONT_BITMAP[c as usize];
    for (row, &bits) in glyph.iter().enumerate() {
        let py = y + row as i32;
        if bits == 0 && transparent {
            continue;
        }
        for col in 0..8 {
            if (bits & (0x80 >> col)) != 0 {
                putpixel(x + col, py, color);
            } else if !transparent {
                putpixel(x + col, py, bg_color);
            }
        }
    }
}

pub fn draw_str(x: i32, y: i32, s: &str, color: u32, bg_color: u32, transparent: bool) {
    let mut cur_x = x;
    let mut cur_y = y;
    for b in s.bytes() {
        if b == b'\n' {
            cur_x = x;
            cur_y += 18;
        } else if b == b'\t' {
            cur_x += 32;
        } else {
            draw_char(cur_x, cur_y, b, color, bg_color, transparent);
            cur_x += 8;
        }
    }
}
