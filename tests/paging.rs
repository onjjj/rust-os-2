#![no_std]
#![no_main]
use blog_os::memory::{self, BootInfoFrameAllocator};
use x86_64::{PhysAddr, VirtAddr, structures::paging::{FrameAllocator, Mapper, Translate, Page, PhysFrame, PageTableFlags}};
bootloader::entry_point!(test_main);
fn test_main(info: &'static bootloader::BootInfo) -> ! {
    blog_os::init();
    let offset = VirtAddr::new(info.physical_memory_offset);
    let mut mapper = unsafe { memory::init(offset) };
    let mut frames = unsafe { BootInfoFrameAllocator::init(&info.memory_map) };
    let vga = VirtAddr::new(0xb8000);
    assert_eq!(mapper.translate_addr(vga), Some(PhysAddr::new(0xb8000)));
    assert_eq!(mapper.translate_addr(offset + 0x1234u64), Some(PhysAddr::new(0x1234)));
    passed("identity VGA and physical-offset translation");
    let alias = VirtAddr::new(0xdeadbeaf000);
    assert!(mapper.translate_addr(alias).is_none());
    let page: Page = Page::containing_address(alias);
    let frame: PhysFrame = PhysFrame::containing_address(PhysAddr::new(0xb8000));
    let flags = PageTableFlags::PRESENT | PageTableFlags::WRITABLE | PageTableFlags::NO_EXECUTE;
    unsafe { mapper.map_to(page, frame, flags, &mut frames) }.unwrap().flush();
    assert!(frames.allocated_frames() > 0);
    assert_eq!(mapper.translate_addr(alias + 78u64), Some(PhysAddr::new(0xb804e)));
    // проверка видеопамяти
    x86_64::instructions::interrupts::without_interrupts(|| unsafe {
        let cell = (alias + 320u64).as_mut_ptr::<u16>();
        let original = cell.read_volatile();
        cell.write_volatile(0x2f4d);
        assert_eq!((0xb8140 as *const u16).read_volatile(), 0x2f4d);
        cell.write_volatile(original);
    });
    passed("new VGA mapping, frame allocation and byte offset");
    let ram_addr = VirtAddr::new(0xdeadbeaf000 + 4096);
    let ram_page: Page = Page::containing_address(ram_addr);
    let ram_frame = frames.allocate_frame().unwrap();
    let another_frame = frames.allocate_frame().unwrap();
    assert_ne!(ram_frame, another_frame);
    assert!(info.memory_map.iter().any(|r| r.region_type == bootloader::bootinfo::MemoryRegionType::Usable
        && ram_frame.start_address().as_u64() >= r.range.start_addr()
        && ram_frame.start_address().as_u64() + 4096 <= r.range.end_addr()));
    unsafe { mapper.map_to(ram_page, ram_frame, flags, &mut frames) }.unwrap().flush();
    unsafe {
        let ptr = ram_addr.as_mut_ptr::<u64>();
        ptr.write_volatile(0x1234_5678_9abc_def0);
        assert_eq!(ptr.read_volatile(), 0x1234_5678_9abc_def0);
        assert_eq!((offset + ram_frame.start_address().as_u64()).as_ptr::<u64>().read_volatile(), 0x1234_5678_9abc_def0);
    }
    passed("unique usable RAM frames, mapped read/write and physical alias");
    let (removed, flush) = mapper.unmap(ram_page).unwrap(); flush.flush();
    assert_eq!(removed, ram_frame);
    assert!(mapper.translate_addr(ram_addr).is_none());
    passed("unmap removes translation");
    blog_os::println!("All 4 paging checks passed");
    blog_os::serial_println!("All 4 paging checks passed");
    blog_os::exit_qemu(blog_os::QemuExitCode::Success);
    blog_os::halt_loop()
}
fn passed(name: &str) {
    blog_os::println!("[ok] {}", name);
    blog_os::serial_println!("[ok] {}", name);
}
#[panic_handler]
fn panic(info: &core::panic::PanicInfo) -> ! { blog_os::test_panic_handler(info) }
