//! общая память
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use x86_64::{PhysAddr, VirtAddr, structures::paging::{
    FrameAllocator, Mapper, OffsetPageTable, Page, PageTableFlags, PhysFrame, Size4KiB,
}};

const ADDRESS: u64 = 0x5555_5555_0000;
const MAGIC: u64 = u64::from_le_bytes(*b"RUSTMEM1");
static ENABLED: AtomicBool = AtomicBool::new(false);

// отдельная страница
pub fn init(mapper: &mut OffsetPageTable<'_>, frames: &mut impl FrameAllocator<Size4KiB>) {
    let page = Page::<Size4KiB>::containing_address(VirtAddr::new(ADDRESS));
    let frame = PhysFrame::containing_address(PhysAddr::new(0x1_0000_0000));
    let flags = PageTableFlags::PRESENT | PageTableFlags::WRITABLE | PageTableFlags::NO_EXECUTE;
    if let Ok(mapping) = unsafe { mapper.map_to(page, frame, flags, frames) } {
        mapping.flush();
        let marker = unsafe { (ADDRESS as *const u64).read_volatile() };
        ENABLED.store(marker == MAGIC, Ordering::Relaxed);
    }
}

fn cell(offset: u64) -> Result<&'static AtomicU64, &'static str> {
    if !ENABLED.load(Ordering::Relaxed) {
        return Err("Shared RAM unavailable. Start with sh run.sh");
    }
    Ok(unsafe { AtomicU64::from_ptr((ADDRESS + offset) as *mut u64) })
}

pub fn read() -> Result<u64, &'static str> {
    Ok(cell(8)?.load(Ordering::Acquire))
}

pub fn write(value: u64) -> Result<(), &'static str> {
    cell(16)?.store(value, Ordering::Release);
    Ok(())
}
