#![no_std]
#![no_main]

#[unsafe(no_mangle)]
pub extern "C" fn _start() -> ! {
    blog_os::init();
    blog_os::println!("Paging demonstration");
    let ptr = 0xdeadbeaf as *mut u8;
    unsafe { ptr.write_volatile(42); }
    panic!("unexpectedly allowed write");
}

#[panic_handler]
fn panic(info: &core::panic::PanicInfo) -> ! {
    x86_64::instructions::interrupts::disable();
    blog_os::vga_buffer::try_print(format_args!("PANIC: {}\n", info));
    blog_os::halt_loop()
}
