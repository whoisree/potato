use crate::io::{inb, outb};

#[derive(Clone, Copy)]
pub struct MousePacket {
    pub dx: i32,
    pub dy: i32,
    pub left: bool,
    pub right: bool,
}

#[derive(Clone, Copy)]
pub enum GuiInput {
    None,
    Mouse(MousePacket),
    KeyEscape,
    KeyArrow(i32, i32),
    KeyEnter,
}

pub struct Ps2Input {
    cycle: u8,
    pkt: [u8; 3],
    ext_kb: bool,
}

impl Ps2Input {
    pub const fn new() -> Self {
        Self {
            cycle: 0,
            pkt: [0; 3],
            ext_kb: false,
        }
    }

    pub fn init_mouse(&mut self) {
        self.cycle = 0;
        self.ext_kb = false;

        unsafe {
            self.flush();

            wait_write();
            outb(0x64, 0xA8);

            wait_write();
            outb(0x64, 0x20);
            if let Some(mut cfg) = read_timeout() {
                // enable aux clk, keep irq1/12 masked since we poll
                cfg &= !0x23;
                wait_write();
                outb(0x64, 0x60);
                wait_write();
                outb(0x60, cfg);
            }

            mouse_cmd(0xF6);
            let _ = read_timeout();
            mouse_cmd(0xF4);
            let _ = read_timeout();

            self.flush();
        }
    }

    pub fn flush(&mut self) {
        for _ in 0..64 {
            if (unsafe { inb(0x64) } & 0x01) == 0 {
                break;
            }
            let _ = unsafe { inb(0x60) };
        }
        self.cycle = 0;
        self.ext_kb = false;
    }

    pub fn poll(&mut self) -> GuiInput {
        let status = unsafe { inb(0x64) };
        if (status & 0x01) == 0 {
            return GuiInput::None;
        }

        let byte = unsafe { inb(0x60) };

        if (status & 0x20) != 0 {
            // bit 3 must be 1 on byte 0, otherwise resync
            if self.cycle == 0 && (byte & 0x08) == 0 {
                return GuiInput::None;
            }
            self.pkt[self.cycle as usize] = byte;
            self.cycle += 1;
            if self.cycle == 3 {
                self.cycle = 0;
                let (b0, b1, b2) = (self.pkt[0], self.pkt[1], self.pkt[2]);
                if (b0 & 0xC0) != 0 {
                    return GuiInput::None;
                }

                let dx = if (b0 & 0x10) != 0 { (b1 as i32) - 256 } else { b1 as i32 };
                // ps2 y is inverted
                let dy = if (b0 & 0x20) != 0 { (b2 as i32) - 256 } else { b2 as i32 };

                return GuiInput::Mouse(MousePacket {
                    dx,
                    dy: -dy,
                    left: (b0 & 0x01) != 0,
                    right: (b0 & 0x02) != 0,
                });
            }
            return GuiInput::None;
        }

        if byte == 0xE0 {
            self.ext_kb = true;
            return GuiInput::None;
        }
        let is_ext = self.ext_kb;
        self.ext_kb = false;

        if (byte & 0x80) != 0 {
            return GuiInput::None;
        }

        if is_ext {
            return match byte {
                0x48 => GuiInput::KeyArrow(0, -16),
                0x50 => GuiInput::KeyArrow(0, 16),
                0x4B => GuiInput::KeyArrow(-16, 0),
                0x4D => GuiInput::KeyArrow(16, 0),
                _ => GuiInput::None,
            };
        }

        match byte {
            0x01 => GuiInput::KeyEscape,
            0x1C | 0x39 => GuiInput::KeyEnter,
            _ => GuiInput::None,
        }
    }
}

unsafe fn wait_write() {
    for _ in 0..100_000 {
        if (unsafe { inb(0x64) } & 0x02) == 0 {
            return;
        }
    }
}

unsafe fn read_timeout() -> Option<u8> {
    for _ in 0..100_000 {
        if (unsafe { inb(0x64) } & 0x01) != 0 {
            return Some(unsafe { inb(0x60) });
        }
    }
    None
}

unsafe fn mouse_cmd(cmd: u8) {
    unsafe {
        wait_write();
        outb(0x64, 0xD4);
        wait_write();
        outb(0x60, cmd);
    }
}
