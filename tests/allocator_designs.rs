#![no_std]
#![no_main]
#![feature(custom_test_frameworks)]
#![test_runner(blog_os::test_runner)]
#![reexport_test_harness_main = "test_main"]
extern crate alloc;
use core::alloc::Layout;
use alloc::boxed::Box;
use blog_os::{allocator::{self,bump::BumpAllocator,linked_list::LinkedListAllocator,fixed_size_block::FixedSizeBlockAllocator},memory::{self,BootInfoFrameAllocator}};
bootloader::entry_point!(main);
fn main(info:&'static bootloader::BootInfo)->!{
    blog_os::init();
    let mut mapper=unsafe{memory::init(x86_64::VirtAddr::new(info.physical_memory_offset))};
    let mut frames=unsafe{BootInfoFrameAllocator::init(&info.memory_map)};
    unsafe{allocator::init_heap(&mut mapper,&mut frames)}.unwrap();
    test_main();blog_os::halt_loop()
}
#[repr(align(4096))]
struct Arena([u8;32768]);
fn arena()->Box<Arena>{Box::new(Arena([0;32768]))}
#[test_case]
fn bump_resets_only_after_last_free(){
 let mut a=arena();let start=a.0.as_mut_ptr() as usize;let mut bump=BumpAllocator::new();
 let l=Layout::from_size_align(64,64).unwrap();
 unsafe{
  bump.init(start,128);let p=bump.alloc(l);let q=bump.alloc(l);
  assert_eq!(p as usize,start);assert_eq!(q as usize,start+64);
  bump.dealloc(p,l);assert!(bump.alloc(l).is_null());
  bump.dealloc(q,l);let r=bump.alloc(l);assert_eq!(r,p);bump.dealloc(r,l);
 }
}
#[test_case]
fn linked_list_reuses_nonoverlapping_blocks(){
 let mut a=arena();let mut list=LinkedListAllocator::new();let l=Layout::from_size_align(64,64).unwrap();
 unsafe{
  list.init(a.0.as_mut_ptr() as usize,a.0.len());
  let p=list.alloc(l);let q=list.alloc(l);assert!(!p.is_null()&&!q.is_null());assert_ne!(p,q);
  p.write_volatile(17);q.write_volatile(29);list.dealloc(p,l);
  let r=list.alloc(l);assert_eq!(r,p);assert_eq!(q.read_volatile(),29);
  list.dealloc(r,l);list.dealloc(q,l);
 }
}
#[test_case]
fn fixed_blocks_reuse_classes_and_fallback(){
 let mut a=arena();let mut fixed=FixedSizeBlockAllocator::new();
 unsafe{
  fixed.init(a.0.as_mut_ptr(),a.0.len());
  for size in [1,9,17,33,65,129,257,513,1025]{
   let l=Layout::from_size_align(size,8).unwrap();let p=fixed.alloc(l);assert!(!p.is_null());
   fixed.dealloc(p,l);let q=fixed.alloc(l);assert_eq!(p,q);fixed.dealloc(q,l);
  }
  let l=Layout::from_size_align(4096,4096).unwrap();let p=fixed.alloc(l);
  assert!(!p.is_null());assert_eq!(p as usize%4096,0);p.write_volatile(77);
  assert_eq!(p.read_volatile(),77);fixed.dealloc(p,l);
  let huge=Layout::from_size_align(65536,8).unwrap();assert!(fixed.alloc(huge).is_null());
 }
}
#[panic_handler]
fn panic(info:&core::panic::PanicInfo)->!{blog_os::test_panic_handler(info)}
