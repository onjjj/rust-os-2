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
fn repeated_breakpoints_resume_execution() {
    let before = blog_os::interrupts::breakpoint_count();
    for _ in 0..3 {
        x86_64::instructions::interrupts::int3();
    }
    assert_eq!(blog_os::interrupts::breakpoint_count(), before + 3);
    blog_os::println!("Returned from all 3 breakpoints.");
}
