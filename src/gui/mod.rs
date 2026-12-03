use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use crate::arch::timer;
use crate::drivers::{graphics, mouse};
use crate::net;
use crate::{apps, games};

pub const TASKBAR_HEIGHT: i32 = 40;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum WindowState {
    Normal,
    Minimized,
    Closed,
}

pub type WinDrawFn = fn(&mut Window);
pub type WinClickFn = fn(&mut Window, i32, i32, bool);
pub type WinKeyFn = fn(&mut Window, u8);

pub struct Window {
    pub id: i32,
    pub title: String,
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub state: WindowState,
    pub is_focused: bool,
    pub is_dragging: bool,
    pub drag_off_x: i32,
    pub drag_off_y: i32,
    pub bg_color: u32,
    pub on_draw: Option<WinDrawFn>,
    pub on_click: Option<WinClickFn>,
    pub on_key: Option<WinKeyFn>,
}

struct DesktopIcon {
    x: i32,
    y: i32,
    label: &'static str,
    color: u32,
    sym: &'static str,
    on_launch: fn(),
}

fn launch_editor_default() {
    apps::editor_open("/docs/readme.txt");
}

static DESKTOP_ICONS: [DesktopIcon; 9] = [
    DesktopIcon { x: 30,  y: 30,  label: "My PC",       color: 0x0000_7AFF, sym: "C", on_launch: apps::sysinfo_open },
    DesktopIcon { x: 30,  y: 120, label: "Files",       color: 0x00FF_9500, sym: "F", on_launch: apps::filemanager_open },
    DesktopIcon { x: 30,  y: 210, label: "Terminal",    color: 0x0034_C759, sym: ">", on_launch: apps::terminal_open },
    DesktopIcon { x: 30,  y: 300, label: "Editor",      color: 0x00AF_52DE, sym: "E", on_launch: launch_editor_default },
    DesktopIcon { x: 30,  y: 390, label: "Calculator",  color: 0x00FF_2D55, sym: "=", on_launch: apps::calculator_open },
    DesktopIcon { x: 30,  y: 480, label: "Net Ping",    color: 0x0058_56D6, sym: "@", on_launch: apps::ping_open },
    DesktopIcon { x: 120, y: 30,  label: "Snake Game",  color: 0x0030_B0C7, sym: "S", on_launch: games::snake_open },
    DesktopIcon { x: 120, y: 120, label: "Snakes&Ladd", color: 0x00FF_CC00, sym: "L", on_launch: games::snakes_ladders_open },
    DesktopIcon { x: 120, y: 210, label: "Speed Car",   color: 0x00FF_3B30, sym: "R", on_launch: games::car_racer_open },
];

static mut WINDOWS: Option<Vec<Window>> = None;
static mut FOCUSED_IDX: Option<usize> = None;
static mut NEXT_WIN_ID: i32 = 1;
static mut START_MENU_OPEN: bool = false;

fn windows_mut() -> &'static mut Vec<Window> {
    unsafe {
        if WINDOWS.is_none() {
            WINDOWS = Some(Vec::new());
        }
        WINDOWS.as_mut().unwrap()
    }
}

pub fn init() {
    unsafe {
        WINDOWS = Some(Vec::new());
        FOCUSED_IDX = None;
        NEXT_WIN_ID = 1;
        START_MENU_OPEN = false;
    }
}

fn bring_to_front(idx: usize) -> usize {
    let wins = windows_mut();
    if idx >= wins.len() {
        return idx;
    }
    let w = wins.remove(idx);
    wins.push(w);
    let top = wins.len() - 1;
    for (i, item) in wins.iter_mut().enumerate() {
        item.is_focused = i == top;
    }
    unsafe {
        FOCUSED_IDX = Some(top);
    }
    top
}

pub fn create_window(
    title: &str,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    on_draw: WinDrawFn,
) -> &'static mut Window {
    let wins = windows_mut();
    if let Some(pos) = wins.iter().position(|w| w.title == title && w.state != WindowState::Closed) {
        wins[pos].state = WindowState::Normal;
        let top = bring_to_front(pos);
        return &mut wins[top];
    }

    let id = unsafe {
        let cur = NEXT_WIN_ID;
        NEXT_WIN_ID += 1;
        cur
    };

    for w in wins.iter_mut() {
        w.is_focused = false;
    }

    wins.push(Window {
        id,
        title: String::from(title),
        x,
        y,
        width,
        height,
        state: WindowState::Normal,
        is_focused: true,
        is_dragging: false,
        drag_off_x: 0,
        drag_off_y: 0,
        bg_color: graphics::COLOR_WINDOW_BG,
        on_draw: Some(on_draw),
        on_click: None,
        on_key: None,
    });

    let top = wins.len() - 1;
    unsafe {
        FOCUSED_IDX = Some(top);
    }
    &mut wins[top]
}

