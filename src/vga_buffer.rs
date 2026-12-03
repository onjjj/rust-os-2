use core::fmt;

const WIDTH: usize = 80;
const HEIGHT: usize = 25;

pub struct Writer {
    column: usize,
    color: u8,
    row: usize,
    top: usize,
}

impl Writer {
    pub const fn new() -> Self {
        Self {
            column: 0,
            color: 0x0f,
            row: HEIGHT - 1,
            top: 0,
        }
    }

    fn read_cell(row: usize, column: usize) -> u16 {
        let address = (0xb8000 as *const u16)
            .wrapping_add(row * WIDTH + column);

        unsafe { address.read_volatile() }
    }

    fn write_cell(row: usize, column: usize, value: u16) {
        let address = (0xb8000 as *mut u16)
            .wrapping_add(row * WIDTH + column);

        unsafe {
            address.write_volatile(value);
        }
    }

    fn clear_row(&mut self, row: usize) {
        let blank = ((self.color as u16) << 8) | b' ' as u16;

        for column in 0..WIDTH {
            Self::write_cell(row, column, blank);
        }
    }

    pub fn clear_screen(&mut self) {
        for row in 0..HEIGHT {
            self.clear_row(row);
        }

        self.column = 0;
    }

    fn new_line(&mut self) {
        if self.top != 0 && self.row < HEIGHT - 1 {
            self.row += 1; self.column = 0; return;
        }
        for row in self.top + 1..HEIGHT {
            for column in 0..WIDTH {
                let value = Self::read_cell(row, column);
                Self::write_cell(row - 1, column, value);
            }
        }

        self.clear_row(HEIGHT - 1);
        self.column = 0;
    }

    fn write_byte(&mut self, byte: u8) {
        if byte == 8 {
            if self.column > 0 {
                self.column -= 1;
                let blank = ((self.color as u16) << 8) | b' ' as u16;
                Self::write_cell(self.row, self.column, blank);
            }
            return;
        }

        if byte == b'\n' {
            self.new_line();
            return;
        }

        if self.column >= WIDTH {
            self.new_line();
        }

        let value = ((self.color as u16) << 8) | byte as u16;

        Self::write_cell(self.row, self.column, value);
        self.column += 1;
    }

    pub fn write_string(&mut self, text: &str) {
        for byte in text.bytes() {
            match byte {
                8 | b'\n' | 0x20..=0x7e => self.write_byte(byte),
                _ => self.write_byte(b'?'),
            }
        }
    }
}

impl fmt::Write for Writer {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        self.write_string(text);
        Ok(())
    }
}

static WRITER: spin::Mutex<Writer> = spin::Mutex::new(Writer::new());

pub fn init() {
    x86_64::instructions::interrupts::without_interrupts(|| {
        WRITER.lock().clear_screen();
    });
}

pub fn _print(args: fmt::Arguments<'_>) {
    use core::fmt::Write;
    x86_64::instructions::interrupts::without_interrupts(|| {
        let mut writer = WRITER.lock();
        writer.write_fmt(args).unwrap();
        if writer.top != 0 { update_cursor(writer.row, writer.column.min(79)); }
    });
}

#[macro_export]
macro_rules! print {
    ($($arg:tt)*) => {
        $crate::vga_buffer::_print(format_args!($($arg)*))
    };
}

#[macro_export]
macro_rules! println {
    () => { $crate::print!("\n") };
    ($($arg:tt)*) => {
        $crate::print!("{}\n", format_args!($($arg)*))
    };
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::fmt::Write;

    #[test_case]
    fn formatted_output() {
        x86_64::instructions::interrupts::without_interrupts(|| {
        let mut writer = WRITER.lock();
        writer.clear_screen();
        write!(writer, "Number: {}", 42).unwrap();
        for (column, byte) in b"Number: 42".iter().enumerate() {
            let cell = Writer::read_cell(HEIGHT - 1, column);
            assert_eq!(cell as u8, *byte);
            assert_eq!((cell >> 8) as u8, 0x0f);
        }
        assert_eq!(writer.column, 10);
            });
    }

    #[test_case]
    fn backspace_erases_previous_character() {
        x86_64::instructions::interrupts::without_interrupts(|| {
            let mut writer = WRITER.lock();
            writer.clear_screen();
            writer.write_string("AB\x08C");
            assert_eq!(writer.column, 2);
            assert_eq!(Writer::read_cell(HEIGHT - 1, 0) as u8, b'A');
            assert_eq!(Writer::read_cell(HEIGHT - 1, 1) as u8, b'C');
            writer.write_string("\x08\x08\x08");
            assert_eq!(writer.column, 0);
            assert_eq!(Writer::read_cell(HEIGHT - 1, 0) as u8, b' ');
        });
    }

    #[test_case]
    fn newline_moves_text_up() {
        x86_64::instructions::interrupts::without_interrupts(|| {
        let mut writer = WRITER.lock();
        writer.clear_screen();
        writer.write_string("A\nB");
        assert_eq!(Writer::read_cell(HEIGHT - 2, 0) as u8, b'A');
        assert_eq!(Writer::read_cell(HEIGHT - 1, 0) as u8, b'B');
        assert_eq!(Writer::read_cell(HEIGHT - 1, 1) as u8, b' ');
            });
    }

    #[test_case]
    fn scrolling_keeps_last_lines() {
        x86_64::instructions::interrupts::without_interrupts(|| {
        let mut writer = WRITER.lock();
        writer.clear_screen();
        for line in 0..30 { writeln!(writer, "Line {:02}", line).unwrap(); }
        for row in 0..HEIGHT - 1 {
            let expected = row + 6;
            assert_eq!(Writer::read_cell(row, 5) as u8, b'0' + (expected / 10) as u8);
            assert_eq!(Writer::read_cell(row, 6) as u8, b'0' + (expected % 10) as u8);
        }
        for col in 0..WIDTH {
            assert_eq!(Writer::read_cell(HEIGHT - 1, col) as u8, b' ');
        }
            });
    }
}

