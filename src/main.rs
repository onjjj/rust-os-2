#![no_std]
#![no_main]
#![feature(custom_test_frameworks)]
#![test_runner(blog_os::test_runner)]
#![reexport_test_harness_main = "test_main"]

extern crate alloc;

use core::panic::PanicInfo;
#[cfg(not(test))]
use blog_os::println;

#[cfg(not(test))]
#[panic_handler]
fn panic(info: &PanicInfo) -> ! {
    x86_64::instructions::interrupts::disable();
    blog_os::vga_buffer::try_print(format_args!("PANIC: {}\n", info));
    blog_os::halt_loop()
}

#[cfg(test)]
#[panic_handler]
fn panic(info: &PanicInfo) -> ! { blog_os::test_panic_handler(info) }

bootloader::entry_point!(kernel_main);

fn kernel_main(boot_info: &'static bootloader::BootInfo) -> ! {
    blog_os::init();
    #[cfg(test)]
    { let _ = boot_info; test_main(); }
    #[cfg(not(test))]
    {
        use blog_os::memory::{self, BootInfoFrameAllocator};
        use x86_64::VirtAddr;
        println!("Rust OS - async/await");
        let offset = VirtAddr::new(boot_info.physical_memory_offset);
        // общая память
        let mut mapper = unsafe { memory::init(offset) };
        let mut frames = unsafe { BootInfoFrameAllocator::init(&boot_info.memory_map) };
        // инициализация кучи
        unsafe { blog_os::allocator::init_heap(&mut mapper, &mut frames) }
            .expect("heap initialization failed");
        blog_os::shared_ram::init(&mut mapper, &mut frames);
        blog_os::vga_buffer::init_shell();
        let mut executor = blog_os::task::executor::Executor::new();
        executor.spawn(blog_os::task::Task::new(blog_os::shell::run()));
        executor.run();
    }
    #[cfg(test)]
    blog_os::halt_loop()
}
