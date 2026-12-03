use alloc::format;
use alloc::string::String;
use crate::arch::timer;
use crate::drivers::{graphics, keyboard};
use crate::gui;

const SNAKE_GRID_W: i32 = 24;
const SNAKE_GRID_H: i32 = 18;
const SNAKE_CELL: i32 = 16;

#[derive(Clone, Copy)]
struct Point {
    x: i32,
    y: i32,
}

static mut SNAKE_BODY: [Point; (SNAKE_GRID_W * SNAKE_GRID_H) as usize] =
    [Point { x: 0, y: 0 }; (SNAKE_GRID_W * SNAKE_GRID_H) as usize];
static mut SNAKE_LEN: usize = 4;
static mut SNAKE_DIR: i32 = 1;
static mut SNAKE_FOOD: Point = Point { x: 16, y: 8 };
static mut SNAKE_SCORE: i32 = 0;
static mut SNAKE_OVER: bool = false;
static mut SNAKE_LAST_TICK: u32 = 0;

fn snake_reset() {
    unsafe {
        SNAKE_LEN = 4;
        SNAKE_DIR = 1;
        SNAKE_SCORE = 0;
        SNAKE_OVER = false;
        SNAKE_BODY[0] = Point { x: 8, y: 8 };
        SNAKE_BODY[1] = Point { x: 7, y: 8 };
        SNAKE_BODY[2] = Point { x: 6, y: 8 };
        SNAKE_BODY[3] = Point { x: 5, y: 8 };
        SNAKE_FOOD = Point { x: 16, y: 8 };
        SNAKE_LAST_TICK = timer::ticks();
    }
}

fn snake_update() {
    unsafe {
        if SNAKE_OVER {
            return;
        }
        let mut head = SNAKE_BODY[0];
        match SNAKE_DIR {
            0 => head.y -= 1,
            1 => head.x += 1,
            2 => head.y += 1,
            3 => head.x -= 1,
            _ => {}
        }

        if head.x < 0 || head.x >= SNAKE_GRID_W || head.y < 0 || head.y >= SNAKE_GRID_H {
            SNAKE_OVER = true;
            return;
        }
        for i in 0..SNAKE_LEN {
            if SNAKE_BODY[i].x == head.x && SNAKE_BODY[i].y == head.y {
                SNAKE_OVER = true;
                return;
            }
        }
        for i in (1..=SNAKE_LEN).rev() {
            if i < SNAKE_BODY.len() {
                SNAKE_BODY[i] = SNAKE_BODY[i - 1];
            }
        }
        SNAKE_BODY[0] = head;

        if head.x == SNAKE_FOOD.x && head.y == SNAKE_FOOD.y {
            if SNAKE_LEN + 1 < SNAKE_BODY.len() {
                SNAKE_LEN += 1;
            }
            SNAKE_SCORE += 10;
            SNAKE_FOOD.x = (SNAKE_FOOD.x * 7 + 3) % SNAKE_GRID_W;
            SNAKE_FOOD.y = (SNAKE_FOOD.y * 5 + 2) % SNAKE_GRID_H;
        }
    }
}

fn snake_draw(win: &mut gui::Window) {
    let now = timer::ticks();
    unsafe {
        if now.wrapping_sub(SNAKE_LAST_TICK) >= 12 {
            snake_update();
            SNAKE_LAST_TICK = now;
        }
    }

    let ox = win.x + 10;
    let oy = win.y + 32;
    let gw = SNAKE_GRID_W * SNAKE_CELL;
    let gh = SNAKE_GRID_H * SNAKE_CELL;

    graphics::fill_rect(ox, oy, gw, gh, 0x000F_172A);
    graphics::draw_rect(ox, oy, gw, gh, graphics::COLOR_ACCENT);

    unsafe {
        let fx = ox + SNAKE_FOOD.x * SNAKE_CELL;
        let fy = oy + SNAKE_FOOD.y * SNAKE_CELL;
        graphics::fill_circle(fx + SNAKE_CELL / 2, fy + SNAKE_CELL / 2, SNAKE_CELL / 2 - 2, graphics::COLOR_RED);

        for i in 0..SNAKE_LEN {
            let sx = ox + SNAKE_BODY[i].x * SNAKE_CELL;
            let sy = oy + SNAKE_BODY[i].y * SNAKE_CELL;
            let col = if i == 0 { 0x0010_B981 } else { 0x0005_9669 };
            graphics::fill_rect(sx + 1, sy + 1, SNAKE_CELL - 2, SNAKE_CELL - 2, col);
        }

        let banner = format!("Score: {} | Arrows: Steer | Space: Restart", SNAKE_SCORE);
        graphics::draw_str(ox, oy + gh + 10, &banner, 0x000F_172A, 0, true);

        if SNAKE_OVER {
            let cx = ox + gw / 2 - 60;
            let cy = oy + gh / 2 - 16;
            graphics::fill_rect(cx - 10, cy - 8, 140, 36, 0x00DC_2626);
            graphics::draw_str(cx, cy, "GAME OVER!", graphics::COLOR_WHITE, 0, true);
        }
    }
}