// аварийный вывод
pub fn try_print(args: fmt::Arguments<'_>) {
    use core::fmt::Write;
    if let Some(mut writer) = WRITER.try_lock() {
        let _ = writer.write_fmt(args);
    }
}

/// строка состояния
pub fn show_status(ticks: usize, keyboard_irqs: usize) {
    use core::fmt::Write;
    struct Status { column: usize, row: usize }
    impl fmt::Write for Status {
        fn write_str(&mut self, text: &str) -> fmt::Result {
            for byte in text.bytes() {
                if self.column >= WIDTH { break; }
                Writer::write_cell(self.row, self.column, (0x1f_u16 << 8) | byte as u16);
                self.column += 1;
            }
            Ok(())
        }
    }
    x86_64::instructions::interrupts::without_interrupts(|| {
        let row = if SHELL_MODE.load(core::sync::atomic::Ordering::Relaxed) { 1 } else { 0 };
        for column in 0..WIDTH {
            Writer::write_cell(row, column, (0x1f_u16 << 8) | b' ' as u16);
        }
        let _ = write!(Status { column: 0, row }, "Timer ticks: {} | Keyboard IRQs: {}", ticks, keyboard_irqs);
    });
}

static SHELL_MODE: core::sync::atomic::AtomicBool = core::sync::atomic::AtomicBool::new(false);
fn update_cursor(row: usize, column: usize) {
    use x86_64::instructions::port::Port;
    let position = (row * WIDTH + column) as u16;
    unsafe {
        Port::<u8>::new(0x3d4).write(0x0f); Port::<u8>::new(0x3d5).write(position as u8);
        Port::<u8>::new(0x3d4).write(0x0e); Port::<u8>::new(0x3d5).write((position >> 8) as u8);
    }
}
pub fn init_shell() {
    x86_64::instructions::interrupts::without_interrupts(|| {
        let mut writer = WRITER.lock(); writer.clear_screen(); writer.top = 3; writer.row = 3;
        SHELL_MODE.store(true, core::sync::atomic::Ordering::Relaxed);
        for col in 0..WIDTH { Writer::write_cell(0,col,0x1f20); Writer::write_cell(2,col,0x082d); }
        for (col, b) in b"  RUST OS  /  GOLOVACHEVA  /  BPS2402                       SHELL 1.0".iter().enumerate() {
            Writer::write_cell(0,col,0x1f00 | u16::from(*b));
        }
        update_cursor(3,0);
    });
}
pub fn clear_console() {
    x86_64::instructions::interrupts::without_interrupts(|| {
        let mut writer = WRITER.lock();
        let top=writer.top; for row in top..HEIGHT { writer.clear_row(row); }
        writer.row=top; writer.column=0; update_cursor(top,0);
    });
}
pub fn colored(color:u8,args:fmt::Arguments<'_>) {
    use core::fmt::Write;
    x86_64::instructions::interrupts::without_interrupts(|| {
        let mut writer=WRITER.lock(); let old=writer.color; writer.color=color;
        let _=writer.write_fmt(args);writer.color=old;update_cursor(writer.row,writer.column.min(79));
    });
}
/// строка ввода
pub fn draw_input(text:&str,cursor:usize) {
    x86_64::instructions::interrupts::without_interrupts(|| {
        let mut writer=WRITER.lock(); let row=writer.row;
        writer.clear_row(row);
        for (i,b) in b"rust> ".iter().enumerate(){ Writer::write_cell(row,i,0x0b00|u16::from(*b)); }
        for (i,b) in text.bytes().take(72).enumerate(){Writer::write_cell(row,i+6,0x0f00|u16::from(b));}
        writer.column=6+text.len().min(72);
        update_cursor(row,6+cursor.min(text.len()).min(72));
    });
}

// игровое поле
pub(crate) fn game_screen(status: fmt::Arguments<'_>, draw: impl FnOnce(&mut dyn FnMut(usize, usize, u16))) {
    use core::fmt::Write;
    x86_64::instructions::interrupts::without_interrupts(|| {
        let mut writer = WRITER.lock();
        writer.clear_row(3);
        writer.row = 3;
        writer.column = 0;
        let _ = writer.write_fmt(status);
        draw(&mut Writer::write_cell);
        update_cursor(24, 79);
    });
}
