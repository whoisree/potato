use core::ptr;

use crate::font;
use crate::multiboot2::{FB_TYPE_RGB, FramebufferInfo};

pub struct Framebuffer {
    info: FramebufferInfo,
}

impl Framebuffer {
    pub fn new(info: FramebufferInfo) -> Option<Self> {
        if info.fb_type != FB_TYPE_RGB || (info.bpp != 32 && info.bpp != 24) {
            return None;
        }
        let fb_bytes = (info.pitch as u64).checked_mul(info.height as u64)?;
        let fb_end = info.addr.checked_add(fb_bytes)?;
        // boot.S only identity maps 4G
        if fb_end > 0x1_0000_0000 {
            return None;
        }
        Some(Self { info })
    }

    pub fn width(&self) -> usize {
        self.info.width as usize
    }

    pub fn height(&self) -> usize {
        self.info.height as usize
    }

    #[inline]
    fn pack_rgb(&self, r: u8, g: u8, b: u8) -> u32 {
        ((r as u32) << self.info.red_pos)
            | ((g as u32) << self.info.green_pos)
            | ((b as u32) << self.info.blue_pos)
    }

    #[inline]
    pub fn put_pixel(&mut self, x: usize, y: usize, r: u8, g: u8, b: u8) {
        if x >= self.width() || y >= self.height() {
            return;
        }
        let bpp = (self.info.bpp / 8) as usize;
        let offset = y * (self.info.pitch as usize) + x * bpp;
        let ptr = (self.info.addr as usize + offset) as *mut u8;
        let color = self.pack_rgb(r, g, b);

        unsafe {
            if self.info.bpp == 32 {
                ptr::write_volatile(ptr as *mut u32, color);
            } else {
                ptr::write_volatile(ptr, (color & 0xFF) as u8);
                ptr::write_volatile(ptr.add(1), ((color >> 8) & 0xFF) as u8);
                ptr::write_volatile(ptr.add(2), ((color >> 16) & 0xFF) as u8);
            }
        }
    }

    pub fn clear(&mut self, r: u8, g: u8, b: u8) {
        self.fill_rect(0, 0, self.width(), self.height(), r, g, b);
    }

    pub fn fill_rect(&mut self, x: usize, y: usize, w: usize, h: usize, r: u8, g: u8, b: u8) {
        let max_x = (x + w).min(self.width());
        let max_y = (y + h).min(self.height());
        let color = self.pack_rgb(r, g, b);
        let pitch = self.info.pitch as usize;

        if self.info.bpp == 32 {
            for py in y..max_y {
                let row_ptr = (self.info.addr as usize + py * pitch) as *mut u32;
                for px in x..max_x {
                    unsafe { ptr::write_volatile(row_ptr.add(px), color) };
                }
            }
        } else {
            for py in y..max_y {
                for px in x..max_x {
                    self.put_pixel(px, py, r, g, b);
                }
            }
        }
    }

    pub fn draw_char(
        &mut self,
        ch: u8,
        x: usize,
        y: usize,
        scale: usize,
        fg: (u8, u8, u8),
        bg: (u8, u8, u8),
    ) {
        let bits = font::glyph(ch);
        for (row_idx, row_bits) in bits.iter().enumerate() {
            for col_idx in 0..8 {
                let (r, g, b) = if (row_bits & (0x80 >> col_idx)) != 0 { fg } else { bg };
                for sy in 0..scale {
                    for sx in 0..scale {
                        self.put_pixel(x + col_idx * scale + sx, y + row_idx * scale + sy, r, g, b);
                    }
                }
            }
        }
    }

    pub fn draw_text_centered(&mut self, text: &str, y: usize, scale: usize, r: u8, g: u8, b: u8) {
        let char_w = 8 * scale;
        let start_x = self.width().saturating_sub(text.len() * char_w) / 2;

        for (i, byte) in text.bytes().enumerate() {
            let bits = font::glyph(byte);
            let gx = start_x + i * char_w;
            for (row_idx, row_bits) in bits.iter().enumerate() {
                for col_idx in 0..8 {
                    if (row_bits & (0x80 >> col_idx)) != 0 {
                        for sy in 0..scale {
                            for sx in 0..scale {
                                self.put_pixel(gx + col_idx * scale + sx, y + row_idx * scale + sy, r, g, b);
                            }
                        }
                    }
                }
            }
        }
    }

    pub fn draw_shade_art(&mut self, art: &[&str], top_y: usize, fg: (u8, u8, u8)) {
        let rows = art.len();
        let cols = art.iter().map(|l| l.chars().count()).max().unwrap_or(0);
        if rows == 0 || cols == 0 {
            return;
        }

        let avail_w = self.width().saturating_sub(32);
        let avail_h = self.height().saturating_sub(top_y + 24);

        // ~1:2 char aspect
        let mut cell_w = (avail_w / cols).max(1);
        let mut cell_h = cell_w * 2;
        if rows * cell_h > avail_h {
            cell_h = (avail_h / rows).max(1);
            cell_w = (cell_h / 2).max(1);
        }

        let start_x = self.width().saturating_sub(cols * cell_w) / 2;
        let start_y = top_y + avail_h.saturating_sub(rows * cell_h) / 2;

        for (r_idx, line) in art.iter().enumerate() {
            let cy = start_y + r_idx * cell_h;
            for (c_idx, ch) in line.chars().enumerate() {
                if ch == ' ' {
                    continue;
                }
                let cx = start_x + c_idx * cell_w;
                for dy in 0..cell_h {
                    for dx in 0..cell_w {
                        let px = cx + dx;
                        let py = cy + dy;
                        let lit = match ch {
                            '█' => true,
                            '▓' => !((px & 1) == 1 && (py & 1) == 1),
                            '▒' => ((px + py) & 1) == 0,
                            '░' => (px & 1) == 0 && (py & 1) == 0,
                            _ => false,
                        };
                        if lit {
                            self.put_pixel(px, py, fg.0, fg.1, fg.2);
                        }
                    }
                }
            }
        }
    }
}
