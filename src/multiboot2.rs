use core::ptr;

#[derive(Clone, Copy)]
pub struct FramebufferInfo {
    pub addr: u64,
    pub pitch: u32,
    pub width: u32,
    pub height: u32,
    pub bpp: u8,
    pub fb_type: u8,
    pub red_pos: u8,
    pub green_pos: u8,
    pub blue_pos: u8,
}

#[derive(Clone, Copy)]
pub struct BootInfo {
    pub framebuffer: Option<FramebufferInfo>,
    pub total_ram_mib: u64,
}

pub const FB_TYPE_RGB: u8 = 1;

pub unsafe fn parse(mb2_info_addr: usize) -> BootInfo {
    let mut framebuffer = None;
    let mut mmap_bytes: u64 = 0;
    let mut basic_mem_kib: u64 = 0;

    if mb2_info_addr == 0 {
        return BootInfo { framebuffer, total_ram_mib: 0 };
    }

    let total_size = unsafe { ptr::read_unaligned(mb2_info_addr as *const u32) } as usize;
    if total_size < 16 {
        return BootInfo { framebuffer, total_ram_mib: 0 };
    }

    let mut offset = 8usize;
    while offset + 8 <= total_size {
        let tag_addr = mb2_info_addr + offset;
        let tag_type = unsafe { ptr::read_unaligned(tag_addr as *const u32) };
        let tag_size = unsafe { ptr::read_unaligned((tag_addr + 4) as *const u32) } as usize;

        if (tag_type == 0 && tag_size == 8) || tag_size < 8 || offset + tag_size > total_size {
            break;
        }

        match tag_type {
            4 if tag_size >= 16 => {
                let mem_upper = unsafe { ptr::read_unaligned((tag_addr + 12) as *const u32) } as u64;
                basic_mem_kib = 1024 + mem_upper;
            }
            6 if tag_size >= 16 => {
                let entry_size = unsafe { ptr::read_unaligned((tag_addr + 8) as *const u32) } as usize;
                if entry_size >= 24 {
                    let mut e_off = 16usize;
                    while e_off + 24 <= tag_size {
                        let entry_addr = tag_addr + e_off;
                        let length = unsafe { ptr::read_unaligned((entry_addr + 8) as *const u64) };
                        let mem_type = unsafe { ptr::read_unaligned((entry_addr + 16) as *const u32) };
                        if mem_type == 1 {
                            mmap_bytes = mmap_bytes.saturating_add(length);
                        }
                        e_off += entry_size;
                    }
                }
            }
            8 if tag_size >= 32 => {
                let addr = unsafe { ptr::read_unaligned((tag_addr + 8) as *const u64) };
                let pitch = unsafe { ptr::read_unaligned((tag_addr + 16) as *const u32) };
                let width = unsafe { ptr::read_unaligned((tag_addr + 20) as *const u32) };
                let height = unsafe { ptr::read_unaligned((tag_addr + 24) as *const u32) };
                let bpp = unsafe { ptr::read_unaligned((tag_addr + 28) as *const u8) };
                let fb_type = unsafe { ptr::read_unaligned((tag_addr + 29) as *const u8) };

                let (red_pos, green_pos, blue_pos) = if fb_type == FB_TYPE_RGB && tag_size >= 38 {
                    let r = unsafe { ptr::read_unaligned((tag_addr + 32) as *const u8) };
                    let g = unsafe { ptr::read_unaligned((tag_addr + 34) as *const u8) };
                    let b = unsafe { ptr::read_unaligned((tag_addr + 36) as *const u8) };
                    (r, g, b)
                } else {
                    (16, 8, 0)
                };

                framebuffer = Some(FramebufferInfo {
                    addr,
                    pitch,
                    width,
                    height,
                    bpp,
                    fb_type,
                    red_pos,
                    green_pos,
                    blue_pos,
                });
            }
            _ => {}
        }

        // tags are 8-byte aligned
        offset += (tag_size + 7) & !7;
    }

    let total_ram_mib = if mmap_bytes > 0 {
        (mmap_bytes + 512 * 1024) / (1024 * 1024)
    } else if basic_mem_kib > 0 {
        (basic_mem_kib + 512) / 1024
    } else {
        0
    };

    BootInfo { framebuffer, total_ram_mib }
}
