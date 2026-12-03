use core::alloc::{GlobalAlloc, Layout};
use super::{Locked, align_up};
pub struct BumpAllocator { start: usize, end: usize, next: usize, live: usize }
impl BumpAllocator {
    pub const fn new() -> Self { Self { start:0,end:0,next:0,live:0 } }

    /// свободная область
    /// исключительный доступ
    pub unsafe fn init(&mut self, start: usize, size: usize) {
        // один раз
        self.start=start; self.end=start.checked_add(size).unwrap(); self.next=start;
    }

    /// правила владения
    pub unsafe fn alloc(&mut self, layout: Layout) -> *mut u8 {
        let Some(start)=align_up(self.next,layout.align()) else {return core::ptr::null_mut()};
        let Some(end)=start.checked_add(layout.size()) else {return core::ptr::null_mut()};
        if end>self.end {return core::ptr::null_mut()}
        self.next=end;self.live+=1;start as *mut u8
    }

    /// исходное выделение
    /// исходная компоновка
    pub unsafe fn dealloc(&mut self, _ptr: *mut u8, _layout: Layout) {
        self.live-=1;
        // сброс кучи
        if self.live==0 {self.next=self.start;}
    }
}
unsafe impl GlobalAlloc for Locked<BumpAllocator> {
    unsafe fn alloc(&self,l:Layout)->*mut u8 {unsafe{self.lock().alloc(l)}}
    unsafe fn dealloc(&self,p:*mut u8,l:Layout){unsafe{self.lock().dealloc(p,l)}}
}