pub fn destroy_window(id: i32) {
    let wins = windows_mut();
    if let Some(pos) = wins.iter().position(|w| w.id == id) {
        wins.remove(pos);
    }
    unsafe {
        if wins.is_empty() {
            FOCUSED_IDX = None;
        } else {
            let top = wins.len() - 1;
            for (i, w) in wins.iter_mut().enumerate() {
                w.is_focused = i == top;
            }
            FOCUSED_IDX = Some(top);
        }
    }
}

fn draw_wallpaper() {
    let fw = graphics::width() as i32;
    let fh = graphics::height() as i32;
    graphics::draw_gradient_v(0, 0, fw, fh - TASKBAR_HEIGHT, 0x000F_172A, 0x001E_293B);

    let cx = fw / 2;
    let cy = (fh - TASKBAR_HEIGHT) / 2;
    graphics::draw_str(cx - 80, cy - 20, "LOHITHOS RUST", 0x0033_4155, 0, true);
    graphics::draw_str(cx - 148, cy + 5, "Bare-Metal 32-bit x86 Rust OS", 0x0033_4155, 0, true);
}

fn draw_desktop_icons() {
    for icon in DESKTOP_ICONS.iter() {
        graphics::fill_rect(icon.x, icon.y, 56, 56, icon.color);
        graphics::draw_rect(icon.x, icon.y, 56, 56, graphics::COLOR_WHITE);
        graphics::draw_str(icon.x + 24, icon.y + 20, icon.sym, graphics::COLOR_WHITE, 0, true);
        graphics::draw_str(icon.x - 4, icon.y + 62, icon.label, graphics::COLOR_WHITE, 0, true);
    }
}

fn draw_taskbar() {
    let fw = graphics::width() as i32;
    let fh = graphics::height() as i32;
    let tb_y = fh - TASKBAR_HEIGHT;

    graphics::fill_rect(0, tb_y, fw, TASKBAR_HEIGHT, graphics::COLOR_TASKBAR);
    graphics::draw_line(0, tb_y, fw, tb_y, 0x003A_4A5E);

    let start_open = unsafe { START_MENU_OPEN };
    let start_col = if start_open { 0x0000_7AFF } else { 0x001E_2A38 };
    graphics::fill_rect(6, tb_y + 5, 80, 30, start_col);
    graphics::draw_rect(6, tb_y + 5, 80, 30, graphics::COLOR_ACCENT);
    graphics::draw_str(18, tb_y + 12, "START", graphics::COLOR_WHITE, 0, true);

    let wins = windows_mut();
    let focused = unsafe { FOCUSED_IDX };
    let mut tab_x = 95;
    for (i, w) in wins.iter().enumerate() {
        if w.state == WindowState::Closed {
            continue;
        }
        let active = focused == Some(i) && w.state != WindowState::Minimized;
        let tab_col = if active { 0x002C_3E50 } else { 0x0018_222D };
        let border_col = if focused == Some(i) { graphics::COLOR_ACCENT } else { 0x0033_4455 };
        graphics::fill_rect(tab_x, tb_y + 5, 120, 30, tab_col);
        graphics::draw_rect(tab_x, tb_y + 5, 120, 30, border_col);

        let clip: String = w.title.chars().take(13).collect();
        graphics::draw_str(tab_x + 8, tb_y + 12, &clip, graphics::COLOR_WHITE, 0, true);

        tab_x += 126;
        if tab_x > fw - 320 {
            break;
        }
    }

    let tray_x = fw - 300;
    graphics::fill_rect(tray_x, tb_y + 6, 175, 28, 0x0018_222D);
    graphics::draw_rect(tray_x, tb_y + 6, 175, 28, 0x0033_4455);
    let ip_s = net::ip_to_string(unsafe { net::NET.my_ip });
    let net_info = format!("Wi-Fi: {}", ip_s);
    graphics::draw_str(tray_x + 8, tb_y + 13, &net_info, graphics::COLOR_GREEN, 0, true);

    let sec = timer::uptime_sec();
    let hr = (sec / 3600) % 24;
    let min = (sec / 60) % 60;
    let s = sec % 60;
    let time_str = format!("{:02}:{:02}:{:02}", hr, min, s);
    graphics::fill_rect(fw - 110, tb_y + 6, 100, 28, 0x0018_222D);
    graphics::draw_rect(fw - 110, tb_y + 6, 100, 28, 0x0033_4455);
    graphics::draw_str(fw - 95, tb_y + 13, &time_str, graphics::COLOR_WHITE, 0, true);
}

