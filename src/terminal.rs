use crate::fb::Framebuffer;

const MAX_COLS: usize = 80;
const MAX_ROWS: usize = 40;

const FONT_SCALE: usize = 2;
const CELL_W: usize = 8 * FONT_SCALE;
const CELL_H: usize = 8 * FONT_SCALE + 4;
const PAD_X: usize = 16;
const PAD_Y: usize = 16;

const BG: (u8, u8, u8) = (12, 12, 16);
const CURSOR_COLOR: (u8, u8, u8) = (255, 224, 64);

#[derive(Clone, Copy)]
struct Cell {
    ch: u8,
    fg: (u8, u8, u8),
}

impl Cell {
    const BLANK: Self = Self { ch: b' ', fg: (230, 230, 230) };
}

pub struct Terminal<'a> {
    fb: &'a mut Framebuffer,
    cols: usize,
    rows: usize,
    row: usize,
    col: usize,
    fg: (u8, u8, u8),
    grid: [[Cell; MAX_COLS]; MAX_ROWS],
}

impl<'a> Terminal<'a> {
    pub fn new(fb: &'a mut Framebuffer) -> Self {
        let cols = (fb.width().saturating_sub(PAD_X * 2) / CELL_W).clamp(1, MAX_COLS);
        let rows = (fb.height().saturating_sub(PAD_Y * 2) / CELL_H).clamp(1, MAX_ROWS);

        let mut term = Self {
            fb,
            cols,
            rows,
            row: 0,
            col: 0,
            fg: (230, 230, 230),
            grid: [[Cell::BLANK; MAX_COLS]; MAX_ROWS],
        };
        term.clear();
        term
    }

    pub fn clear(&mut self) {
        for r in 0..self.rows {
            for c in 0..self.cols {
                self.grid[r][c] = Cell::BLANK;
            }
        }
        self.row = 0;
        self.col = 0;
        self.fb.clear(BG.0, BG.1, BG.2);
        self.draw_cursor(true);
    }

    pub fn fb_mut(&mut self) -> &mut Framebuffer {
        self.fb
    }

    pub fn set_color(&mut self, fg: (u8, u8, u8)) {
        self.fg = fg;
    }

    pub fn write_str(&mut self, s: &str) {
        for b in s.bytes() {
            self.write_byte(b);
        }
    }

    pub fn write_line(&mut self, s: &str) {
        self.write_str(s);
        self.write_byte(b'\n');
    }

    pub fn write_byte(&mut self, b: u8) {
        self.draw_cursor(false);
        match b {
            b'\n' => self.new_line(),
            ch => {
                if self.col >= self.cols {
                    self.new_line();
                }
                self.grid[self.row][self.col] = Cell { ch, fg: self.fg };
                self.render_cell(self.row, self.col);
                self.col += 1;
            }
        }
        self.draw_cursor(true);
    }

    pub fn backspace(&mut self) {
        self.draw_cursor(false);
        if self.col > 0 {
            self.col -= 1;
        } else if self.row > 0 {
            self.row -= 1;
            self.col = self.cols - 1;
        }
        self.grid[self.row][self.col] = Cell::BLANK;
        self.render_cell(self.row, self.col);
        self.draw_cursor(true);
    }

    fn new_line(&mut self) {
        self.col = 0;
        if self.row + 1 < self.rows {
            self.row += 1;
        } else {
            self.scroll_up();
        }
    }

    fn scroll_up(&mut self) {
        for r in 1..self.rows {
            for c in 0..self.cols {
                self.grid[r - 1][c] = self.grid[r][c];
            }
        }
        for c in 0..self.cols {
            self.grid[self.rows - 1][c] = Cell::BLANK;
        }
        // redraw from ram grid; reading vram in vbox crawls
        for r in 0..self.rows {
            for c in 0..self.cols {
                self.render_cell(r, c);
            }
        }
    }

    fn render_cell(&mut self, row: usize, col: usize) {
        let cell = self.grid[row][col];
        let x = PAD_X + col * CELL_W;
        let y = PAD_Y + row * CELL_H;
        self.fb.draw_char(cell.ch, x, y, FONT_SCALE, cell.fg, BG);
        self.fb.fill_rect(x, y + 8 * FONT_SCALE, CELL_W, CELL_H - 8 * FONT_SCALE, BG.0, BG.1, BG.2);
    }

    fn draw_cursor(&mut self, visible: bool) {
        if self.col >= self.cols || self.row >= self.rows {
            return;
        }
        if visible {
            let x = PAD_X + self.col * CELL_W;
            let y = PAD_Y + self.row * CELL_H;
            self.fb.fill_rect(x, y, CELL_W, 8 * FONT_SCALE, CURSOR_COLOR.0, CURSOR_COLOR.1, CURSOR_COLOR.2);
        } else {
            self.render_cell(self.row, self.col);
        }
    }
}
