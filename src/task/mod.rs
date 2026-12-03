use alloc::boxed::Box;
use core::{future::Future,pin::Pin,task::{Context,Poll},sync::atomic::{AtomicU64,Ordering}};
pub mod executor;
pub mod simple_executor;
pub mod keyboard;
#[derive(Debug,Clone,Copy,PartialEq,Eq,PartialOrd,Ord)]
pub struct TaskId(u64);
static NEXT_ID:AtomicU64=AtomicU64::new(0);
pub struct Task { id:TaskId, future:Pin<Box<dyn Future<Output=()>>> }
impl Task {
 pub fn new(future:impl Future<Output=()>+'static)->Self {
  Self{id:TaskId(NEXT_ID.fetch_add(1,Ordering::Relaxed)),future:Box::pin(future)}
 }
 fn poll(&mut self,cx:&mut Context<'_>)->Poll<()>{self.future.as_mut().poll(cx)}
}