fn snake_key(_win: &mut gui::Window, key: u8) {
    unsafe {
        if key == keyboard::KEY_UP && SNAKE_DIR != 2 {
            SNAKE_DIR = 0;
        } else if key == keyboard::KEY_RIGHT && SNAKE_DIR != 3 {
            SNAKE_DIR = 1;
        } else if key == keyboard::KEY_DOWN && SNAKE_DIR != 0 {
            SNAKE_DIR = 2;
        } else if key == keyboard::KEY_LEFT && SNAKE_DIR != 1 {
            SNAKE_DIR = 3;
        } else if key == b' ' || key == b'r' || key == b'R' {
            snake_reset();
        }
    }
}

pub fn snake_open() {
    snake_reset();
    let win = gui::create_window("Snake Food Bite", 260, 90, 405, 360, snake_draw);
    win.on_key = Some(snake_key);
}

static mut SNL_POS: i32 = 1;
static mut SNL_DICE: i32 = 1;
static mut SNL_MSG: Option<String> = None;

fn snl_msg() -> &'static mut String {
    unsafe {
        if SNL_MSG.is_none() {
            SNL_MSG = Some(String::from("Roll dice to reach tile 36!"));
        }
        SNL_MSG.as_mut().unwrap()
    }
}

fn snl_check(pos: i32) -> i32 {
    match pos {
        4 => 14,
        9 => 22,
        18 => 29,
        17 => 7,
        25 => 10,
        32 => 15,
        _ => pos,
    }
}

fn snl_roll() {
    unsafe {
        if SNL_POS >= 36 {
            SNL_POS = 1;
        }
        SNL_DICE = (timer::ticks() % 6) as i32 + 1;
        SNL_POS = (SNL_POS + SNL_DICE).min(36);

        let after = snl_check(SNL_POS);
        if after > SNL_POS {
            *snl_msg() = format!("Rolled {}! CLIMBED A LADDER to {}!", SNL_DICE, after);
            SNL_POS = after;
        } else if after < SNL_POS {
            *snl_msg() = format!("Rolled {}! BITTEN BY A SNAKE to {}!", SNL_DICE, after);
            SNL_POS = after;
        } else if SNL_POS == 36 {
            *snl_msg() = format!("Rolled {}! YOU WON! Reached 36!", SNL_DICE);
        } else {
            *snl_msg() = format!("Rolled {}! Moved to tile {}.", SNL_DICE, SNL_POS);
        }
    }
}

fn snl_click(win: &mut gui::Window, rel_x: i32, rel_y: i32, _left_click: bool) {
    if rel_x >= win.width - 130 && rel_x <= win.width - 15 && rel_y >= win.height - 75 && rel_y <= win.height - 35 {
        snl_roll();
    }
}

