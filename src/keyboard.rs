use crate::io::inb;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Char(u8),
    Enter,
    Backspace,
}

pub struct Keyboard {
    lshift: bool,
    rshift: bool,
    caps: bool,
    ext: bool,
}

impl Keyboard {
    pub const fn new() -> Self {
        Self {
            lshift: false,
            rshift: false,
            caps: false,
            ext: false,
        }
    }

    pub fn flush(&mut self) {
        for _ in 0..64 {
            if (unsafe { inb(0x64) } & 0x01) == 0 {
                break;
            }
            let _ = unsafe { inb(0x60) };
        }
        self.ext = false;
    }

    pub fn read_key(&mut self) -> Key {
        loop {
            let status = unsafe { inb(0x64) };
            if (status & 0x01) == 0 {
                core::hint::spin_loop();
                continue;
            }

            let sc = unsafe { inb(0x60) };

            // aux bit set = mouse packet, drop it
            if (status & 0x20) != 0 {
                continue;
            }

            if sc == 0xE0 {
                self.ext = true;
                continue;
            }
            if self.ext {
                self.ext = false;
                continue;
            }

            match sc {
                0x2A => { self.lshift = true; continue; }
                0xAA => { self.lshift = false; continue; }
                0x36 => { self.rshift = true; continue; }
                0xB6 => { self.rshift = false; continue; }
                0x3A => { self.caps = !self.caps; continue; }
                _ => {}
            }

            if (sc & 0x80) != 0 {
                continue;
            }

            match sc {
                0x1C => return Key::Enter,
                0x0E => return Key::Backspace,
                _ => {
                    if let Some(ch) = self.decode(sc) {
                        return Key::Char(ch);
                    }
                }
            }
        }
    }

    fn decode(&self, code: u8) -> Option<u8> {
        let shift = self.lshift || self.rshift;
        let upper = shift ^ self.caps;

        let ch = match code {
            0x02 => if shift { b'!' } else { b'1' },
            0x03 => if shift { b'@' } else { b'2' },
            0x04 => if shift { b'#' } else { b'3' },
            0x05 => if shift { b'$' } else { b'4' },
            0x06 => if shift { b'%' } else { b'5' },
            0x07 => if shift { b'^' } else { b'6' },
            0x08 => if shift { b'&' } else { b'7' },
            0x09 => if shift { b'*' } else { b'8' },
            0x0A => if shift { b'(' } else { b'9' },
            0x0B => if shift { b')' } else { b'0' },
            0x0C => if shift { b'_' } else { b'-' },
            0x0D => if shift { b'+' } else { b'=' },

            0x10 => if upper { b'Q' } else { b'q' },
            0x11 => if upper { b'W' } else { b'w' },
            0x12 => if upper { b'E' } else { b'e' },
            0x13 => if upper { b'R' } else { b'r' },
            0x14 => if upper { b'T' } else { b't' },
            0x15 => if upper { b'Y' } else { b'y' },
            0x16 => if upper { b'U' } else { b'u' },
            0x17 => if upper { b'I' } else { b'i' },
            0x18 => if upper { b'O' } else { b'o' },
            0x19 => if upper { b'P' } else { b'p' },
            0x1A => if shift { b'{' } else { b'[' },
            0x1B => if shift { b'}' } else { b']' },

            0x1E => if upper { b'A' } else { b'a' },
            0x1F => if upper { b'S' } else { b's' },
            0x20 => if upper { b'D' } else { b'd' },
            0x21 => if upper { b'F' } else { b'f' },
            0x22 => if upper { b'G' } else { b'g' },
            0x23 => if upper { b'H' } else { b'h' },
            0x24 => if upper { b'J' } else { b'j' },
            0x25 => if upper { b'K' } else { b'k' },
            0x26 => if upper { b'L' } else { b'l' },
            0x27 => if shift { b':' } else { b';' },
            0x28 => if shift { b'"' } else { b'\'' },
            0x29 => if shift { b'~' } else { b'`' },
            0x2B => if shift { b'|' } else { b'\\' },

            0x2C => if upper { b'Z' } else { b'z' },
            0x2D => if upper { b'X' } else { b'x' },
            0x2E => if upper { b'C' } else { b'c' },
            0x2F => if upper { b'V' } else { b'v' },
            0x30 => if upper { b'B' } else { b'b' },
            0x31 => if upper { b'N' } else { b'n' },
            0x32 => if upper { b'M' } else { b'm' },
            0x33 => if shift { b'<' } else { b',' },
            0x34 => if shift { b'>' } else { b'.' },
            0x35 => if shift { b'?' } else { b'/' },
            0x39 => b' ',
            _ => return None,
        };
        Some(ch)
    }
}
