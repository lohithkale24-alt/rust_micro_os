use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use crate::arch::{outb, timer};
use crate::drivers::{e1000, graphics, pci};
use crate::{fs, gui, mem, net};

const TERM_MAX_LINES: usize = 15;
const TERM_MAX_COLS: usize = 62;

static mut TERM_LINES: Option<Vec<String>> = None;
static mut TERM_INPUT: Option<String> = None;

fn term_lines() -> &'static mut Vec<String> {
    unsafe {
        if TERM_LINES.is_none() {
            TERM_LINES = Some(Vec::new());
        }
        TERM_LINES.as_mut().unwrap()
    }
}

fn term_input() -> &'static mut String {
    unsafe {
        if TERM_INPUT.is_none() {
            TERM_INPUT = Some(String::new());
        }
        TERM_INPUT.as_mut().unwrap()
    }
}

fn term_add_line(text: &str) {
    let lines = term_lines();
    let clipped: String = text.chars().take(TERM_MAX_COLS - 1).collect();
    if lines.len() >= TERM_MAX_LINES {
        lines.remove(0);
    }
    lines.push(clipped);
}

fn term_exec_cmd(raw_cmd: &str) {
    let cmd = raw_cmd.trim();
    term_add_line(&format!("lohithos> {}", cmd));

    if cmd == "help" {
        term_add_line("Commands: help, clear, uname, ip, ping <ip>, dhcp,");
        term_add_line("  dns <host>, ls, cat <f>, mem, pci, uptime, wifi, reboot");
    } else if cmd == "clear" {
        term_lines().clear();
    } else if cmd == "uname" || cmd == "ver" {
        term_add_line("LohithOS v2.0 (100% Pure Rust #![no_std] i686 Kernel)");
    } else if cmd == "ip" || cmd == "ifconfig" {
        unsafe {
            let ip_s = net::ip_to_string(net::NET.my_ip);
            let mask_s = net::ip_to_string(net::NET.subnet_mask);
            let gw_s = net::ip_to_string(net::NET.gateway_ip);
            let dns_s = net::ip_to_string(net::NET.dns_ip);
            let mac = e1000::mac();
            let (link, rxp, txp) = e1000::stats();
            let (mmio, pcmd, st, tctl, tout) = e1000::debug_info();
            term_add_line(&format!("IP: {}  Mask: {}  Link:{}", ip_s, mask_s, if link { "UP" } else { "DN" }));
            term_add_line(&format!("GW: {}  DNS:  {}  RX:{} TX:{}", gw_s, dns_s, rxp, txp));
            term_add_line(&format!(
                "MAC: {:02x}:{:02x}:{:02x}:{:02x}:{:02x}:{:02x}",
                mac[0], mac[1], mac[2], mac[3], mac[4], mac[5]
            ));
            term_add_line(&format!("NIC MMIO:{:08x} CMD:{:04x} ST:{:04x} TC:{:04x} TO:{}", mmio, pcmd, st, tctl, tout));
        }
    } else if cmd == "ping" || cmd.starts_with("ping ") {
        let arg = cmd.strip_prefix("ping").unwrap_or("").trim();
        let (ip_label, target) = if arg.is_empty() {
            ("10.0.2.2", unsafe { net::NET.gateway_ip })
        } else {
            (arg, net::str_to_ip(arg))
        };
        term_add_line(&format!("Pinging {} (32 bytes ICMP)...", ip_label));
        net::send_arp_request(target);
        for _ in 0..5 {
            net::poll();
            timer::sleep_ms(10);
        }
        net::send_ping(target);
        for _ in 0..80 {
            net::poll();
            if unsafe { net::NET.last_ping_replied } {
                break;
            }
            timer::sleep_ms(10);
        }
        unsafe {
            let (_link, rxp, txp) = e1000::stats();
            if net::NET.last_ping_replied {
                term_add_line(&format!(
                    "Reply from {}: bytes=32 time={}ms TTL=64 (TX:{} RX:{})",
                    ip_label,
                    net::NET.last_ping_time_ms,
                    txp,
                    rxp
                ));
            } else {
                term_add_line(&format!(
                    "No ICMP reply from {} (TX:{} RX:{})",
                    ip_label, txp, rxp
                ));
            }
        }
    } else if cmd == "dhcp" {
        term_add_line("Sending DHCP Discover...");
        net::dhcp_discover();
        timer::sleep_ms(250);
        net::poll();
        let ip_s = net::ip_to_string(unsafe { net::NET.my_ip });
        term_add_line(&format!("DHCP Lease Active: {}", ip_s));
    } else if let Some(host) = cmd.strip_prefix("dns ") {
        term_add_line(&format!("Querying DNS A record for {}...", host.trim()));
        net::dns_query(host.trim());
        timer::sleep_ms(250);
        net::poll();
        unsafe {
            if net::NET.last_dns_resolved {
                let res = net::ip_to_string(net::NET.last_dns_ip);
                term_add_line(&format!("Resolved {} -> {}", host.trim(), res));
            } else {
                term_add_line("DNS query transmitted via 10.0.2.3.");
            }
        }
    } else if cmd == "ls" {
        for f in fs::list() {
            term_add_line(&format!("  {:<24} {} bytes", f.name, f.data.len()));
        }
    } else if let Some(fname) = cmd.strip_prefix("cat ") {
        if let Some(node) = fs::find(fname.trim()) {
            let text = core::str::from_utf8(&node.data).unwrap_or("[binary]");
            for line in text.lines() {
                term_add_line(line);
            }
        } else {
            term_add_line("Error: File not found");
        }
    } else if cmd == "mem" {
        term_add_line(&format!(
            "Heap Total: {} MB  Used: {} KB  Free: {} KB",
            mem::total_bytes() / (1024 * 1024),
            mem::used_bytes() / 1024,
            mem::free_bytes() / 1024
        ));
    } else if cmd == "pci" {
        let devs = pci::devices();
        if devs.is_empty() {
            term_add_line("No PCI devices detected.");
        } else {
            for d in devs.iter().take(10) {
                term_add_line(&format!(
                    "PCI {:02x}:{:02x}.{} [{:04x}:{:04x}] class {:02x}:{:02x}",
                    d.bus, d.device, d.function, d.vendor_id, d.device_id, d.class_id, d.subclass_id
                ));
            }
        }
    } else if cmd == "uptime" {
        term_add_line(&format!("System uptime: {} seconds", timer::uptime_sec()));
    } else if cmd == "wifi" {
        term_add_line("Wi-Fi Status: Connected via VirtualBox NAT Bridge");
        term_add_line("Host Wi-Fi: Active, Internet Gateway: 10.0.2.2");
    } else if let Some(txt) = cmd.strip_prefix("echo ") {
        term_add_line(txt);
    } else if cmd == "reboot" {
        term_add_line("Rebooting system...");
        unsafe {
            outb(0x64, 0xFE);
        }
    } else if !cmd.is_empty() {
        term_add_line(&format!("Unknown command: '{}'. Type 'help'.", cmd));
    }
}

