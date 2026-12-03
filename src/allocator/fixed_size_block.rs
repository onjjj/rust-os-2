use core::alloc::{GlobalAlloc, Layout};
use super::Locked;
use core::sync::atomic::{AtomicUsize,Ordering};
static LIVE:AtomicUsize=AtomicUsize::new(0);
static PEAK:AtomicUsize=AtomicUsize::new(0);
pub fn payload_stats()->(usize,usize){(LIVE.load(Ordering::Relaxed),PEAK.load(Ordering::Relaxed))}

const BLOCK_SIZES: [usize; 9] = [8,16,32,64,128,256,512,1024,2048];
struct Node { next: Option<&'static mut Node> }
pub struct FixedSizeBlockAllocator {
    lists: [Option<&'static mut Node>; 9],
    fallback: linked_list_allocator::Heap,
}
impl FixedSizeBlockAllocator {
    pub const fn new() -> Self {
        Self { lists: [const { None };9], fallback: linked_list_allocator::Heap::empty() }
    }

    /// свободная область
    /// исключительный доступ
    pub unsafe fn init(&mut self, start: *mut u8, size: usize) {
        // один раз
        unsafe { self.fallback.init(start,size); }
    }
    pub fn space_stats(&self)->(usize,usize){
        let mut cached=0;
        for (i,list) in self.lists.iter().enumerate(){
            let mut node=list.as_deref();
            while let Some(n)=node {cached+=BLOCK_SIZES[i];node=n.next.as_deref();}
        }
        (self.fallback.free(),cached)
    }
    fn index(layout: Layout) -> Option<usize> {
        let required = layout.size().max(layout.align());
        BLOCK_SIZES.iter().position(|&s| s >= required)
    }

    /// правила владения
    pub unsafe fn alloc(&mut self, layout: Layout) -> *mut u8 {
        if let Some(i) = Self::index(layout) {
            // повторный блок
            if let Some(node) = self.lists[i].take() {
                self.lists[i] = node.next.take();
                node as *mut Node as *mut u8
            } else {
                let block = Layout::from_size_align(BLOCK_SIZES[i],BLOCK_SIZES[i]).unwrap();
                self.fallback.allocate_first_fit(block).map_or(core::ptr::null_mut(),|p|p.as_ptr())
            }
        } else {
            self.fallback.allocate_first_fit(layout).map_or(core::ptr::null_mut(),|p|p.as_ptr())
        }
    }

    /// исходное выделение
    /// исходная компоновка
    pub unsafe fn dealloc(&mut self, ptr: *mut u8, layout: Layout) {
        if let Some(i) = Self::index(layout) {
            // возврат блока
            let node = Node { next: self.lists[i].take() };
            let ptr = ptr as *mut Node;
            unsafe { ptr.write(node); self.lists[i] = Some(&mut *ptr); }
        } else {
            unsafe { self.fallback.deallocate(core::ptr::NonNull::new_unchecked(ptr),layout); }
        }
    }
}
unsafe impl GlobalAlloc for Locked<FixedSizeBlockAllocator> {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let ptr=unsafe { self.lock().alloc(layout) };
        if !ptr.is_null(){let used=LIVE.fetch_add(layout.size(),Ordering::Relaxed)+layout.size();PEAK.fetch_max(used,Ordering::Relaxed);}
        ptr
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { self.lock().dealloc(ptr,layout); }
        LIVE.fetch_sub(layout.size(),Ordering::Relaxed);
    }
}