fn draw_start_menu() {
    if !unsafe { START_MENU_OPEN } {
        return;
    }
    let fh = graphics::height() as i32;
    let sm_w = 260;
    let sm_h = 340;
    let sm_x = 6;
    let sm_y = fh - TASKBAR_HEIGHT - sm_h - 6;

    graphics::fill_rect(sm_x, sm_y, sm_w, sm_h, 0x001E_293B);
    graphics::draw_rect(sm_x, sm_y, sm_w, sm_h, graphics::COLOR_ACCENT);

    graphics::fill_rect(sm_x, sm_y, sm_w, 40, 0x000F_172A);
    graphics::draw_str(sm_x + 16, sm_y + 14, "LohithOS Rust Menu", graphics::COLOR_WHITE, 0, true);

    let items = [
        "1. Diagnostic Terminal",
        "2. File Manager",
        "3. Text Editor",
        "4. Calculator",
        "5. System Information",
        "6. Network Ping Diagnostics",
        "7. Snake Food Bite Game",
        "8. Snakes & Ladders Game",
        "9. Speed Car 2D Racer",
    ];

    for (i, label) in items.iter().enumerate() {
        let item_y = sm_y + 48 + (i as i32) * 30;
        graphics::draw_str(sm_x + 16, item_y + 7, label, graphics::COLOR_LIGHT_GRAY, 0, true);
        graphics::draw_line(sm_x + 10, item_y + 26, sm_x + sm_w - 10, item_y + 26, 0x0033_4155);
    }
}

fn draw_windows() {
    let wins = windows_mut();
    for w in wins.iter_mut() {
        if w.state != WindowState::Normal {
            continue;
        }
        graphics::fill_rect(w.x + 4, w.y + 4, w.width, w.height, 0x000A_0E17);
        graphics::fill_rect(w.x, w.y, w.width, w.height, w.bg_color);
        let border = if w.is_focused { graphics::COLOR_ACCENT } else { graphics::COLOR_GRAY };
        graphics::draw_rect(w.x, w.y, w.width, w.height, border);

        let bar_col = if w.is_focused { graphics::COLOR_WINDOW_BAR } else { 0x002A_3644 };
        graphics::fill_rect(w.x, w.y, w.width, 26, bar_col);
        graphics::draw_line(w.x, w.y + 26, w.x + w.width, w.y + 26, 0x004A_5A6E);
        graphics::draw_str(w.x + 10, w.y + 5, &w.title, graphics::COLOR_WHITE, 0, true);

        let btn_close_x = w.x + w.width - 24;
        graphics::fill_rect(btn_close_x, w.y + 4, 18, 18, graphics::COLOR_RED);
        graphics::draw_str(btn_close_x + 5, w.y + 5, "X", graphics::COLOR_WHITE, 0, true);

        let btn_min_x = w.x + w.width - 46;
        graphics::fill_rect(btn_min_x, w.y + 4, 18, 18, graphics::COLOR_YELLOW);
        graphics::draw_str(btn_min_x + 5, w.y + 5, "-", graphics::COLOR_BLACK, 0, true);

        if let Some(draw_fn) = w.on_draw {
            draw_fn(w);
        }
    }
}

pub fn render_all() {
    draw_wallpaper();
    draw_desktop_icons();
    draw_windows();
    draw_taskbar();
    draw_start_menu();
    mouse::draw_cursor();
    graphics::flip();
}

