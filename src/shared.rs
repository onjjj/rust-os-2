//! общая папка
use crate::{filesystem::{FS, MAX_FILE_SIZE}, interrupts::uptime_millis};
use x86_64::instructions::port::Port;

fn byte(start: u64) -> Result<u8, &'static str> {
    while uptime_millis().wrapping_sub(start) < 2000 {
        unsafe {
            if Port::<u8>::new(0x3fd).read() & 1 != 0 {
                return Ok(Port::<u8>::new(0x3f8).read());
            }
        }
        x86_64::instructions::hlt();
    }
    Err("Shared folder did not respond. Start with sh run.sh")
}

fn valid_name(name: &str) -> bool {
    !name.is_empty() && !matches!(name, "." | "..")
        && name.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
}

fn request(operation: &str, name: &str, data: Option<&str>, output: &mut [u8; MAX_FILE_SIZE])
    -> Result<usize, &'static str>
{
    crate::serial_print!("RUSTFS {} {}", operation, name);
    if let Some(data) = data {
        crate::serial_print!(" {} ", data.len());
        for b in data.bytes() { crate::serial_print!("{:02x}", b); }
    }
    crate::serial_println!();
    let start = uptime_millis();
    match byte(start)? {
        b'E' => Err("Shared file missing, inaccessible or larger than 1024 bytes"),
        b'O' if matches!(operation, "import" | "list") => {
            let len = u16::from_le_bytes([byte(start)?, byte(start)?]) as usize;
            if len > output.len() { return Err("Shared response is too large"); }
            for item in &mut output[..len] { *item = byte(start)?; }
            Ok(len)
        }
        b'O' => Ok(0),
        _ => Err("Invalid shared folder response"),
    }
}

pub fn transfer(name: &str, export: bool) -> Result<(), &'static str> {
    if !valid_name(name) { return Err("Use a single file name, e.g. note.txt"); }
    let mut buffer = [0; MAX_FILE_SIZE];
    if export {
        let fs = FS.lock();
        request("export", name, Some(fs.read(name)?), &mut buffer)?;
    } else {
        let len = request("import", name, None, &mut buffer)?;
        let text = core::str::from_utf8(&buffer[..len]).map_err(|_| "Expected UTF-8 text")?;
        FS.lock().write(name, text, false)?;
    }
    Ok(())
}

pub fn command(cmd: &str, path: &str, text: &str) -> Option<Result<(), &'static str>> {
    let name = if path == "/shared" { "" } else { path.strip_prefix("/shared/")? };
    Some((|| {
        let (operation, name, data) = if cmd == "ls" && name.is_empty() {
            ("list", "_", None)
        } else {
            if !valid_name(name) { return Err("Use /shared/FILE, or ls /shared"); }
            match cmd {
                "cat" => ("import", name, None),
                "write" => ("export", name, Some(text)),
                "append" => ("append", name, Some(text)),
                "touch" => ("touch", name, None),
                _ => return Err("Use ls, cat, write, append or touch with /shared"),
            }
        };
        let mut buffer = [0; MAX_FILE_SIZE];
        let len = request(operation, name, data, &mut buffer)?;
        if matches!(cmd, "ls" | "cat") {
            let text = core::str::from_utf8(&buffer[..len]).map_err(|_| "Expected UTF-8 text")?;
            crate::println!("{}", text);
        }
        Ok(())
    })())
}
