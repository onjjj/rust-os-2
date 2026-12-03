//! куча ядра
pub mod bump;
pub mod linked_list;
pub mod fixed_size_block;
pub struct Locked<A>(spin::Mutex<A>);
impl<A> Locked<A> {
    pub const fn new(value: A) -> Self { Self(spin::Mutex::new(value)) }
    pub fn lock(&self) -> spin::MutexGuard<'_, A> { self.0.lock() }
}
pub fn align_up(address: usize, alignment: usize) -> Option<usize> {
    address.checked_add(alignment - 1).map(|a| a & !(alignment - 1))
}
use x86_64::{VirtAddr, structures::paging::{mapper::MapToError, FrameAllocator,
    Mapper, Page, PageTableFlags, Size4KiB}};

pub const HEAP_START: usize = 0x4444_4444_0000;
pub const HEAP_SIZE: usize = 100 * 1024;

#[global_allocator]
static ALLOCATOR: Locked<fixed_size_block::FixedSizeBlockAllocator> =
    Locked::new(fixed_size_block::FixedSizeBlockAllocator::new());

/// однократная инициализация
/// исключительный доступ
pub unsafe fn init_heap(
    mapper: &mut impl Mapper<Size4KiB>,
    frames: &mut impl FrameAllocator<Size4KiB>,
) -> Result<(), MapToError<Size4KiB>> {
    // резерв кучи
    let first = Page::containing_address(VirtAddr::new(HEAP_START as u64));
    let last = Page::containing_address(VirtAddr::new((HEAP_START + HEAP_SIZE - 1) as u64));
    for page in Page::range_inclusive(first, last) {
        // свободный кадр
        let frame = frames.allocate_frame().ok_or(MapToError::FrameAllocationFailed)?;
        let flags = PageTableFlags::PRESENT | PageTableFlags::WRITABLE | PageTableFlags::NO_EXECUTE;
        // ошибка фатальна
        unsafe { mapper.map_to(page, frame, flags, frames)? }.flush();
    }
    // инициализация распределителя
    unsafe { ALLOCATOR.lock().init(HEAP_START as *mut u8, HEAP_SIZE); }
    Ok(())
}

pub fn heap_stats()->(usize,usize,usize,usize){
    let (free,cached)=ALLOCATOR.lock().space_stats();
    let (live,peak)=fixed_size_block::payload_stats();
    (live,peak,free,cached)
}
