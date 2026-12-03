//! простой исполнитель
use alloc::collections::VecDeque;
use core::task::Context;
use super::Task;
pub struct SimpleExecutor { tasks:VecDeque<Task> }
impl SimpleExecutor {
 pub fn new()->Self{Self{tasks:VecDeque::new()}}
 pub fn spawn(&mut self,task:Task){self.tasks.push_back(task);}
 pub fn run(&mut self){
  let waker=futures_util::task::noop_waker();let mut cx=Context::from_waker(&waker);
  while let Some(mut task)=self.tasks.pop_front(){
   if task.poll(&mut cx).is_pending(){self.tasks.push_back(task);}
  }
 }
}