fn snl_draw(win: &mut gui::Window) {
    let ox = win.x + 15;
    let oy = win.y + 35;
    let tile_sz = 44;

    for r in 0..6 {
        for c in 0..6 {
            let row_from_bottom = 5 - r;
            let num = if row_from_bottom % 2 == 0 {
                row_from_bottom * 6 + c + 1
            } else {
                row_from_bottom * 6 + (5 - c) + 1
            };

            let tx = ox + c * tile_sz;
            let ty = oy + r * tile_sz;

            let mut bg = if (r + c) % 2 == 0 { 0x00F8_FAFC } else { 0x00E2_E8F0 };
            if matches!(num, 4 | 9 | 18) {
                bg = 0x00DC_FCE7;
            }
            if matches!(num, 17 | 25 | 32) {
                bg = 0x00FE_E2E2;
            }

            graphics::fill_rect(tx, ty, tile_sz, tile_sz, bg);
            graphics::draw_rect(tx, ty, tile_sz, tile_sz, 0x0094_A3B8);

            let nstr = format!("{}", num);
            graphics::draw_str(tx + 4, ty + 4, &nstr, 0x0047_5569, 0, true);

            if num == unsafe { SNL_POS } {
                graphics::fill_circle(tx + tile_sz / 2, ty + tile_sz / 2, 12, 0x0025_63EB);
                graphics::draw_str(tx + tile_sz / 2 - 4, ty + tile_sz / 2 - 7, "P", graphics::COLOR_WHITE, 0, true);
            }
        }
    }

    let ctrl_x = ox + 6 * tile_sz + 15;
    graphics::draw_str(ctrl_x, oy + 10, "SNAKES & LADDERS", 0x000F_172A, 0, true);
    graphics::draw_str(ctrl_x, oy + 32, "Ladders: 4->14, 9->22", 0x0016_A34A, 0, true);
    graphics::draw_str(ctrl_x, oy + 50, "Snakes:  17->7, 25->10", 0x00DC_2626, 0, true);

    graphics::fill_rect(ctrl_x + 30, oy + 90, 60, 60, graphics::COLOR_WHITE);
    graphics::draw_rect(ctrl_x + 30, oy + 90, 60, 60, 0x000F_172A);
    let dstr = format!("{}", unsafe { SNL_DICE });
    graphics::draw_str(ctrl_x + 55, oy + 112, &dstr, 0x0025_63EB, 0, true);

    let btn_x = win.x + win.width - 130;
    let btn_y = win.y + win.height - 45;
    graphics::fill_rect(btn_x, btn_y, 115, 32, 0x0025_63EB);
    graphics::draw_str(btn_x + 16, btn_y + 8, "ROLL DICE", graphics::COLOR_WHITE, 0, true);

    graphics::fill_rect(ox, oy + 6 * tile_sz + 10, win.width - 30, 26, 0x000F_172A);
    graphics::draw_str(ox + 8, oy + 6 * tile_sz + 15, snl_msg(), 0x0038_BDF8, 0, true);
}

pub fn snakes_ladders_open() {
    unsafe {
        SNL_POS = 1;
        SNL_DICE = 1;
    }
    *snl_msg() = String::from("Roll dice to reach tile 36!");
    let win = gui::create_window("Snakes & Ladders Board", 200, 100, 480, 365, snl_draw);
    win.on_click = Some(snl_click);
}

const ROAD_W: i32 = 180;
const ROAD_H: i32 = 250;

static mut CAR_X: i32 = 80;
static mut ROAD_SCROLL: i32 = 0;
static mut OBS_X: i32 = 40;
static mut OBS_Y: i32 = -40;
static mut CAR_SCORE: i32 = 0;
static mut CAR_CRASHED: bool = false;
static mut CAR_LAST_TICK: u32 = 0;

fn car_reset() {
    unsafe {
        CAR_X = 80;
        OBS_X = 40;
        OBS_Y = -40;
        CAR_SCORE = 0;
        CAR_CRASHED = false;
        CAR_LAST_TICK = timer::ticks();
    }
}

fn car_update() {
    unsafe {
        if CAR_CRASHED {
            return;
        }
        ROAD_SCROLL = (ROAD_SCROLL + 6) % 30;
        OBS_Y += 7;
        if OBS_Y > ROAD_H {
            OBS_Y = -40;
            OBS_X = (OBS_X * 13 + 37) % (ROAD_W - 40);
            CAR_SCORE += 10;
        }
        if OBS_Y + 36 >= ROAD_H - 50 && OBS_Y <= ROAD_H - 10 {
            if CAR_X < OBS_X + 28 && CAR_X + 28 > OBS_X {
                CAR_CRASHED = true;
            }
        }
    }
}

