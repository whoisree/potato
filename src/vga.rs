use core::ptr;

const VGA_BUFFER: *mut u16 = 0xB8000 as *mut u16;
pub const BUFFER_WIDTH: usize = 80;
pub const BUFFER_HEIGHT: usize = 25;

#[allow(dead_code)]
#[repr(u8)]
#[derive(Clone, Copy)]
pub enum Color {
    Black = 0,
    Blue = 1,
    Green = 2,
    Cyan = 3,
    Red = 4,
    Magenta = 5,
    Brown = 6,
    LightGray = 7,
    DarkGray = 8,
    LightBlue = 9,
    LightGreen = 10,
    LightCyan = 11,
    LightRed = 12,
    Pink = 13,
    Yellow = 14,
    White = 15,
}

#[repr(transparent)]
#[derive(Clone, Copy)]
pub struct ColorCode(u8);

impl ColorCode {
    pub const fn new(foreground: Color, background: Color) -> Self {
        Self(((background as u8) << 4) | (foreground as u8))
    }
}

pub struct Writer {
    row: usize,
    col: usize,
    color: ColorCode,
}

impl Writer {
    pub const fn new(color: ColorCode) -> Self {
        Self {
            row: 0,
            col: 0,
            color,
        }
    }

    pub fn clear(&mut self) {
        let blank = self.encode(b' ');
        for idx in 0..(BUFFER_WIDTH * BUFFER_HEIGHT) {
            unsafe {
                ptr::write_volatile(VGA_BUFFER.add(idx), blank);
            }
        }
        self.row = 0;
        self.col = 0;
    }

    pub fn set_position(&mut self, row: usize, col: usize) {
        self.row = row.min(BUFFER_HEIGHT - 1);
        self.col = col.min(BUFFER_WIDTH - 1);
    }

    #[allow(dead_code)]
    pub fn set_color(&mut self, color: ColorCode) {
        self.color = color;
    }

    pub fn disable_cursor(&self) {
        unsafe {
            core::arch::asm!(
                "out dx, al",
                in("dx") 0x3D4u16,
                in("al") 0x0Au8,
                options(nomem, nostack, preserves_flags),
            );
            core::arch::asm!(
                "out dx, al",
                in("dx") 0x3D5u16,
                in("al") 0x20u8,
                options(nomem, nostack, preserves_flags),
            );
        }
    }

    pub fn write_str(&mut self, s: &str) {
        for byte in s.bytes() {
            self.write_byte(byte);
        }
    }

    pub fn write_byte(&mut self, byte: u8) {
        match byte {
            b'\n' => self.new_line(),
            b => {
                if self.col >= BUFFER_WIDTH {
                    self.new_line();
                }
                let idx = self.row * BUFFER_WIDTH + self.col;
                let cell = self.encode(b);
                unsafe {
                    ptr::write_volatile(VGA_BUFFER.add(idx), cell);
                }
                self.col += 1;
            }
        }
    }

    fn new_line(&mut self) {
        self.col = 0;
        if self.row + 1 < BUFFER_HEIGHT {
            self.row += 1;
        }
    }

    #[inline]
    fn encode(&self, byte: u8) -> u16 {
        ((self.color.0 as u16) << 8) | (byte as u16)
    }
}
