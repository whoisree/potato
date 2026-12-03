use crate::io::{inb, outb};

// pit ch2 @ 1.193182 MHz
const TICKS_PER_10MS: u16 = 11_932;

pub fn sleep_ms(ms: u32) {
    for _ in 0..(ms / 10) {
        sleep_pit_ticks(TICKS_PER_10MS);
    }
    let rem = ms % 10;
    if rem > 0 {
        let ticks = ((rem as u32) * 1193).min(u16::MAX as u32) as u16;
        if ticks > 0 {
            sleep_pit_ticks(ticks);
        }
    }
}

fn sleep_pit_ticks(ticks: u16) {
    unsafe {
        // gate ch2 high (bit0), keep speaker off (bit1)
        outb(0x61, (inb(0x61) & 0xFC) | 0x01);

        // ch2, mode 0, lo/hi
        outb(0x43, 0xB0);
        outb(0x42, (ticks & 0xFF) as u8);
        outb(0x42, (ticks >> 8) as u8);

        while (inb(0x61) & 0x20) == 0 {
            core::hint::spin_loop();
        }
    }
}
