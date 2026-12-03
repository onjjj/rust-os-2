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
fn test_println() {
    blog_os::println!("Integration boot test: {}", 42);
}
