#![no_std]

mod art;
mod fb;
mod font;
mod gui;
mod io;
mod keyboard;
mod mouse;
mod multiboot2;
mod shell;
mod sys;
mod terminal;
mod timer;
mod vga;

use core::panic::PanicInfo;
use fb::Framebuffer;
use sys::SysInfo;
use vga::{Color, ColorCode, Writer};

#[unsafe(no_mangle)]
pub extern "C" fn kmain(mb2_info_addr: usize) -> ! {
    let boot_rtc_secs = sys::rtc_seconds_of_day();
    let boot_info = unsafe { multiboot2::parse(mb2_info_addr) };

    if let Some(fb_info) = boot_info.framebuffer
        && let Some(mut fb) = Framebuffer::new(fb_info)
    {
        let sys_info = SysInfo {
            ram_mib: boot_info.total_ram_mib,
            res_width: fb_info.width,
            res_height: fb_info.height,
            res_bpp: fb_info.bpp,
            boot_rtc_secs,
        };

        fb.clear(0, 0, 0);
        fb.draw_text_centered("welcome to potato", 24, 3, 255, 224, 64);
        fb.draw_shade_art(art::POTATO_ART, 68, (235, 235, 235));

        timer::sleep_ms(3000);
        shell::run(&mut fb, sys_info);
    } else {
        let mut writer = Writer::new(ColorCode::new(Color::Yellow, Color::Black));
        writer.disable_cursor();
        writer.clear();

        let msg = "welcome to potato";
        let start_col = (vga::BUFFER_WIDTH - msg.len()) / 2;
        writer.set_position(1, start_col);
        writer.write_str(msg);
    }

    halt_forever()
}

fn halt_forever() -> ! {
    loop {
        unsafe {
            core::arch::asm!("cli; hlt", options(nomem, nostack));
        }
    }
}

#[panic_handler]
fn panic(_info: &PanicInfo) -> ! {
    let mut writer = Writer::new(ColorCode::new(Color::White, Color::Red));
    writer.set_position(0, 0);
    writer.write_str("KERNEL PANIC!");
    halt_forever()
}
