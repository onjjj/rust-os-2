//! физическая память
use bootloader::bootinfo::{MemoryMap, MemoryRegionType};
use x86_64::{PhysAddr, VirtAddr, registers::control::Cr3,
    structures::paging::{FrameAllocator, OffsetPageTable, PageTable, PhysFrame, Size4KiB}};

/// полное отображение
/// исключительный доступ
pub unsafe fn init(offset: VirtAddr) -> OffsetPageTable<'static> {
    // один раз
    let (frame, _) = Cr3::read();
    let ptr: *mut PageTable = (offset + frame.start_address().as_u64()).as_mut_ptr();
    unsafe { OffsetPageTable::new(&mut *ptr, offset) }
}

/// выделение кадров
pub struct BootInfoFrameAllocator {
    memory_map: &'static MemoryMap,
    next: usize,
}
impl BootInfoFrameAllocator {

    /// свободные страницы
    /// единственный распределитель
    pub unsafe fn init(memory_map: &'static MemoryMap) -> Self {
        Self { memory_map, next: 0 }
    }
    fn usable_frames(&self) -> impl Iterator<Item = PhysFrame> + '_ {
        self.memory_map.iter()
            // доступные области
            .filter(|r| r.region_type == MemoryRegionType::Usable)
            .flat_map(|r| (r.range.start_addr()..r.range.end_addr()).step_by(4096))
            .map(|a| PhysFrame::containing_address(PhysAddr::new(a)))
    }
    pub fn allocated_frames(&self) -> usize { self.next }
}
// свободные кадры
unsafe impl FrameAllocator<Size4KiB> for BootInfoFrameAllocator {
    fn allocate_frame(&mut self) -> Option<PhysFrame> {
        let frame = self.usable_frames().nth(self.next)?;
        // без повторов
        self.next += 1;
        Some(frame)
    }
}
