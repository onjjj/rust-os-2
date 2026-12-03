use core::fmt;
use spin::{Lazy, Mutex};
use uart_16550::{Config, Uart16550Tty, backend::PioBackend};

static SERIAL: Lazy<Mutex<Uart16550Tty<PioBackend>>> = Lazy::new(|| {
    Mutex::new(unsafe {
        Uart16550Tty::new_port(0x3f8, Config::default())
            .expect("UART initialization failed")
    })
});

pub fn _print(args: fmt::Arguments<'_>) {
    use core::fmt::Write;
    x86_64::instructions::interrupts::without_interrupts(|| {
        SERIAL.lock().write_fmt(args).unwrap();
    });
}

#[macro_export]
macro_rules! serial_print {
    ($($arg:tt)*) => { $crate::serial::_print(format_args!($($arg)*)) };
}

#[macro_export]
macro_rules! serial_println {
    () => { $crate::serial_print!("\n") };
    ($($arg:tt)*) => { $crate::serial_print!("{}\n", format_args!($($arg)*)) };
}
