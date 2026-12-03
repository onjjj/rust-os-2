#![no_std]
#![no_main]
#![feature(custom_test_frameworks)]
#![test_runner(blog_os::test_runner)]
#![reexport_test_harness_main = "test_main"]

#[unsafe(no_mangle)]
pub extern "C" fn _start() -> ! {
    blog_os::init();
    test_main();
    blog_os::halt_loop()
}

#[panic_handler]
fn panic(info: &core::panic::PanicInfo) -> ! { blog_os::test_panic_handler(info) }

#[test_case]
fn timer_delivers_repeated_interrupts() {
    assert!(x86_64::instructions::interrupts::are_enabled());
    let start = blog_os::interrupts::timer_ticks();
    while blog_os::interrupts::timer_ticks().wrapping_sub(start) < 3 {
        x86_64::instructions::hlt();
    }
    assert!(blog_os::interrupts::timer_ticks().wrapping_sub(start) >= 3);
    blog_os::println!("[ok] Received at least 3 real timer IRQs.");
}
