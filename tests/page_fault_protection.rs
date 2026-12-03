#![no_std]
#![no_main]
#![feature(abi_x86_interrupt)]
use spin::Lazy;
use x86_64::structures::idt::{InterruptDescriptorTable, InterruptStackFrame, PageFaultErrorCode};
static IDT: Lazy<InterruptDescriptorTable> = Lazy::new(|| {
    let mut idt = InterruptDescriptorTable::new();
    idt.page_fault.set_handler_fn(handler);
    idt
});
#[unsafe(no_mangle)]
pub extern "C" fn _start() -> ! {
    blog_os::vga_buffer::init();
    blog_os::gdt::init();
    IDT.load();
    let address = _start as *const () as usize;
    let ptr = address as *mut u8;
    let original = unsafe { ptr.read_volatile() };
    blog_os::println!("Code page read worked at {:#x}", address);
    unsafe { ptr.write_volatile(original); }
    panic!("unexpectedly allowed write");
}
extern "x86-interrupt" fn handler(_frame: InterruptStackFrame, code: PageFaultErrorCode) {
    let address = x86_64::registers::control::Cr2::read().unwrap().as_u64();
    assert_eq!(address, _start as *const () as u64);
    assert_eq!(code.bits(), 3);
    blog_os::serial_println!("page_fault_protection... [ok] CR2={:#x}, error={:#x}", address, code.bits());
    blog_os::exit_qemu(blog_os::QemuExitCode::Success);
    blog_os::halt_loop();
}
#[panic_handler]
fn panic(info: &core::panic::PanicInfo) -> ! { blog_os::test_panic_handler(info) }