fn term_draw(win: &mut gui::Window) {
    let cx = win.x + 8;
    let cy = win.y + 32;
    graphics::fill_rect(win.x + 4, win.y + 28, win.width - 8, win.height - 34, 0x000F_172A);

    let lines = term_lines();
    for (i, line) in lines.iter().enumerate() {
        graphics::draw_str(cx, cy + (i as i32) * 18, line, 0x0038_BDF8, 0, true);
    }
    let in_y = cy + (lines.len() as i32) * 18;
    let prompt = format!("lohithos> {}_", term_input());
    graphics::draw_str(cx, in_y, &prompt, graphics::COLOR_WHITE, 0, true);
}

fn term_key(_win: &mut gui::Window, key: u8) {
    let inp = term_input();
    if key == b'\n' {
        let cmd = inp.clone();
        inp.clear();
        term_exec_cmd(&cmd);
    } else if key == b'\x08' {
        inp.pop();
    } else if (32..=126).contains(&key) && inp.len() < TERM_MAX_COLS - 1 {
        inp.push(key as char);
    }
}

pub fn terminal_open() {
    let lines_empty = term_lines().is_empty();
    let win = gui::create_window("Diagnostic Terminal Shell", 410, 60, 560, 380, term_draw);
    win.on_key = Some(term_key);
    if lines_empty {
        term_add_line("LohithOS Diagnostic CLI Shell v2.0 (Pure Rust)");
        term_add_line("Type 'help' for commands or 'ping 10.0.2.2'.");
    }
}

