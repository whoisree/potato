use crate::fb::Framebuffer;
use crate::gui;
use crate::keyboard::{Key, Keyboard};
use crate::sys::{self, SysInfo};
use crate::terminal::Terminal;

const MAX_CMD_LEN: usize = 128;

const COLOR_PROMPT: (u8, u8, u8) = (255, 224, 64);
const COLOR_TEXT: (u8, u8, u8) = (232, 232, 232);
const COLOR_OUT: (u8, u8, u8) = (185, 235, 185);
const COLOR_ERR: (u8, u8, u8) = (255, 110, 110);
const COLOR_LABEL: (u8, u8, u8) = (110, 215, 255);

const LEFT_COL_WIDTH: usize = 35;
const FETCH_LEFT: [&str; 4] = [
    "potato is swag",
    "potato is life",
    "potato is everything",
    "potato > linux > windows > macos",
];

pub fn run(fb: &mut Framebuffer, info: SysInfo) -> ! {
    let mut term = Terminal::new(fb);
    let mut kb = Keyboard::new();
    kb.flush();

    let mut line = [0u8; MAX_CMD_LEN];

    loop {
        print_prompt(&mut term);

        let mut len = 0usize;
        loop {
            match kb.read_key() {
                Key::Enter => {
                    term.write_byte(b'\n');
                    break;
                }
                Key::Backspace => {
                    if len > 0 {
                        len -= 1;
                        term.backspace();
                    }
                }
                Key::Char(ch) => {
                    if len < MAX_CMD_LEN {
                        line[len] = ch;
                        len += 1;
                        term.set_color(COLOR_TEXT);
                        term.write_byte(ch);
                    }
                }
            }
        }

        if let Ok(raw) = core::str::from_utf8(&line[..len]) {
            exec(&mut term, &mut kb, raw.trim(), &info);
        }
    }
}

fn print_prompt(term: &mut Terminal<'_>) {
    term.set_color(COLOR_PROMPT);
    term.write_str("user@mashedpotato");
    term.set_color(COLOR_TEXT);
    term.write_str(" ~: ");
}

fn exec(term: &mut Terminal<'_>, kb: &mut Keyboard, cmd: &str, info: &SysInfo) {
    if cmd.is_empty() {
        return;
    }

    match cmd {
        "help" => {
            term.set_color(COLOR_OUT);
            for c in ["help", "boot", "clear", "reboot", "pttfetch", "pidor", "checkupd", "windows"] {
                term.write_line(c);
            }
        }
        "boot" => {
            gui::run(term.fb_mut(), *info);
            kb.flush();
            term.clear();
        }
        "clear" => term.clear(),
        "reboot" => {
            term.set_color(COLOR_PROMPT);
            term.write_line("rebooting potato...");
            sys::reboot();
        }
        "pttfetch" => print_pttfetch(term, info),
        "pidor" => {
            term.set_color(COLOR_OUT);
            term.write_line("sam pidor");
        }
        "checkupd" => {
            term.set_color(COLOR_OUT);
            term.write_line("maybe up to date idk");
        }
        "windows" => {
            term.set_color(COLOR_OUT);
            term.write_line("fuck microsoft we on potato");
        }
        other => {
            term.set_color(COLOR_ERR);
            term.write_str("unknown command: ");
            term.write_line(other);
        }
    }
}

fn write_left_col(term: &mut Terminal<'_>, row: usize) {
    let text = FETCH_LEFT.get(row).copied().unwrap_or("");
    term.set_color(COLOR_PROMPT);
    term.write_str(text);
    for _ in 0..LEFT_COL_WIDTH.saturating_sub(text.len()) {
        term.write_byte(b' ');
    }
}

fn fetch_row(term: &mut Terminal<'_>, row: usize, label: &str) {
    write_left_col(term, row);
    term.set_color(COLOR_LABEL);
    term.write_str(label);
    term.set_color(COLOR_TEXT);
}

fn print_pttfetch(term: &mut Terminal<'_>, info: &SysInfo) {
    let mut cpu_buf = [0u8; 48];
    let cpu_len = sys::cpu_name(&mut cpu_buf).min(22);
    let cpu_str = core::str::from_utf8(&cpu_buf[..cpu_len]).unwrap_or("x86_64");

    let mut nbuf = [0u8; 20];
    let uptime = sys::uptime_seconds(info.boot_rtc_secs);

    term.write_byte(b'\n');

    fetch_row(term, 0, "OS: ");
    term.write_line("Potato OS 0.1 x86_64");

    fetch_row(term, 1, "Shell: ");
    term.write_line("mashedpotato");

    fetch_row(term, 2, "CPU: ");
    term.write_line(cpu_str);

    fetch_row(term, 3, "RAM: ");
    term.write_str(sys::fmt_u64(info.ram_mib, &mut nbuf));
    term.write_line(" MiB");

    fetch_row(term, 4, "Res: ");
    term.write_str(sys::fmt_u64(info.res_width as u64, &mut nbuf));
    term.write_str("x");
    term.write_str(sys::fmt_u64(info.res_height as u64, &mut nbuf));
    term.write_str(" ");
    term.write_str(sys::fmt_u64(info.res_bpp as u64, &mut nbuf));
    term.write_line("bpp");

    fetch_row(term, 5, "Uptime: ");
    let (mins, secs) = (uptime / 60, uptime % 60);
    if mins > 0 {
        term.write_str(sys::fmt_u64(mins as u64, &mut nbuf));
        term.write_str("m ");
    }
    term.write_str(sys::fmt_u64(secs as u64, &mut nbuf));
    term.write_line("s");

    term.write_byte(b'\n');
}
