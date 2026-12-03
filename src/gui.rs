use crate::fb::Framebuffer;
use crate::font;
use crate::mouse::{GuiInput, Ps2Input};
use crate::sys::{self, SysInfo};

const MAX_W: usize = 1280;
const MAX_H: usize = 1024;

// 5M bss backbuf so desktop redraws don't flicker
static mut BACKBUF: [u32; MAX_W * MAX_H] = [0; MAX_W * MAX_H];

const PAINT_W: usize = 260;
const PAINT_H: usize = 170;
static mut PAINT_CANVAS: [u32; PAINT_W * PAINT_H] = [0x0018_1B24; PAINT_W * PAINT_H];

const TASKBAR_H: i32 = 38;
const TITLEBAR_H: i32 = 26;

const PALETTE: [u32; 8] = [
    0xFFE040, 0xFFFFFF, 0xFF5555, 0x50FA7B, 0x55CCFF, 0xBD93F9, 0xFF9F43, 0x181B24,
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum AppKind {
    Welcome,
    SysInfo,
    Paint,
}

#[derive(Clone, Copy)]
struct Window {
    kind: AppKind,
    title: &'static str,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    open: bool,
}

#[derive(Clone, Copy)]
struct DesktopIcon {
    label: &'static str,
    badge: &'static str,
    color: u32,
    y: i32,
}

const ICONS: [DesktopIcon; 4] = [
    DesktopIcon { label: "About", badge: "PTT", color: 0xE6B830, y: 26 },
    DesktopIcon { label: "SysInfo", badge: "CPU", color: 0x45B7D1, y: 118 },
    DesktopIcon { label: "Paint", badge: "ART", color: 0xFF6B81, y: 210 },
    DesktopIcon { label: "Shell", badge: ">_", color: 0x50FA7B, y: 302 },
];

const CURSOR_W: usize = 12;
const CURSOR_H: usize = 16;
const CURSOR_BMP: [[u8; CURSOR_W]; CURSOR_H] = [
    [1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    [1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    [1, 2, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    [1, 2, 2, 1, 0, 0, 0, 0, 0, 0, 0, 0],
    [1, 2, 2, 2, 1, 0, 0, 0, 0, 0, 0, 0],
    [1, 2, 2, 2, 2, 1, 0, 0, 0, 0, 0, 0],
    [1, 2, 2, 2, 2, 2, 1, 0, 0, 0, 0, 0],
    [1, 2, 2, 2, 2, 2, 2, 1, 0, 0, 0, 0],
    [1, 2, 2, 2, 2, 2, 2, 2, 1, 0, 0, 0],
    [1, 2, 2, 2, 2, 2, 2, 2, 2, 1, 0, 0],
    [1, 2, 2, 2, 2, 2, 1, 1, 1, 1, 1, 0],
    [1, 2, 2, 1, 2, 2, 1, 0, 0, 0, 0, 0],
    [1, 2, 1, 0, 1, 2, 2, 1, 0, 0, 0, 0],
    [1, 1, 0, 0, 1, 2, 2, 1, 0, 0, 0, 0],
    [0, 0, 0, 0, 0, 1, 2, 2, 1, 0, 0, 0],
    [0, 0, 0, 0, 0, 0, 1, 1, 0, 0, 0, 0],
];

struct Canvas {
    w: usize,
    h: usize,
}

impl Canvas {
    #[inline]
    fn put(&mut self, x: i32, y: i32, rgb: u32) {
        if x < 0 || y < 0 {
            return;
        }
        let (ux, uy) = (x as usize, y as usize);
        if ux < self.w && uy < self.h {
            unsafe { BACKBUF[uy * self.w + ux] = rgb };
        }
    }

    fn fill_rect(&mut self, x: i32, y: i32, w: i32, h: i32, rgb: u32) {
        let x0 = x.max(0) as usize;
        let y0 = y.max(0) as usize;
        let x1 = (x + w).min(self.w as i32).max(0) as usize;
        let y1 = (y + h).min(self.h as i32).max(0) as usize;
        if x0 >= x1 || y0 >= y1 {
            return;
        }
        unsafe {
            for py in y0..y1 {
                let row = py * self.w;
                for px in x0..x1 {
                    BACKBUF[row + px] = rgb;
                }
            }
        }
    }

    fn stroke_rect(&mut self, x: i32, y: i32, w: i32, h: i32, rgb: u32) {
        self.fill_rect(x, y, w, 1, rgb);
        self.fill_rect(x, y + h - 1, w, 1, rgb);
        self.fill_rect(x, y, 1, h, rgb);
        self.fill_rect(x + w - 1, y, 1, h, rgb);
    }

    fn draw_text(&mut self, text: &str, x: i32, y: i32, scale: i32, rgb: u32) {
        let mut cx = x;
        for byte in text.bytes() {
            let bits = font::glyph(byte);
            for (r, row_bits) in bits.iter().enumerate() {
                for c in 0..8 {
                    if (row_bits & (0x80 >> c)) != 0 {
                        self.fill_rect(
                            cx + (c as i32) * scale,
                            y + (r as i32) * scale,
                            scale,
                            scale,
                            rgb,
                        );
                    }
                }
            }
            cx += 8 * scale;
        }
    }

    fn draw_wallpaper(&mut self) {
        let (w, h) = (self.w, self.h);
        unsafe {
            for y in 0..h {
                let r = 18 + (y * 22 / h.max(1)) as u32;
                let g = 22 + (y * 26 / h.max(1)) as u32;
                let b = 42 + (y * 34 / h.max(1)) as u32;
                let color = (r << 16) | (g << 8) | b;
                let row = y * w;
                for x in 0..w {
                    BACKBUF[row + x] = color;
                }
            }
        }

        let wx = (self.w as i32) - 210;
        let wy = (self.h as i32) - TASKBAR_H - 42;
        self.draw_text("POTATO DE v0.1", wx, wy, 1, 0x4A5878);
        self.draw_text("ESC -> shell", wx, wy + 14, 1, 0x3D4966);
    }

    fn present_full(&self, fb: &mut Framebuffer, cursor_x: i32, cursor_y: i32) {
        self.restore_rect_to_fb(fb, 0, 0, self.w, self.h);
        draw_cursor_to_fb(fb, cursor_x, cursor_y);
    }

    fn restore_rect_to_fb(&self, fb: &mut Framebuffer, x: i32, y: i32, w: usize, h: usize) {
        let x0 = x.max(0) as usize;
        let y0 = y.max(0) as usize;
        let x1 = (x + w as i32).min(self.w as i32).max(0) as usize;
        let y1 = (y + h as i32).min(self.h as i32).max(0) as usize;
        for py in y0..y1 {
            let row = py * self.w;
            for px in x0..x1 {
                let c = unsafe { BACKBUF[row + px] };
                fb.put_pixel(px, py, ((c >> 16) & 0xFF) as u8, ((c >> 8) & 0xFF) as u8, (c & 0xFF) as u8);
            }
        }
    }
}

fn draw_cursor_to_fb(fb: &mut Framebuffer, cx: i32, cy: i32) {
    for r in 0..CURSOR_H {
        for c in 0..CURSOR_W {
            let (px, py) = (cx + c as i32, cy + r as i32);
            if px < 0 || py < 0 {
                continue;
            }
            match CURSOR_BMP[r][c] {
                1 => fb.put_pixel(px as usize, py as usize, 10, 10, 14),
                2 => fb.put_pixel(px as usize, py as usize, 255, 255, 255),
                _ => {}
            }
        }
    }
}

fn clear_paint_canvas() {
    unsafe {
        let ptr = (&raw mut PAINT_CANVAS).cast::<u32>();
        for i in 0..(PAINT_W * PAINT_H) {
            ptr.add(i).write(0x181B24);
        }
    }
}

pub fn run(fb: &mut Framebuffer, info: SysInfo) {
    let w = fb.width().min(MAX_W);
    let h = fb.height().min(MAX_H);
    let mut canvas = Canvas { w, h };

    clear_paint_canvas();

    let mut input = Ps2Input::new();
    input.init_mouse();

    let mut windows = [
        Window { kind: AppKind::Welcome, title: "Welcome", x: 130, y: 70, w: 420, h: 220, open: true },
        Window { kind: AppKind::SysInfo, title: "System Info", x: 575, y: 140, w: 400, h: 240, open: true },
        Window { kind: AppKind::Paint, title: "Potato Paint", x: 240, y: 320, w: 300, h: 270, open: false },
    ];
    let mut z_order: [usize; 3] = [2, 1, 0];

    let mut start_open = false;
    let mut paint_col: usize = 0;

    let mut cursor_x = (w as i32) / 2;
    let mut cursor_y = (h as i32) / 2;
    let mut prev_left = false;
    let mut dragging: Option<(usize, i32, i32)> = None;

    let mut last_hms = sys::rtc_hms();
    let mut ticks: u32 = 0;
    let mut dirty = true;

    loop {
        if dirty {
            render_desktop(&mut canvas, &windows, &z_order, start_open, paint_col, &info, last_hms);
            canvas.present_full(fb, cursor_x, cursor_y);
            dirty = false;
        }

        ticks = ticks.wrapping_add(1);
        if (ticks & 0x3FFF) == 0 {
            let hms = sys::rtc_hms();
            if hms != last_hms {
                last_hms = hms;
                dirty = true;
                continue;
            }
        }

        match input.poll() {
            GuiInput::None => core::hint::spin_loop(),
            GuiInput::KeyEscape => return,
            GuiInput::KeyArrow(dx, dy) => {
                let (ox, oy) = (cursor_x, cursor_y);
                cursor_x = (cursor_x + dx).clamp(0, (w as i32) - 1);
                cursor_y = (cursor_y + dy).clamp(0, (h as i32) - 1);
                canvas.restore_rect_to_fb(fb, ox, oy, CURSOR_W, CURSOR_H);
                draw_cursor_to_fb(fb, cursor_x, cursor_y);
            }
            GuiInput::KeyEnter => {
                let exit = handle_click(
                    cursor_x,
                    cursor_y,
                    h as i32,
                    &mut windows,
                    &mut z_order,
                    &mut start_open,
                    &mut paint_col,
                    &mut dragging,
                );
                dragging = None;
                if exit {
                    return;
                }
                dirty = true;
            }
            GuiInput::Mouse(pkt) => {
                let (ox, oy) = (cursor_x, cursor_y);
                cursor_x = (cursor_x + pkt.dx).clamp(0, (w as i32) - 1);
                cursor_y = (cursor_y + pkt.dy).clamp(0, (h as i32) - 1);

                let just_pressed = pkt.left && !prev_left;
                let just_released = !pkt.left && prev_left;
                prev_left = pkt.left;

                if just_released {
                    dragging = None;
                }

                if just_pressed {
                    if handle_click(
                        cursor_x,
                        cursor_y,
                        h as i32,
                        &mut windows,
                        &mut z_order,
                        &mut start_open,
                        &mut paint_col,
                        &mut dragging,
                    ) {
                        return;
                    }
                    dirty = true;
                } else if pkt.left {
                    if let Some((win_idx, gx, gy)) = dragging {
                        let nx = (cursor_x - gx).clamp(0, (w as i32) - 60);
                        let ny = (cursor_y - gy).clamp(0, (h as i32) - TASKBAR_H - TITLEBAR_H);
                        if windows[win_idx].x != nx || windows[win_idx].y != ny {
                            windows[win_idx].x = nx;
                            windows[win_idx].y = ny;
                            dirty = true;
                        }
                    } else if try_paint_stroke(cursor_x, cursor_y, &windows, &z_order, paint_col) {
                        dirty = true;
                    }
                } else if pkt.right && try_paint_stroke(cursor_x, cursor_y, &windows, &z_order, 7) {
                    dirty = true;
                }

                if !dirty && (cursor_x != ox || cursor_y != oy) {
                    // redraw cursor rect only
                    canvas.restore_rect_to_fb(fb, ox, oy, CURSOR_W, CURSOR_H);
                    draw_cursor_to_fb(fb, cursor_x, cursor_y);
                }
            }
        }
    }
}

fn bring_to_front(z_order: &mut [usize; 3], target: usize) {
    if let Some(pos) = z_order.iter().position(|&id| id == target) {
        for i in pos..2 {
            z_order[i] = z_order[i + 1];
        }
        z_order[2] = target;
    }
}

fn open_window(windows: &mut [Window; 3], z_order: &mut [usize; 3], idx: usize) {
    windows[idx].open = true;
    bring_to_front(z_order, idx);
}

#[allow(clippy::too_many_arguments)]
fn handle_click(
    mx: i32,
    my: i32,
    screen_h: i32,
    windows: &mut [Window; 3],
    z_order: &mut [usize; 3],
    start_open: &mut bool,
    paint_col: &mut usize,
    dragging: &mut Option<(usize, i32, i32)>,
) -> bool {
    let tb_y = screen_h - TASKBAR_H;

    if *start_open {
        let (menu_x, menu_w, menu_h) = (6, 186, 166);
        let menu_y = tb_y - menu_h - 4;
        if hit(mx, my, menu_x, menu_y, menu_w, menu_h) {
            let item = (my - menu_y - 8) / 30;
            *start_open = false;
            match item {
                0..=2 => open_window(windows, z_order, item as usize),
                3 => return true,
                4 => sys::reboot(),
                _ => {}
            }
            return false;
        }
        *start_open = false;
    }

    if my >= tb_y {
        if hit(mx, my, 6, tb_y + 5, 108, TASKBAR_H - 10) {
            *start_open = !*start_open;
            return false;
        }
        let mut bx = 124;
        for idx in 0..windows.len() {
            if windows[idx].open {
                if hit(mx, my, bx, tb_y + 5, 152, TASKBAR_H - 10) {
                    bring_to_front(z_order, idx);
                    return false;
                }
                bx += 160;
            }
        }
        return false;
    }

    for z_idx in (0..z_order.len()).rev() {
        let win_idx = z_order[z_idx];
        let win = windows[win_idx];
        if !win.open || !hit(mx, my, win.x, win.y, win.w, win.h) {
            continue;
        }

        bring_to_front(z_order, win_idx);

        if hit(mx, my, win.x + win.w - 24, win.y + 4, 18, 18) {
            windows[win_idx].open = false;
            return false;
        }

        if my < win.y + TITLEBAR_H {
            *dragging = Some((win_idx, mx - win.x, my - win.y));
            return false;
        }

        match win.kind {
            AppKind::Welcome => {
                if hit(mx, my, win.x + 20, win.y + win.h - 42, 118, 28) {
                    open_window(windows, z_order, 2);
                } else if hit(mx, my, win.x + 150, win.y + win.h - 42, 122, 28) {
                    return true;
                } else if hit(mx, my, win.x + 284, win.y + win.h - 42, 92, 28) {
                    sys::reboot();
                }
            }
            AppKind::Paint => {
                let pal_y = win.y + TITLEBAR_H + 10;
                for i in 0..PALETTE.len() {
                    if hit(mx, my, win.x + 16 + (i as i32) * 24, pal_y, 20, 20) {
                        *paint_col = i;
                        return false;
                    }
                }
                if hit(mx, my, win.x + win.w - 68, pal_y, 54, 20) {
                    clear_paint_canvas();
                    return false;
                }
                let _ = try_paint_stroke(mx, my, windows, z_order, *paint_col);
            }
            AppKind::SysInfo => {}
        }
        return false;
    }

    for (idx, icon) in ICONS.iter().enumerate() {
        if hit(mx, my, 20, icon.y, 72, 74) {
            if idx == 3 {
                return true;
            }
            open_window(windows, z_order, idx);
            return false;
        }
    }

    false
}

fn try_paint_stroke(
    mx: i32,
    my: i32,
    windows: &[Window; 3],
    z_order: &[usize; 3],
    color_idx: usize,
) -> bool {
    if z_order[2] != 2 || !windows[2].open {
        return false;
    }
    let win = windows[2];
    let (cx, cy) = (win.x + 20, win.y + TITLEBAR_H + 40);
    if !hit(mx, my, cx, cy, PAINT_W as i32, PAINT_H as i32) {
        return false;
    }

    let (lx, ly) = (mx - cx, my - cy);
    let color = PALETTE[color_idx];
    for dy in -2..=2 {
        for dx in -2..=2 {
            let (px, py) = (lx + dx, ly + dy);
            if px >= 0 && py >= 0 && (px as usize) < PAINT_W && (py as usize) < PAINT_H {
                unsafe { PAINT_CANVAS[(py as usize) * PAINT_W + (px as usize)] = color };
            }
        }
    }
    true
}

#[inline]
fn hit(mx: i32, my: i32, x: i32, y: i32, w: i32, h: i32) -> bool {
    mx >= x && mx < x + w && my >= y && my < y + h
}

fn render_desktop(
    canvas: &mut Canvas,
    windows: &[Window; 3],
    z_order: &[usize; 3],
    start_open: bool,
    paint_col: usize,
    info: &SysInfo,
    hms: (u8, u8, u8),
) {
    canvas.draw_wallpaper();

    for icon in &ICONS {
        let (ix, iy) = (26, icon.y);
        canvas.fill_rect(ix + 3, iy + 3, 52, 48, 0x10131E);
        canvas.fill_rect(ix, iy, 52, 48, 0x252B3F);
        canvas.stroke_rect(ix, iy, 52, 48, icon.color);
        canvas.fill_rect(ix + 4, iy + 4, 44, 40, icon.color);
        let badge_x = ix + 26 - ((icon.badge.len() as i32) * 8) / 2;
        canvas.draw_text(icon.badge, badge_x, iy + 20, 1, 0x11131C);

        let lbl_x = ix + 26 - ((icon.label.len() as i32) * 8) / 2;
        canvas.draw_text(icon.label, lbl_x + 1, iy + 55, 1, 0x0B0D14);
        canvas.draw_text(icon.label, lbl_x, iy + 54, 1, 0xECEFF8);
    }

    for (z_pos, &win_idx) in z_order.iter().enumerate() {
        let win = windows[win_idx];
        if win.open {
            render_window(canvas, &win, z_pos == z_order.len() - 1, paint_col, info);
        }
    }

    let tb_y = (canvas.h as i32) - TASKBAR_H;
    canvas.fill_rect(0, tb_y, canvas.w as i32, TASKBAR_H, 0x171A26);
    canvas.fill_rect(0, tb_y, canvas.w as i32, 2, 0x3A4360);

    let start_bg = if start_open { 0xFFD84D } else { 0xE6B830 };
    canvas.fill_rect(6, tb_y + 5, 108, TASKBAR_H - 10, start_bg);
    canvas.stroke_rect(6, tb_y + 5, 108, TASKBAR_H - 10, 0xFFF0A6);
    canvas.draw_text("POTATO", 18, tb_y + 12, 2, 0x14161F);

    let mut bx = 124;
    for (idx, win) in windows.iter().enumerate() {
        if !win.open {
            continue;
        }
        let is_top = z_order[2] == idx;
        let bg = if is_top { 0x353E5C } else { 0x23283B };
        let border = if is_top { 0xE6B830 } else { 0x454F6E };
        canvas.fill_rect(bx, tb_y + 5, 152, TASKBAR_H - 10, bg);
        canvas.stroke_rect(bx, tb_y + 5, 152, TASKBAR_H - 10, border);
        canvas.draw_text(&win.title[..win.title.len().min(16)], bx + 10, tb_y + 15, 1, 0xEAEFF9);
        bx += 160;
    }

    let mut clock_buf = [0u8; 8];
    format_hms(hms, &mut clock_buf);
    let clock_str = core::str::from_utf8(&clock_buf).unwrap_or("00:00:00");
    let clock_x = (canvas.w as i32) - 94;
    canvas.fill_rect(clock_x - 10, tb_y + 6, 94, TASKBAR_H - 12, 0x222738);
    canvas.stroke_rect(clock_x - 10, tb_y + 6, 94, TASKBAR_H - 12, 0x3F4969);
    canvas.draw_text(clock_str, clock_x + 4, tb_y + 15, 1, 0xFFE040);

    if start_open {
        let (menu_x, menu_w, menu_h) = (6, 186, 166);
        let menu_y = tb_y - menu_h - 4;
        canvas.fill_rect(menu_x + 4, menu_y + 4, menu_w, menu_h, 0x0B0D14);
        canvas.fill_rect(menu_x, menu_y, menu_w, menu_h, 0x202536);
        canvas.stroke_rect(menu_x, menu_y, menu_w, menu_h, 0xE6B830);

        let items = [
            ("About Potato", 0xEAEFF9),
            ("System Info", 0x55CCFF),
            ("Potato Paint", 0xFF8DA1),
            ("Back to CLI", 0x50FA7B),
            ("Reboot", 0xFF6B6B),
        ];
        for (i, &(label, color)) in items.iter().enumerate() {
            let iy = menu_y + 8 + (i as i32) * 30;
            canvas.fill_rect(menu_x + 6, iy, menu_w - 12, 24, 0x2B3247);
            canvas.draw_text(label, menu_x + 16, iy + 8, 1, color);
        }
    }
}

fn render_window(canvas: &mut Canvas, win: &Window, focused: bool, paint_col: usize, info: &SysInfo) {
    canvas.fill_rect(win.x + 6, win.y + 6, win.w, win.h, 0x0B0E17);
    canvas.fill_rect(win.x, win.y, win.w, win.h, 0x1E2230);
    canvas.stroke_rect(win.x, win.y, win.w, win.h, if focused { 0xE6B830 } else { 0x454E6B });

    let tb_col = if focused { 0xE6B830 } else { 0x353D55 };
    let title_fg = if focused { 0x14161F } else { 0xCBD3E8 };
    canvas.fill_rect(win.x + 1, win.y + 1, win.w - 2, TITLEBAR_H - 1, tb_col);
    canvas.draw_text(win.title, win.x + 10, win.y + 9, 1, title_fg);

    let (close_x, close_y) = (win.x + win.w - 24, win.y + 4);
    canvas.fill_rect(close_x, close_y, 18, 18, 0xE04F5F);
    canvas.draw_text("X", close_x + 5, close_y + 5, 1, 0xFFFFFF);

    let (bx, by) = (win.x + 18, win.y + TITLEBAR_H + 14);

    match win.kind {
        AppKind::Welcome => {
            canvas.draw_text("Welcome to Potato DE!", bx, by, 2, 0xFFE040);
            canvas.draw_text("Real x86_64 GUI written in Rust + ASM.", bx, by + 32, 1, 0xDCE3F2);
            canvas.draw_text("- Drag windows by their title bar", bx, by + 56, 1, 0xA8B5D1);
            canvas.draw_text("- Click icons or POTATO Start menu", bx, by + 74, 1, 0xA8B5D1);
            canvas.draw_text("- Try Potato Paint to draw with mouse!", bx, by + 92, 1, 0xA8B5D1);
            canvas.draw_text("- Press ESC anytime to return to CLI", bx, by + 110, 1, 0xA8B5D1);

            draw_button(canvas, win.x + 20, win.y + win.h - 42, 118, 28, "Open Paint", 0xFF6B81);
            draw_button(canvas, win.x + 150, win.y + win.h - 42, 122, 28, "Back to CLI", 0x50FA7B);
            draw_button(canvas, win.x + 284, win.y + win.h - 42, 92, 28, "Reboot", 0xE04F5F);
        }
        AppKind::SysInfo => {
            canvas.draw_text("potato is swag", bx, by, 1, 0xFFE040);
            canvas.draw_text("potato is life", bx, by + 14, 1, 0xFFE040);
            canvas.draw_text("potato is everything", bx, by + 28, 1, 0xFFE040);
            canvas.draw_text("potato > linux > windows > macos", bx, by + 42, 1, 0xFFE040);
            canvas.fill_rect(bx, by + 60, win.w - 36, 1, 0x3D4663);

            let mut cpu_buf = [0u8; 48];
            let cpu_len = sys::cpu_name(&mut cpu_buf).min(32);
            let cpu_str = core::str::from_utf8(&cpu_buf[..cpu_len]).unwrap_or("x86_64");

            let mut nbuf = [0u8; 20];
            let mut ly = by + 72;

            canvas.draw_text("OS: ", bx, ly, 1, 0x55CCFF);
            canvas.draw_text("Potato OS 0.1 x86_64", bx + 64, ly, 1, 0xECEFF8);
            ly += 18;

            canvas.draw_text("CPU:", bx, ly, 1, 0x55CCFF);
            canvas.draw_text(cpu_str, bx + 64, ly, 1, 0xECEFF8);
            ly += 18;

            canvas.draw_text("RAM:", bx, ly, 1, 0x55CCFF);
            let ram_s = sys::fmt_u64(info.ram_mib, &mut nbuf);
            canvas.draw_text(ram_s, bx + 64, ly, 1, 0xECEFF8);
            canvas.draw_text(" MiB", bx + 64 + (ram_s.len() as i32) * 8, ly, 1, 0xECEFF8);
            ly += 18;

            canvas.draw_text("RES:", bx, ly, 1, 0x55CCFF);
            let w_s = sys::fmt_u64(info.res_width as u64, &mut nbuf);
            let mut rx = bx + 64;
            canvas.draw_text(w_s, rx, ly, 1, 0xECEFF8);
            rx += (w_s.len() as i32) * 8;
            canvas.draw_text("x", rx, ly, 1, 0xECEFF8);
            rx += 8;
            let h_s = sys::fmt_u64(info.res_height as u64, &mut nbuf);
            canvas.draw_text(h_s, rx, ly, 1, 0xECEFF8);
            ly += 18;

            canvas.draw_text("UP: ", bx, ly, 1, 0x55CCFF);
            let up_s = sys::fmt_u64(sys::uptime_seconds(info.boot_rtc_secs) as u64, &mut nbuf);
            canvas.draw_text(up_s, bx + 64, ly, 1, 0xECEFF8);
            canvas.draw_text("s", bx + 64 + (up_s.len() as i32) * 8, ly, 1, 0xECEFF8);
        }
        AppKind::Paint => {
            let pal_y = win.y + TITLEBAR_H + 10;
            for (i, &col) in PALETTE.iter().enumerate() {
                let sx = win.x + 16 + (i as i32) * 24;
                canvas.fill_rect(sx, pal_y, 20, 20, col);
                canvas.stroke_rect(sx, pal_y, 20, 20, if i == paint_col { 0xFFFFFF } else { 0x454E6B });
            }
            draw_button(canvas, win.x + win.w - 68, pal_y, 54, 20, "Clear", 0x454E6B);

            let (cx, cy) = (win.x + 20, win.y + TITLEBAR_H + 40);
            canvas.stroke_rect(cx - 1, cy - 1, (PAINT_W as i32) + 2, (PAINT_H as i32) + 2, 0x566185);
            for py in 0..PAINT_H {
                for px in 0..PAINT_W {
                    let col = unsafe { PAINT_CANVAS[py * PAINT_W + px] };
                    canvas.put(cx + px as i32, cy + py as i32, col);
                }
            }
        }
    }
}

fn draw_button(canvas: &mut Canvas, x: i32, y: i32, w: i32, h: i32, label: &str, accent: u32) {
    canvas.fill_rect(x, y, w, h, 0x2C334A);
    canvas.stroke_rect(x, y, w, h, accent);
    let tx = x + (w - (label.len() as i32) * 8) / 2;
    let ty = y + (h - 8) / 2;
    canvas.draw_text(label, tx, ty, 1, 0xF0F4FF);
}

fn format_hms((h, m, s): (u8, u8, u8), out: &mut [u8; 8]) {
    out[0] = b'0' + (h / 10);
    out[1] = b'0' + (h % 10);
    out[2] = b':';
    out[3] = b'0' + (m / 10);
    out[4] = b'0' + (m % 10);
    out[5] = b':';
    out[6] = b'0' + (s / 10);
    out[7] = b'0' + (s % 10);
}
