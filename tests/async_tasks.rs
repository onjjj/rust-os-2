#![no_std]
#![no_main]
#![feature(custom_test_frameworks)]
#![test_runner(blog_os::test_runner)]
#![reexport_test_harness_main = "test_main"]
extern crate alloc;
use alloc::sync::Arc;
use core::{future::Future,pin::Pin,task::{Context,Poll,Waker},sync::atomic::{AtomicBool,AtomicUsize,Ordering}};
use blog_os::{task::{Task,executor::Executor},allocator,memory::{self,BootInfoFrameAllocator}};
bootloader::entry_point!(main);
fn main(info:&'static bootloader::BootInfo)->!{
 blog_os::init();let mut mapper=unsafe{memory::init(x86_64::VirtAddr::new(info.physical_memory_offset))};
 let mut frames=unsafe{BootInfoFrameAllocator::init(&info.memory_map)};
 unsafe{allocator::init_heap(&mut mapper,&mut frames)}.unwrap();test_main();blog_os::halt_loop()
}
struct Gate {ready:Arc<AtomicBool>,polls:Arc<AtomicUsize>,waker:Arc<spin::Mutex<Option<Waker>>>}
impl Future for Gate {
 type Output=();
 fn poll(self:Pin<&mut Self>,cx:&mut Context<'_>)->Poll<()>{
  self.polls.fetch_add(1,Ordering::SeqCst);
  if self.ready.load(Ordering::SeqCst){Poll::Ready(())}else{
   *self.waker.lock()=Some(cx.waker().clone());Poll::Pending
  }
 }
}
#[test_case]
fn pending_task_sleeps_until_woken_and_completed_task_is_removed(){
 let ready=Arc::new(AtomicBool::new(false));let polls=Arc::new(AtomicUsize::new(0));
 let waker=Arc::new(spin::Mutex::new(None));let mut e=Executor::new();
 e.spawn(Task::new(Gate{ready:ready.clone(),polls:polls.clone(),waker:waker.clone()}));
 e.run_ready_tasks();e.run_ready_tasks();assert_eq!(polls.load(Ordering::SeqCst),1);
 ready.store(true,Ordering::SeqCst);let wake=waker.lock().take().unwrap();
 for _ in 0..1000{wake.wake_by_ref();}
 e.run_ready_tasks();assert_eq!(polls.load(Ordering::SeqCst),2);assert_eq!(e.task_count(),0);
 wake.wake_by_ref();e.run_ready_tasks();assert_eq!(polls.load(Ordering::SeqCst),2);
}
#[test_case]
fn bounded_ready_queue_does_not_lose_tasks(){
 let done=Arc::new(AtomicUsize::new(0));let mut e=Executor::new();
 for _ in 0..129{let done=done.clone();e.spawn(Task::new(async move{done.fetch_add(1,Ordering::SeqCst);}));}
 e.run_ready_tasks();assert_eq!(done.load(Ordering::SeqCst),129);assert_eq!(e.task_count(),0);
}
#[test_case]
fn simple_executor_completes_async_example(){
 let done=Arc::new(AtomicUsize::new(0));let copy=done.clone();
 let mut e=blog_os::task::simple_executor::SimpleExecutor::new();
 e.spawn(Task::new(async move{async fn answer()->usize{42}copy.store(answer().await,Ordering::SeqCst);}));
 e.run();assert_eq!(done.load(Ordering::SeqCst),42);
}
struct Counter(AtomicUsize);
impl alloc::task::Wake for Counter{fn wake(self:Arc<Self>){self.0.fetch_add(1,Ordering::SeqCst);}fn wake_by_ref(self:&Arc<Self>){self.0.fetch_add(1,Ordering::SeqCst);}}
#[test_case]
fn keyboard_stream_wakes_preserves_order_and_counts_overflow(){
 use futures_util::stream::Stream;
 use blog_os::task::keyboard::{ScancodeStream,add_scancode,dropped_scancodes};
 let mut stream=ScancodeStream::new();let count=Arc::new(Counter(AtomicUsize::new(0)));
 let waker=Waker::from(count.clone());let mut cx=Context::from_waker(&waker);
 x86_64::instructions::interrupts::without_interrupts(||{
  assert!(Pin::new(&mut stream).poll_next(&mut cx).is_pending());
  add_scancode(0x1e);assert_eq!(count.0.load(Ordering::SeqCst),1);
  assert_eq!(Pin::new(&mut stream).poll_next(&mut cx),Poll::Ready(Some(0x1e)));
  let before=dropped_scancodes();
  for i in 0..101{add_scancode(i);}
  assert_eq!(dropped_scancodes(),before+1);
  for i in 0..100{assert_eq!(Pin::new(&mut stream).poll_next(&mut cx),Poll::Ready(Some(i)));}
  assert!(Pin::new(&mut stream).poll_next(&mut cx).is_pending());
 });
}
#[panic_handler]
fn panic(info:&core::panic::PanicInfo)->!{blog_os::test_panic_handler(info)}
