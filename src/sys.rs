use crate::io::{inb, outb};

#[derive(Clone, Copy)]
pub struct SysInfo {
    pub ram_mib: u64,
    pub res_width: u32,
    pub res_height: u32,
    pub res_bpp: u8,
    pub boot_rtc_secs: u32,
}

fn cpuid(leaf: u32) -> (u32, u32, u32, u32) {
    let (eax, ebx, ecx, edx);
    unsafe {
        // rbx is reserved by llvm, stash in r8
        core::arch::asm!(
            "mov r8, rbx",
            "cpuid",
            "xchg r8, rbx",
            inout("eax") leaf => eax,
            inout("ecx") 0u32 => ecx,
            out("r8d") ebx,
            out("edx") edx,
            options(nomem, nostack, preserves_flags),
        );
    }
    (eax, ebx, ecx, edx)
}

pub fn cpu_name(out: &mut [u8; 48]) -> usize {
    let (max_ext, _, _, _) = cpuid(0x8000_0000);
    let mut raw = [0u8; 48];

    if max_ext >= 0x8000_0004 {
        for i in 0..3 {
            let (a, b, c, d) = cpuid(0x8000_0002 + i as u32);
            let off = i * 16;
            raw[off..off + 4].copy_from_slice(&a.to_le_bytes());
            raw[off + 4..off + 8].copy_from_slice(&b.to_le_bytes());
            raw[off + 8..off + 12].copy_from_slice(&c.to_le_bytes());
            raw[off + 12..off + 16].copy_from_slice(&d.to_le_bytes());
        }
    } else {
        let (_, b, c, d) = cpuid(0);
        raw[0..4].copy_from_slice(&b.to_le_bytes());
        raw[4..8].copy_from_slice(&d.to_le_bytes());
        raw[8..12].copy_from_slice(&c.to_le_bytes());
    }

    let mut len = 0usize;
    let mut prev_space = true;
    for &b in &raw {
        if b == 0 {
            break;
        }
        let ch = if (0x20..=0x7E).contains(&b) { b } else { b' ' };
        if ch == b' ' {
            if !prev_space && len < out.len() {
                out[len] = b' ';
                len += 1;
            }
            prev_space = true;
        } else if len < out.len() {
            out[len] = ch;
            len += 1;
            prev_space = false;
        }
    }
    while len > 0 && out[len - 1] == b' ' {
        len -= 1;
    }
    len
}

fn read_cmos(reg: u8) -> u8 {
    unsafe {
        outb(0x70, reg);
        inb(0x71)
    }
}

fn bcd_to_bin(v: u8) -> u8 {
    (v & 0x0F) + ((v >> 4) * 10)
}

pub fn rtc_hms() -> (u8, u8, u8) {
    // spin while uip bit is set
    for _ in 0..10_000 {
        if (read_cmos(0x0A) & 0x80) == 0 {
            break;
        }
    }

    let mut sec = read_cmos(0x00);
    let mut min = read_cmos(0x02);
    let mut hour = read_cmos(0x04);
    let reg_b = read_cmos(0x0B);

    if (reg_b & 0x04) == 0 {
        sec = bcd_to_bin(sec);
        min = bcd_to_bin(min);
        hour = ((hour & 0x0F) + (((hour & 0x70) >> 4) * 10)) | (hour & 0x80);
    }

    if (reg_b & 0x02) == 0 && (hour & 0x80) != 0 {
        hour = ((hour & 0x7F) + 12) % 24;
    } else {
        hour &= 0x7F;
    }

    (hour % 24, min % 60, sec % 60)
}

pub fn rtc_seconds_of_day() -> u32 {
    let (h, m, s) = rtc_hms();
    (h as u32) * 3600 + (m as u32) * 60 + (s as u32)
}

pub fn uptime_seconds(boot_rtc_secs: u32) -> u32 {
    (rtc_seconds_of_day() + 86_400 - boot_rtc_secs) % 86_400
}

pub fn fmt_u64(mut val: u64, buf: &mut [u8; 20]) -> &str {
    if val == 0 {
        buf[0] = b'0';
        return unsafe { core::str::from_utf8_unchecked(&buf[..1]) };
    }
    let mut i = buf.len();
    while val > 0 {
        i -= 1;
        buf[i] = b'0' + (val % 10) as u8;
        val /= 10;
    }
    unsafe { core::str::from_utf8_unchecked(&buf[i..]) }
}

pub fn reboot() -> ! {
    // 8042 -> cf9 -> triple fault
    unsafe {
        core::arch::asm!("cli", options(nomem, nostack));

        for _ in 0..0x10000 {
            if (inb(0x64) & 0x02) == 0 {
                break;
            }
        }
        outb(0x64, 0xFE);

        outb(0xCF9, 0x02);
        outb(0xCF9, 0x06);

        let null_idt = [0u8; 10];
        core::arch::asm!(
            "lidt [{}]",
            "int3",
            in(reg) null_idt.as_ptr(),
            options(nostack),
        );
    }

    loop {
        unsafe {
            core::arch::asm!("hlt", options(nomem, nostack));
        }
    }
}
