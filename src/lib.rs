#![no_std]
#![feature(abi_x86_interrupt)]
#![cfg_attr(test, no_main)]
#![feature(custom_test_frameworks)]
#![test_runner(crate::test_runner)]
#![reexport_test_harness_main = "test_main"]

extern crate alloc;

mod disk;
mod snake;
pub mod filesystem;
pub mod shell;
mod shared;
pub mod shared_ram;
pub mod task;
pub mod allocator;
pub mod gdt;
pub mod interrupts;
pub mod keyboard;
pub mod memory;
pub mod serial;
pub mod vga_buffer;

use core::panic::PanicInfo;

pub fn init() {
    x86_64::instructions::interrupts::disable();
    vga_buffer::init();
    gdt::init();
    interrupts::init_idt();
    interrupts::init_hardware_interrupts();
    x86_64::instructions::interrupts::enable();
}

pub fn halt_loop() -> ! {
    loop { x86_64::instructions::hlt(); }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum QemuExitCode { Success = 0x10, Failed = 0x11 }

pub fn exit_qemu(code: QemuExitCode) {
    unsafe {
        x86_64::instructions::port::Port::new(0xf4).write(code as u32);
    }
}

pub trait Testable { fn run(&self); }

impl<T: Fn()> Testable for T {
    fn run(&self) {
        serial_print!("{}... ", core::any::type_name::<T>());
        self();
        serial_println!("[ok]");
        println!("[ok] {}", core::any::type_name::<T>());
    }
}

pub fn test_runner(tests: &[&dyn Testable]) {
    serial_println!("Running {} tests", tests.len());
    println!("Running {} tests", tests.len());
    for test in tests { test.run(); }
    serial_println!("All tests passed");
    println!("All tests passed");
    exit_qemu(QemuExitCode::Success);
}

pub fn test_panic_handler(info: &PanicInfo) -> ! {
    serial_println!("[failed]\nError: {}", info);
    vga_buffer::try_print(format_args!("[failed] {}\n", info));
    exit_qemu(QemuExitCode::Failed);
    halt_loop()
}

#[cfg(test)]
#[unsafe(no_mangle)]
pub extern "C" fn _start() -> ! {
    init();
    test_main();
    halt_loop()
}

#[cfg(test)]
#[panic_handler]
fn panic(info: &PanicInfo) -> ! { test_panic_handler(info) }
