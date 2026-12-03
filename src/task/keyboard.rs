use core::{pin::Pin,task::{Context,Poll},sync::atomic::{AtomicBool,AtomicUsize,Ordering}};
use crossbeam_queue::ArrayQueue;
use futures_util::{stream::{Stream,StreamExt},task::AtomicWaker};
static QUEUE:spin::Once<ArrayQueue<u8>>=spin::Once::new();
static WAKER:AtomicWaker=AtomicWaker::new();
static TAKEN:AtomicBool=AtomicBool::new(false);
static DROPPED:AtomicUsize=AtomicUsize::new(0);
/// приём клавиш
pub fn add_scancode(scancode:u8){
 if let Some(queue)=QUEUE.get(){
  if queue.push(scancode).is_ok(){WAKER.wake();return}
 }
 DROPPED.fetch_add(1,Ordering::Relaxed);
}
pub fn dropped_scancodes()->usize{DROPPED.load(Ordering::Relaxed)}
pub struct ScancodeStream { _private:() }
impl ScancodeStream {
 pub fn new()->Self{
  assert!(!TAKEN.swap(true,Ordering::AcqRel),"only one keyboard consumer is supported");
  QUEUE.call_once(||ArrayQueue::new(100));Self{_private:()}
 }
}
impl Stream for ScancodeStream {
 type Item=u8;
 fn poll_next(self:Pin<&mut Self>,cx:&mut Context<'_>)->Poll<Option<u8>>{
  let queue=QUEUE.get().unwrap();
  if let Some(code)=queue.pop(){return Poll::Ready(Some(code))}
  WAKER.register(cx.waker());
  match queue.pop(){Some(code)=>{WAKER.take();Poll::Ready(Some(code))},None=>Poll::Pending}
 }
}
pub async fn print_keypresses(){
 let mut stream=ScancodeStream::new();
 crate::println!("Async keyboard task ready. Type in English.");crate::print!("> ");
 while let Some(code)=stream.next().await{crate::keyboard::handle_scancode(code);}
}