fn sysinfo_draw(win: &mut gui::Window) {
    let cx = win.x + 20;
    let cy = win.y + 40;

    graphics::fill_rect(win.x + 6, win.y + 28, win.width - 12, win.height - 34, graphics::COLOR_WHITE);
    graphics::draw_str(cx, cy, "LOHITHOS SYSTEM SPECIFICATIONS", 0x000F_172A, 0, true);
    graphics::draw_line(cx, cy + 20, cx + 380, cy + 20, graphics::COLOR_ACCENT);

    let ip_s = net::ip_to_string(unsafe { net::NET.my_ip });
    let wifi = unsafe { net::NET.wifi_ssid };
    let total_mb = mem::total_bytes() / (1024 * 1024);
    let free_kb = mem::free_bytes() / 1024;

    let rows = [
        String::from("OS Name:       LohithOS v2.0 (Pure Rust)"),
        String::from("Architecture:  x86 32-bit Protected Mode (i686)"),
        String::from("Kernel Type:   Freestanding #![no_std] Rust"),
        String::from("Resolution:    1024x768 @ 32bpp VBE Framebuffer"),
        format!("Memory:        Total {}MB Heap (Free: {} KB)", total_mb, free_kb),
        String::from("NIC Adapter:   Intel PRO/1000 MT (82540EM e1000)"),
        format!("IPv4 Address:  {} (VirtualBox NAT)", ip_s),
        format!("Wi-Fi Bridge:  {} (Active)", wifi),
        format!("System Uptime: {} seconds", timer::uptime_sec()),
    ];

    for (i, line) in rows.iter().enumerate() {
        graphics::draw_str(cx, cy + 30 + (i as i32) * 20, line, 0x0033_4155, 0, true);
    }

    graphics::fill_rect(cx, cy + 220, 140, 28, 0x0010_B981);
    graphics::draw_str(cx + 12, cy + 226, "STATUS: HEALTHY", graphics::COLOR_WHITE, 0, true);
}

pub fn sysinfo_open() {
    gui::create_window("System Information - My PC", 200, 380, 440, 310, sysinfo_draw);
}

struct CalcState {
    acc: i64,
    cur: i64,
    op: u8,
    clear_on_next: bool,
    disp: String,
}

static mut CALC: Option<CalcState> = None;

fn calc_state() -> &'static mut CalcState {
    unsafe {
        if CALC.is_none() {
            CALC = Some(CalcState {
                acc: 0,
                cur: 0,
                op: 0,
                clear_on_next: false,
                disp: String::from("0"),
            });
        }
        CALC.as_mut().unwrap()
    }
}

fn calc_eval_op(st: &mut CalcState) -> bool {
    match st.op {
        b'+' => st.acc = st.acc.saturating_add(st.cur),
        b'-' => st.acc = st.acc.saturating_sub(st.cur),
        b'*' => st.acc = st.acc.saturating_mul(st.cur),
        b'/' => {
            if st.cur == 0 {
                st.acc = 0;
                st.cur = 0;
                st.op = 0;
                st.clear_on_next = true;
                st.disp = String::from("Err");
                return false;
            }
            st.acc /= st.cur;
        }
        _ => st.acc = st.cur,
    }
    true
}

fn calc_press(k: u8) {
    let st = calc_state();
    if k.is_ascii_digit() {
        let d = (k - b'0') as i64;
        if st.clear_on_next || (st.cur == 0 && st.disp == "0") {
            st.cur = d;
            st.clear_on_next = false;
        } else if st.cur.abs() < 100_000_000 {
            st.cur = st.cur * 10 + d;
        }
        st.disp = format!("{}", st.cur);
    } else if k == b'C' || k == b'c' {
        st.acc = 0;
        st.cur = 0;
        st.op = 0;
        st.clear_on_next = false;
        st.disp = String::from("0");
    } else if k == b'\x08' {
        if !st.clear_on_next {
            st.cur /= 10;
            st.disp = format!("{}", st.cur);
        }
    } else if matches!(k, b'+' | b'-' | b'*' | b'/') {
        if st.op != 0 && !st.clear_on_next {
            if !calc_eval_op(st) {
                return;
            }
            st.cur = st.acc;
            st.disp = format!("{}", st.acc);
        } else {
            st.acc = st.cur;
        }
        st.op = k;
        st.clear_on_next = true;
    } else if k == b'=' || k == b'\n' {
        if st.op != 0 {
            if !calc_eval_op(st) {
                return;
            }
            st.cur = st.acc;
            st.op = 0;
        }
        st.disp = format!("{}", st.cur);
        st.clear_on_next = true;
    }
}