fn car_draw(win: &mut gui::Window) {
    let now = timer::ticks();
    unsafe {
        if now.wrapping_sub(CAR_LAST_TICK) >= 5 {
            car_update();
            CAR_LAST_TICK = now;
        }
    }

    let rx = win.x + 20;
    let ry = win.y + 35;

    graphics::fill_rect(rx, ry, ROAD_W, ROAD_H, 0x0033_4155);
    graphics::draw_rect(rx, ry, ROAD_W, ROAD_H, graphics::COLOR_WHITE);

    let mid = rx + ROAD_W / 2;
    let scroll = unsafe { ROAD_SCROLL };
    let mut y = -30 + scroll;
    while y < ROAD_H {
        if y >= 0 && y + 16 <= ROAD_H {
            graphics::fill_rect(mid - 2, ry + y, 4, 16, graphics::COLOR_YELLOW);
        }
        y += 30;
    }

    unsafe {
        let px = rx + CAR_X;
        let py = ry + ROAD_H - 46;
        graphics::fill_rect(px + 4, py, 20, 36, graphics::COLOR_RED);
        graphics::fill_rect(px + 2, py + 6, 4, 8, graphics::COLOR_BLACK);
        graphics::fill_rect(px + 22, py + 6, 4, 8, graphics::COLOR_BLACK);
        graphics::fill_rect(px + 2, py + 22, 4, 8, graphics::COLOR_BLACK);
        graphics::fill_rect(px + 22, py + 22, 4, 8, graphics::COLOR_BLACK);
        graphics::fill_rect(px + 6, py + 8, 16, 10, 0x0038_BDF8);

        if OBS_Y >= -36 && OBS_Y <= ROAD_H {
            let ox = rx + OBS_X;
            let oy = ry + OBS_Y;
            graphics::fill_rect(ox + 4, oy, 20, 36, 0x0025_63EB);
            graphics::fill_rect(ox + 2, oy + 6, 4, 8, graphics::COLOR_BLACK);
            graphics::fill_rect(ox + 22, oy + 6, 4, 8, graphics::COLOR_BLACK);
            graphics::fill_rect(ox + 2, oy + 22, 4, 8, graphics::COLOR_BLACK);
            graphics::fill_rect(ox + 22, oy + 22, 4, 8, graphics::COLOR_BLACK);
            graphics::fill_rect(ox + 6, oy + 16, 16, 10, 0x0094_A3B8);
        }

        let dx = rx + ROAD_W + 16;
        graphics::draw_str(dx, ry + 10, "SPEED CAR RACER", 0x000F_172A, 0, true);
        let sbuf = format!("Score: {} pts", CAR_SCORE);
        graphics::draw_str(dx, ry + 40, &sbuf, 0x0016_A34A, 0, true);
        graphics::draw_str(dx, ry + 70, "Left / Right Arrows", 0x0047_5569, 0, true);
        graphics::draw_str(dx, ry + 90, "to steer car.", 0x0047_5569, 0, true);
        graphics::draw_str(dx, ry + 120, "Dodge traffic!", 0x000F_172A, 0, true);

        if CAR_CRASHED {
            graphics::fill_rect(dx, ry + 160, 130, 32, graphics::COLOR_RED);
            graphics::draw_str(dx + 12, ry + 168, "CRASHED!", graphics::COLOR_WHITE, 0, true);
            graphics::draw_str(dx, ry + 200, "Space to Restart", 0x000F_172A, 0, true);
        }
    }
}

fn car_key(_win: &mut gui::Window, key: u8) {
    unsafe {
        if key == keyboard::KEY_LEFT || key == b'a' || key == b'A' {
            if CAR_X > 6 {
                CAR_X -= 14;
            }
        } else if key == keyboard::KEY_RIGHT || key == b'd' || key == b'D' {
            if CAR_X < ROAD_W - 34 {
                CAR_X += 14;
            }
        } else if key == b' ' || key == b'r' || key == b'R' {
            car_reset();
        }
    }
}

pub fn car_racer_open() {
    car_reset();
    let win = gui::create_window("Speed Car 2D Racer", 280, 110, 390, 310, car_draw);
    win.on_key = Some(car_key);
}
