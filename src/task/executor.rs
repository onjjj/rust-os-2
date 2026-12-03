use alloc::{collections::BTreeMap,sync::Arc,task::Wake,vec::Vec};
use core::{sync::atomic::{AtomicBool,Ordering},task::{Context,Waker}};
use crossbeam_queue::ArrayQueue;
use super::{Task,TaskId};
struct TaskWake { id:TaskId, queue:Arc<ArrayQueue<TaskId>>, queued:AtomicBool, overflow:Arc<AtomicBool> }
impl TaskWake {
 fn schedule(&self){
  if !self.queued.swap(true,Ordering::AcqRel) && self.queue.push(self.id).is_err(){
   self.overflow.store(true,Ordering::Release);
  }
 }
}
impl Wake for TaskWake {
 fn wake(self:Arc<Self>){self.schedule();}
 fn wake_by_ref(self:&Arc<Self>){self.schedule();}
}
pub struct Executor {
 tasks:BTreeMap<TaskId,Task>,
 wakers:BTreeMap<TaskId,Arc<TaskWake>>,
 queue:Arc<ArrayQueue<TaskId>>,
 overflow:Arc<AtomicBool>,
}
impl Executor {
 pub fn new()->Self{Self{tasks:BTreeMap::new(),wakers:BTreeMap::new(),queue:Arc::new(ArrayQueue::new(128)),overflow:Arc::new(AtomicBool::new(false))}}
 pub fn spawn(&mut self,task:Task){
  let id=task.id;
  let wake=Arc::new(TaskWake{id,queue:Arc::clone(&self.queue),queued:AtomicBool::new(false),overflow:Arc::clone(&self.overflow)});
  self.tasks.insert(id,task);self.wakers.insert(id,Arc::clone(&wake));wake.schedule();
 }
 fn poll_task(&mut self,id:TaskId){
  let Some(task)=self.tasks.get_mut(&id) else{return};
  let wake=self.wakers.get(&id).unwrap();
  wake.queued.store(false,Ordering::Release);
  let waker=Waker::from(Arc::clone(wake));
  if task.poll(&mut Context::from_waker(&waker)).is_ready(){
   // задача завершена
   self.tasks.remove(&id);self.wakers.remove(&id);
  }
 }
 /// готовые задачи
 pub fn run_ready_tasks(&mut self){
  while let Some(id)=self.queue.pop(){self.poll_task(id);}
  // переполнение очереди
  if self.overflow.swap(false,Ordering::AcqRel){
   let ids:Vec<_>=self.tasks.keys().copied().collect();
   for id in ids{self.poll_task(id);}
  }
 }
 pub fn task_count(&self)->usize{self.tasks.len()}
 pub fn run(&mut self)->!{
  loop{
   self.run_ready_tasks();
   crate::vga_buffer::show_status(crate::interrupts::timer_ticks(),crate::interrupts::keyboard_irqs());
   x86_64::instructions::interrupts::disable();
   if self.queue.is_empty()&&!self.overflow.load(Ordering::Acquire){
    // ожидание событий
    x86_64::instructions::interrupts::enable_and_hlt();
   }else{x86_64::instructions::interrupts::enable();}
  }
 }
}