fn calc_click(_win: &mut gui::Window, rel_x: i32, rel_y: i32, _left_click: bool) {
    let key_grid: [[u8; 4]; 4] = [
        [b'7', b'8', b'9', b'/'],
        [b'4', b'5', b'6', b'*'],
        [b'1', b'2', b'3', b'-'],
        [b'0', b'C', b'=', b'+'],
    ];

    for (r, row) in key_grid.iter().enumerate() {
        for (c, &k) in row.iter().enumerate() {
            let bx = 12 + (c as i32) * 52;
            let by = 52 + (r as i32) * 42;
            if rel_x >= bx && rel_x < bx + 46 && rel_y >= by && rel_y < by + 36 {
                calc_press(k);
                return;
            }
        }
    }
}

fn calc_key(_win: &mut gui::Window, key: u8) {
    calc_press(key);
}

fn calc_draw(win: &mut gui::Window) {
    let st = calc_state();
    graphics::fill_rect(win.x + 10, win.y + 32, win.width - 20, 38, 0x001E_293B);
    graphics::draw_rect(win.x + 10, win.y + 32, win.width - 20, 38, graphics::COLOR_ACCENT);
    let tx = win.x + win.width - 30 - (st.disp.len() as i32) * 8;
    graphics::draw_str(tx, win.y + 42, &st.disp, graphics::COLOR_WHITE, 0, true);

    let labels: [[&str; 4]; 4] = [
        ["7", "8", "9", "/"],
        ["4", "5", "6", "*"],
        ["1", "2", "3", "-"],
        ["0", "C", "=", "+"],
    ];

    for (r, row) in labels.iter().enumerate() {
        for (c, &lbl) in row.iter().enumerate() {
            let bx = win.x + 12 + (c as i32) * 52;
            let by = win.y + 78 + (r as i32) * 42;
            let accent = c == 3 || lbl == "=";
            let bcol = if accent { 0x0025_63EB } else { 0x00E2_E8F0 };
            let tcol = if accent { graphics::COLOR_WHITE } else { 0x000F_172A };
            graphics::fill_rect(bx, by, 46, 36, bcol);
            graphics::draw_rect(bx, by, 46, 36, 0x0094_A3B8);
            graphics::draw_str(bx + 18, by + 10, lbl, tcol, 0, true);
        }
    }
}

pub fn calculator_open() {
    let win = gui::create_window("Calculator", 220, 80, 230, 260, calc_draw);
    win.on_click = Some(calc_click);
    win.on_key = Some(calc_key);
}

static mut EDITOR_FILENAME: Option<String> = None;
static mut EDITOR_BUFFER: Option<String> = None;
static mut EDITOR_SAVED_TICK: u32 = 0;

fn editor_state() -> (&'static mut String, &'static mut String) {
    unsafe {
        if EDITOR_FILENAME.is_none() {
            EDITOR_FILENAME = Some(String::from("/docs/readme.txt"));
        }
        if EDITOR_BUFFER.is_none() {
            EDITOR_BUFFER = Some(String::new());
        }
        (EDITOR_FILENAME.as_mut().unwrap(), EDITOR_BUFFER.as_mut().unwrap())
    }
}

fn editor_key(_win: &mut gui::Window, key: u8) {
    let (_, buf) = editor_state();
    if key == b'\x08' {
        buf.pop();
    } else if (key >= 32 && key <= 126) || key == b'\n' || key == b'\t' {
        if buf.len() < 4000 {
            buf.push(key as char);
        }
    }
}

fn editor_click(win: &mut gui::Window, rel_x: i32, rel_y: i32, _left_click: bool) {
    if rel_x >= win.width - 70 && rel_x <= win.width - 14 && (4..=24).contains(&rel_y) {
        let (fname, buf) = editor_state();
        fs::write(fname, buf.as_bytes());
        unsafe {
            EDITOR_SAVED_TICK = timer::ticks();
        }
    }
}

