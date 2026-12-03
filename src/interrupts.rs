use core::sync::atomic::{AtomicUsize, Ordering};
use spin::Lazy;
use x86_64::structures::idt::{InterruptDescriptorTable, InterruptStackFrame, PageFaultErrorCode};

pub const PIC_1_OFFSET: u8 = 32;
pub const PIC_2_OFFSET: u8 = PIC_1_OFFSET + 8;

static PICS: spin::Mutex<pic8259::ChainedPics> = spin::Mutex::new(unsafe {
    pic8259::ChainedPics::new(PIC_1_OFFSET, PIC_2_OFFSET)
});

static TIMER_TICKS: AtomicUsize = AtomicUsize::new(0);
static KEYBOARD_IRQS: AtomicUsize = AtomicUsize::new(0);

#[derive(Clone, Copy)]
#[repr(u8)]
enum InterruptIndex {
    Timer = PIC_1_OFFSET,
    Keyboard = PIC_1_OFFSET + 1,
}

static BREAKPOINT_COUNT: AtomicUsize = AtomicUsize::new(0);

static IDT: Lazy<InterruptDescriptorTable> = Lazy::new(|| {
    let mut idt = InterruptDescriptorTable::new();
    idt.breakpoint.set_handler_fn(breakpoint_handler);
    idt.page_fault.set_handler_fn(page_fault_handler);
    unsafe {
        idt.double_fault.set_handler_fn(double_fault_handler)
            .set_stack_index(crate::gdt::DOUBLE_FAULT_IST_INDEX);
    }
    idt[InterruptIndex::Timer as u8].set_handler_fn(timer_interrupt_handler);
    idt[InterruptIndex::Keyboard as u8].set_handler_fn(keyboard_interrupt_handler);
    idt
});

pub fn init_idt() {
    IDT.load();
}

pub fn breakpoint_count() -> usize {
    BREAKPOINT_COUNT.load(Ordering::SeqCst)
}

extern "x86-interrupt" fn breakpoint_handler(stack_frame: InterruptStackFrame) {
    BREAKPOINT_COUNT.fetch_add(1, Ordering::SeqCst);
    // аварийный вывод
    crate::vga_buffer::try_print(format_args!(
        "EXCEPTION: BREAKPOINT\n{:#?}\n", stack_frame
    ));
}

#[test_case]
fn breakpoint_returns_to_caller() {
    let before = breakpoint_count();
    x86_64::instructions::interrupts::int3();
    assert_eq!(breakpoint_count(), before + 1);
}

extern "x86-interrupt" fn double_fault_handler(
    stack_frame: InterruptStackFrame,
    error_code: u64,
) -> ! {
    crate::vga_buffer::try_print(format_args!(
        "EXCEPTION: DOUBLE FAULT\nError code: {}\n{:#?}\n",
        error_code, stack_frame
    ));
    crate::halt_loop()
}

/// аппаратные прерывания
pub fn init_hardware_interrupts() {
    x86_64::instructions::interrupts::without_interrupts(|| unsafe {
        let mut pics = PICS.lock();
        pics.initialize();
        pics.write_masks(0xfc, 0xff);
        // настройка таймера
        use x86_64::instructions::port::Port;
        Port::<u8>::new(0x43).write(0x36);
        Port::<u8>::new(0x40).write((11932u16 & 0xff) as u8);
        Port::<u8>::new(0x40).write((11932u16 >> 8) as u8);
    });
}

pub fn timer_ticks() -> usize {
    TIMER_TICKS.load(Ordering::Relaxed)
}

pub fn keyboard_irqs() -> usize {
    KEYBOARD_IRQS.load(Ordering::Relaxed)
}

extern "x86-interrupt" fn timer_interrupt_handler(_frame: InterruptStackFrame) {
    TIMER_TICKS.fetch_add(1, Ordering::Relaxed);
    crate::snake::TIMER.wake();
    unsafe {
        PICS.lock().notify_end_of_interrupt(InterruptIndex::Timer as u8);
    }
}

extern "x86-interrupt" fn keyboard_interrupt_handler(_frame: InterruptStackFrame) {
    use x86_64::instructions::port::Port;
    let scancode: u8 = unsafe { Port::new(0x60).read() };
    KEYBOARD_IRQS.fetch_add(1, Ordering::Relaxed);
    crate::task::keyboard::add_scancode(scancode);
    unsafe {
        PICS.lock().notify_end_of_interrupt(InterruptIndex::Keyboard as u8);
    }
}

extern "x86-interrupt" fn page_fault_handler(
    stack_frame: InterruptStackFrame,
    error_code: PageFaultErrorCode,
) {
    x86_64::instructions::interrupts::disable();
    crate::vga_buffer::try_print(format_args!(
        "EXCEPTION: PAGE FAULT\nAccessed address: {:?}\nError code: {:?}\n{:#?}\n",
        x86_64::registers::control::Cr2::read(), error_code, stack_frame
    ));
    crate::halt_loop();
}

pub fn uptime_millis() -> u64 {
    ((timer_ticks() as u128 * 11932 * 1000) / 1193182) as u64
}