pub fn handle_mouse() {
    let (mx, my, left_button, left_clicked, _right_clicked) = mouse::snapshot_and_consume_clicks();
    let tb_y = graphics::height() as i32 - TASKBAR_HEIGHT;
    let wins = windows_mut();

    if let Some(fidx) = unsafe { FOCUSED_IDX } {
        if fidx < wins.len() && wins[fidx].is_dragging {
            if left_button {
                let fw = graphics::width() as i32;
                wins[fidx].x = (mx - wins[fidx].drag_off_x).clamp(0, (fw - 80).max(0));
                wins[fidx].y = (my - wins[fidx].drag_off_y).clamp(0, (tb_y - 26).max(0));
            } else {
                wins[fidx].is_dragging = false;
            }
            return;
        }
    }

    if !left_clicked {
        return;
    }

    if mx >= 6 && mx <= 86 && my >= tb_y + 5 && my <= tb_y + 35 {
        unsafe {
            START_MENU_OPEN = !START_MENU_OPEN;
        }
        return;
    }

    if unsafe { START_MENU_OPEN } {
        let sm_w = 260;
        let sm_h = 340;
        let sm_x = 6;
        let sm_y = tb_y - sm_h - 6;

        unsafe {
            START_MENU_OPEN = false;
        }
        if mx >= sm_x && mx <= sm_x + sm_w && my >= sm_y && my <= sm_y + sm_h {
            let item_idx = (my - (sm_y + 48)) / 30;
            match item_idx {
                0 => apps::terminal_open(),
                1 => apps::filemanager_open(),
                2 => apps::editor_open("/docs/readme.txt"),
                3 => apps::calculator_open(),
                4 => apps::sysinfo_open(),
                5 => apps::ping_open(),
                6 => games::snake_open(),
                7 => games::snakes_ladders_open(),
                8 => games::car_racer_open(),
                _ => {}
            }
            return;
        }
    }

    if my >= tb_y {
        let mut tab_x = 95;
        let count = wins.len();
        for i in 0..count {
            if wins[i].state == WindowState::Closed {
                continue;
            }
            if mx >= tab_x && mx <= tab_x + 120 {
                if unsafe { FOCUSED_IDX } == Some(i) && wins[i].state == WindowState::Normal {
                    wins[i].state = WindowState::Minimized;
                    wins[i].is_focused = false;
                    unsafe {
                        FOCUSED_IDX = None;
                    }
                } else {
                    wins[i].state = WindowState::Normal;
                    bring_to_front(i);
                }
                return;
            }
            tab_x += 126;
        }
        return;
    }

    for i in (0..wins.len()).rev() {
        if wins[i].state != WindowState::Normal {
            continue;
        }
        let (wx, wy, ww, wh) = (wins[i].x, wins[i].y, wins[i].width, wins[i].height);
        if mx >= wx && mx <= wx + ww && my >= wy && my <= wy + wh {
            let top = bring_to_front(i);
            let w = &mut wins[top];

            if mx >= w.x + w.width - 24 && mx <= w.x + w.width - 6 && my >= w.y + 4 && my <= w.y + 22 {
                let id = w.id;
                destroy_window(id);
                return;
            }
            if mx >= w.x + w.width - 46 && mx <= w.x + w.width - 28 && my >= w.y + 4 && my <= w.y + 22 {
                w.state = WindowState::Minimized;
                w.is_focused = false;
                unsafe {
                    FOCUSED_IDX = None;
                }
                return;
            }
            if my <= w.y + 26 {
                w.is_dragging = true;
                w.drag_off_x = mx - w.x;
                w.drag_off_y = my - w.y;
                return;
            }
            let rel_x = mx - w.x;
            let rel_y = my - (w.y + 26);
            if let Some(on_click) = w.on_click {
                on_click(w, rel_x, rel_y, true);
            }
            return;
        }
    }

    for icon in DESKTOP_ICONS.iter() {
        if mx >= icon.x && mx <= icon.x + 56 && my >= icon.y && my <= icon.y + 76 {
            (icon.on_launch)();
            return;
        }
    }
}

pub fn handle_keyboard(key: u8) {
    let wins = windows_mut();
    if let Some(fidx) = unsafe { FOCUSED_IDX } {
        if fidx < wins.len() && wins[fidx].state == WindowState::Normal {
            if let Some(on_key) = wins[fidx].on_key {
                let w = &mut wins[fidx];
                on_key(w, key);
            }
        }
    }
}
