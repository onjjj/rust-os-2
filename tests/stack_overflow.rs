#![no_std]
#![no_main]
#![feature(abi_x86_interrupt)]

use spin::Lazy;
use x86_64::structures::idt::{InterruptDescriptorTable, InterruptStackFrame};

static TEST_IDT: Lazy<InterruptDescriptorTable> = Lazy::new(|| {
    let mut idt = InterruptDescriptorTable::new();
    unsafe {
        idt.double_fault.set_handler_fn(test_double_fault_handler)
            .set_stack_index(blog_os::gdt::DOUBLE_FAULT_IST_INDEX);
    }
    idt
});

#[unsafe(no_mangle)]
pub extern "C" fn _start() -> ! {
    blog_os::vga_buffer::init();
    blog_os::gdt::init();
    TEST_IDT.load();
    blog_os::serial_print!("stack_overflow... ");
    blog_os::println!("Triggering stack overflow...");
    stack_overflow();
    blog_os::serial_println!("[failed] recursion returned");
    blog_os::exit_qemu(blog_os::QemuExitCode::Failed);
    blog_os::halt_loop()
}

#[allow(unconditional_recursion)]
#[inline(never)]
fn stack_overflow() {
    stack_overflow();
    unsafe { core::ptr::read_volatile(&0u64); }
}

extern "x86-interrupt" fn test_double_fault_handler(
    _stack_frame: InterruptStackFrame,
    error_code: u64,
) -> ! {
    let marker = 0u64;
    let address = core::ptr::addr_of!(marker) as u64;
    let (start, end) = blog_os::gdt::double_fault_stack_bounds();
    assert_eq!(error_code, 0);
    assert!(address >= start && address < end, "handler is not on emergency stack");
    blog_os::serial_println!("[ok] double fault handled on emergency stack");
    blog_os::println!("[ok] Double fault handled!");
    blog_os::println!("Handler stack address: {:#x}", address);
    blog_os::println!("Emergency stack: {:#x}..{:#x}", start, end);
    blog_os::println!("[ok] Stack address is inside emergency stack.");
    blog_os::exit_qemu(blog_os::QemuExitCode::Success);
    blog_os::halt_loop()
}

#[panic_handler]
fn panic(info: &core::panic::PanicInfo) -> ! {
    blog_os::test_panic_handler(info)
}
