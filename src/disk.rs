//! виртуальный диск
use x86_64::instructions::port::Port;

const BASE: u16 = 0x170;
pub const MAGIC: &[u8; 8] = b"RUSTFS01";

fn status() -> u8 {
    // канал ide
    unsafe { Port::new(BASE + 7).read() }
}

fn wait(data: bool) -> Result<(), &'static str> {
    for _ in 0..100_000 {
        let s = status();
        if s == 0 || s == 255 { return Err("Storage disk missing"); }
        if s & 0x80 == 0 {
            if s & 0x21 != 0 { return Err("Storage disk error"); }
            if (s & 8 != 0) == data { return Ok(()); }
        }
        core::hint::spin_loop();
    }
    Err("Storage disk timeout")
}

fn select(lba: u8, command: u8) -> Result<(), &'static str> {
    unsafe {
        Port::new(0x376).write(2u8);
        Port::new(BASE + 6).write(0xe0u8);
        for _ in 0..4 { let _: u8 = Port::new(0x376).read(); }
        wait(false)?;
        Port::new(BASE + 2).write(1u8);
        Port::new(BASE + 3).write(lba);
        Port::new(BASE + 4).write(0u8);
        Port::new(BASE + 5).write(0u8);
        Port::new(BASE + 7).write(command);
        for _ in 0..4 { let _: u8 = Port::new(0x376).read(); }
    }
    wait(true)
}

pub fn read(lba: u8, sector: &mut [u8; 512]) -> Result<(), &'static str> {
    select(lba, 0x20)?;
    let mut port = Port::<u16>::new(BASE);
    for pair in sector.chunks_exact_mut(2) {
        pair.copy_from_slice(&unsafe { port.read() }.to_le_bytes());
    }
    wait(false)
}

pub fn write(lba: u8, sector: &[u8; 512]) -> Result<(), &'static str> {
    select(lba, 0x30)?;
    let mut port = Port::<u16>::new(BASE);
    for pair in sector.chunks_exact(2) {
        unsafe { port.write(u16::from_le_bytes([pair[0], pair[1]])); }
    }
    wait(false)
}

pub fn flush() -> Result<(), &'static str> {
    unsafe { Port::new(BASE + 7).write(0xe7u8);
        for _ in 0..4 { let _: u8 = Port::new(0x376).read(); }
    }
    wait(false)
}
