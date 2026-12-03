#![no_std]
#![no_main]

#[unsafe(no_mangle)]
pub extern "C" fn _start() -> ! {
    blog_os::init();
    blog_os::println!("Paging demonstration");
    let address = _start as *const () as usize;
    let ptr = address as *mut u8;
    let original = unsafe { ptr.read_volatile() };
    blog_os::println!("Code page read worked at {:#x}", address);
    unsafe { ptr.write_volatile(original); }
    panic!("unexpectedly allowed write");
}

#[panic_handler]
fn panic(info: &core::panic::PanicInfo) -> ! {
    x86_64::instructions::interrupts::disable();
    blog_os::vga_buffer::try_print(format_args!("PANIC: {}\n", info));
    blog_os::halt_loop()
}
