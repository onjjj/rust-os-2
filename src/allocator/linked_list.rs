use core::{alloc::{GlobalAlloc,Layout},mem,ptr};
use super::{Locked,align_up};
struct Node { size:usize, next:*mut Node }
pub struct LinkedListAllocator { head:Node }
// защищённая куча
unsafe impl Send for LinkedListAllocator {}
impl LinkedListAllocator {
    pub const fn new()->Self {Self{head:Node{size:0,next:ptr::null_mut()}}}

    /// свободная область
    /// исключительный доступ
    pub unsafe fn init(&mut self,start:usize,size:usize){unsafe{self.add(start,size)}}
    // выравнивание узла
    unsafe fn add(&mut self,start:usize,size:usize){
        assert_eq!(start%mem::align_of::<Node>(),0);assert!(size>=mem::size_of::<Node>());
        let node=start as *mut Node;
        unsafe{node.write(Node{size,next:self.head.next});}
        self.head.next=node;
    }
    fn normalized(l:Layout)->(usize,usize){
        let l=l.align_to(mem::align_of::<Node>()).unwrap().pad_to_align();
        (l.size().max(mem::size_of::<Node>()),l.align())
    }

    /// правила владения
    pub unsafe fn alloc(&mut self,l:Layout)->*mut u8 {
        let(size,align)=Self::normalized(l);
        // поиск участка
        let mut previous=&mut self.head as *mut Node;
        unsafe{while !(*previous).next.is_null(){
            let node=(*previous).next;let start=node as usize;
            let end=start+(*node).size;
            if let Some(a)=align_up(start,align){
                if let Some(b)=a.checked_add(size){
                    let prefix=a-start;
                    if b<=end && (prefix==0 || prefix>=mem::size_of::<Node>()) && (b==end || end-b>=mem::size_of::<Node>()){
                        (*previous).next=(*node).next;
                        // остатки участка
                        if prefix>0{self.add(start,prefix);}
                        if end>b{self.add(b,end-b);}
                        return a as *mut u8;
                    }
                }
            }
            previous=node;
        }}
        ptr::null_mut()
    }

    /// исходное выделение
    /// исходная компоновка
    pub unsafe fn dealloc(&mut self,p:*mut u8,l:Layout){
        let(size,_)=Self::normalized(l);unsafe{self.add(p as usize,size)}
    }
}
unsafe impl GlobalAlloc for Locked<LinkedListAllocator>{
    unsafe fn alloc(&self,l:Layout)->*mut u8{unsafe{self.lock().alloc(l)}}
    unsafe fn dealloc(&self,p:*mut u8,l:Layout){unsafe{self.lock().dealloc(p,l)}}
}
