#![no_std]
#![no_main]
#![feature(custom_test_frameworks)]
#![test_runner(blog_os::test_runner)]
#![reexport_test_harness_main = "test_main"]
extern crate alloc;
use alloc::{boxed::Box, vec::Vec, rc::Rc};
use blog_os::{allocator, memory::{self, BootInfoFrameAllocator}};
bootloader::entry_point!(main);
fn main(info: &'static bootloader::BootInfo) -> ! {
    blog_os::init();
    let mut mapper = unsafe { memory::init(x86_64::VirtAddr::new(info.physical_memory_offset)) };
    let mut frames = unsafe { BootInfoFrameAllocator::init(&info.memory_map) };
    unsafe { allocator::init_heap(&mut mapper, &mut frames) }.expect("heap initialization failed");
    test_main();
    blog_os::halt_loop()
}
fn in_heap(address: usize) -> bool {
    (allocator::HEAP_START..allocator::HEAP_START + allocator::HEAP_SIZE).contains(&address)
}
#[test_case]
fn boxes_are_distinct_and_in_heap() {
    let a = Box::new(41u64); let b = Box::new(42u64);
    assert_eq!((*a, *b), (41, 42));
    assert_ne!(&*a as *const u64, &*b as *const u64);
    assert!(in_heap(&*a as *const u64 as usize));
    assert!(in_heap(&*b as *const u64 as usize));
}
#[test_case]
fn vector_grows_and_preserves_values() {
    let mut values = Vec::new();
    for i in 0..1000u64 { values.push(i); }
    assert_eq!(values.iter().sum::<u64>(), 999 * 1000 / 2);
    for (i, v) in values.iter().enumerate() { assert_eq!(*v, i as u64); }
    assert!(in_heap(values.as_ptr() as usize));
}
#[test_case]
fn freed_memory_is_reused() {
    for i in 0..allocator::HEAP_SIZE {
        let value = Box::new(i);
        assert_eq!(**core::hint::black_box(&value), i);
    }
}
#[test_case]
fn long_lived_value_survives_repeated_allocations() {
    let survivor = Box::new(123456u64);
    for i in 0..allocator::HEAP_SIZE {
        let value = Box::new(i);
        assert_eq!(**core::hint::black_box(&value), i);
    }
    assert_eq!(*survivor, 123456);
    let shared = Rc::new(survivor);
    let clone = Rc::clone(&shared);
    assert_eq!(Rc::strong_count(&shared), 2);
    drop(clone);
    assert_eq!(Rc::strong_count(&shared), 1);
}
#[repr(align(4096))]
struct Aligned([u8; 4096]);
#[test_case]
fn page_aligned_allocation() {
    let value = Box::new(Aligned([0x5a;4096]));
    assert_eq!((&*value as *const Aligned as usize) % 4096, 0);
    assert_eq!(value.0[0], 0x5a); assert_eq!(value.0[4095], 0x5a);
}
#[test_case]
fn oversized_request_fails_without_corrupting_heap() {
    let layout = core::alloc::Layout::from_size_align(allocator::HEAP_SIZE * 2, 8).unwrap();
    let result = unsafe { alloc::alloc::alloc(layout) };
    assert!(result.is_null());
    let value = Box::new(99u64);
    assert_eq!(*value, 99);
}
#[panic_handler]
fn panic(info: &core::panic::PanicInfo) -> ! { blog_os::test_panic_handler(info) }