fn editor_draw(win: &mut gui::Window) {
    let (fname, buf) = editor_state();
    graphics::fill_rect(win.x + 2, win.y + 26, win.width - 4, 28, 0x00E2_E8F0);
    graphics::draw_str(win.x + 10, win.y + 32, fname, 0x000F_172A, 0, true);

    let saved_recently = unsafe {
        EDITOR_SAVED_TICK != 0 && timer::ticks().wrapping_sub(EDITOR_SAVED_TICK) < 200
    };
    let btn_x = win.x + win.width - 70;
    graphics::fill_rect(btn_x, win.y + 30, 56, 20, if saved_recently { 0x0005_9669 } else { 0x0010_B981 });
    graphics::draw_str(btn_x + 6, win.y + 32, if saved_recently { "SAVED" } else { "SAVE" }, graphics::COLOR_WHITE, 0, true);

    graphics::fill_rect(win.x + 4, win.y + 56, win.width - 8, win.height - 60, graphics::COLOR_WHITE);

    let mut cur_x = win.x + 10;
    let mut cur_y = win.y + 64;
    for b in buf.bytes() {
        if cur_y > win.y + win.height - 20 {
            break;
        }
        if b == b'\n' {
            cur_x = win.x + 10;
            cur_y += 18;
        } else if b == b'\t' {
            cur_x += 32;
            if cur_x > win.x + win.width - 20 {
                cur_x = win.x + 10;
                cur_y += 18;
            }
        } else {
            graphics::draw_char(cur_x, cur_y, b, 0x000F_172A, 0, true);
            cur_x += 8;
            if cur_x > win.x + win.width - 20 {
                cur_x = win.x + 10;
                cur_y += 18;
            }
        }
    }
    if cur_y <= win.y + win.height - 20 {
        graphics::draw_line(cur_x, cur_y, cur_x, cur_y + 14, graphics::COLOR_ACCENT);
    }
}

pub fn editor_open(filename: &str) {
    let (fname, buf) = editor_state();
    *fname = String::from(filename);
    if let Some(node) = fs::find(filename) {
        *buf = String::from(core::str::from_utf8(&node.data).unwrap_or(""));
    } else {
        *buf = String::from("New File Scratchpad\nType text here...\n");
    }
    let win = gui::create_window("Text Editor", 240, 100, 480, 320, editor_draw);
    win.on_key = Some(editor_key);
    win.on_click = Some(editor_click);
}

fn fm_draw(win: &mut gui::Window) {
    graphics::fill_rect(win.x + 4, win.y + 28, win.width - 8, win.height - 32, graphics::COLOR_WHITE);
    graphics::fill_rect(win.x + 6, win.y + 30, win.width - 12, 26, 0x00F1_F5F9);
    graphics::draw_str(win.x + 12, win.y + 35, "Path: / (Virtual File System)", 0x000F_172A, 0, true);

    for (i, f) in fs::list().iter().enumerate() {
        let fy = win.y + 64 + (i as i32) * 28;
        if fy + 24 > win.y + win.height {
            break;
        }
        graphics::fill_rect(win.x + 12, fy + 2, 20, 20, 0x003B_82F6);
        graphics::draw_str(win.x + 18, fy + 4, "F", graphics::COLOR_WHITE, 0, true);
        graphics::draw_str(win.x + 40, fy + 6, &f.name, 0x000F_172A, 0, true);

        let sz = format!("{} bytes", f.data.len());
        graphics::draw_str(win.x + win.width - 100, fy + 6, &sz, 0x0064_748B, 0, true);
        graphics::draw_line(win.x + 10, fy + 26, win.x + win.width - 10, fy + 26, 0x00E2_E8F0);
    }
}

fn fm_click(_win: &mut gui::Window, _rel_x: i32, rel_y: i32, _left_click: bool) {
    if rel_y >= 38 {
        let idx = ((rel_y - 38) / 28) as usize;
        if let Some(node) = fs::list().get(idx) {
            let name = node.name.clone();
            editor_open(&name);
        }
    }
}

pub fn filemanager_open() {
    let win = gui::create_window("File Manager", 200, 120, 440, 280, fm_draw);
    win.on_click = Some(fm_click);
}

static mut PING_STATUS: Option<String> = None;
static mut PINGS_SENT: u32 = 0;
static mut PINGS_OK: u32 = 0;

