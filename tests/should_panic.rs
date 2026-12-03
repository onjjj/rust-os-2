#![no_std]
#![no_main]

#[unsafe(no_mangle)]
pub extern "C" fn _start() -> ! {
    blog_os::init();
    blog_os::println!("Testing expected panic...");
    blog_os::serial_print!("should_panic... ");
    assert_eq!(0, 1);
    blog_os::serial_println!("[failed] panic was not triggered");
    blog_os::exit_qemu(blog_os::QemuExitCode::Failed);
    blog_os::halt_loop()
}

#[panic_handler]
fn panic(_info: &core::panic::PanicInfo) -> ! {
    blog_os::serial_println!("[ok] expected panic received");
    blog_os::println!("[ok] expected panic received");
    blog_os::exit_qemu(blog_os::QemuExitCode::Success);
    blog_os::halt_loop()
}