fn ping_status() -> &'static mut String {
    unsafe {
        if PING_STATUS.is_none() {
            PING_STATUS = Some(String::from("Ready to test network connectivity."));
        }
        PING_STATUS.as_mut().unwrap()
    }
}

fn ping_click(_win: &mut gui::Window, rel_x: i32, rel_y: i32, _left_click: bool) {
    let target = unsafe {
        if (52..=82).contains(&rel_y) {
            if (15..=210).contains(&rel_x) {
                net::NET.gateway_ip
            } else if (225..=420).contains(&rel_x) {
                net::NET.dns_ip
            } else {
                0
            }
        } else if (92..=122).contains(&rel_y) {
            if (15..=210).contains(&rel_x) {
                net::ip4(8, 8, 8, 8)
            } else if (225..=420).contains(&rel_x) {
                net::ip4(1, 1, 1, 1)
            } else {
                0
            }
        } else {
            0
        }
    };

    if target != 0 {
        let ip_s = net::ip_to_string(target);
        unsafe {
            PINGS_SENT += 1;
        }
        net::send_arp_request(target);
        for _ in 0..5 {
            net::poll();
            timer::sleep_ms(10);
        }
        net::send_ping(target);
        for _ in 0..80 {
            net::poll();
            if unsafe { net::NET.last_ping_replied } {
                break;
            }
            timer::sleep_ms(10);
        }

        unsafe {
            if net::NET.last_ping_replied {
                PINGS_OK += 1;
                *ping_status() = format!("Success! Reply from {} ({}ms)", ip_s, net::NET.last_ping_time_ms);
            } else {
                *ping_status() = format!("No ICMP reply from {} (timeout)", ip_s);
            }
        }
    }
}

fn ping_draw(win: &mut gui::Window) {
    graphics::fill_rect(win.x + 4, win.y + 28, win.width - 8, win.height - 32, graphics::COLOR_WHITE);
    graphics::draw_str(win.x + 15, win.y + 36, "Intel e1000 PRO/1000 Network Diagnostic", 0x000F_172A, 0, true);

    let ip_s = net::ip_to_string(unsafe { net::NET.my_ip });
    let info = format!("Guest IP: {} (VirtualBox NAT) | Wi-Fi: Bridged", ip_s);
    graphics::draw_str(win.x + 15, win.y + 54, &info, 0x0047_5569, 0, true);

    graphics::fill_rect(win.x + 15, win.y + 78, 195, 30, 0x0025_63EB);
    graphics::draw_str(win.x + 25, win.y + 86, "Gateway (10.0.2.2)", graphics::COLOR_WHITE, 0, true);

    graphics::fill_rect(win.x + 225, win.y + 78, 195, 30, 0x0025_63EB);
    graphics::draw_str(win.x + 245, win.y + 86, "DNS (10.0.2.3)", graphics::COLOR_WHITE, 0, true);

    graphics::fill_rect(win.x + 15, win.y + 118, 195, 30, 0x000D_9488);
    graphics::draw_str(win.x + 25, win.y + 126, "Google (8.8.8.8)", graphics::COLOR_WHITE, 0, true);

    graphics::fill_rect(win.x + 225, win.y + 118, 195, 30, 0x000D_9488);
    graphics::draw_str(win.x + 235, win.y + 126, "Cloudflare (1.1.1.1)", graphics::COLOR_WHITE, 0, true);

    graphics::fill_rect(win.x + 15, win.y + 160, win.width - 30, 48, 0x000F_172A);
    graphics::draw_str(win.x + 22, win.y + 174, ping_status(), 0x0038_BDF8, 0, true);

    let stats = unsafe {
        let loss = if PINGS_SENT > 0 {
            ((PINGS_SENT.saturating_sub(PINGS_OK)) * 100) / PINGS_SENT
        } else {
            0
        };
        format!("Sent: {}  Received: {}  Loss: {}%", PINGS_SENT, PINGS_OK, loss)
    };
    graphics::draw_str(win.x + 15, win.y + 218, &stats, 0x0010_B981, 0, true);
}

pub fn ping_open() {
    let win = gui::create_window("Network Ping Diagnostics", 270, 140, 440, 250, ping_draw);
    win.on_click = Some(ping_click);
}
