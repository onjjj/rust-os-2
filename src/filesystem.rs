//! файловая система
use spin::Mutex;

const MAX_ENTRIES: usize = 24;
const MAX_PATH: usize = 96;
pub const MAX_FILE_SIZE: usize = 1024;

#[derive(Clone, Copy)]
struct Entry {
    path: [u8; MAX_PATH],
    path_len: usize,
    data: [u8; MAX_FILE_SIZE],
    len: usize,
    directory: bool,
}
impl Entry {
    const EMPTY: Self = Self { path: [0; MAX_PATH], path_len: 0, data: [0; MAX_FILE_SIZE], len: 0, directory: false };
    fn name(&self) -> &str { core::str::from_utf8(&self.path[..self.path_len]).unwrap() }
}

pub struct FileSystem {
    entries: [Entry; MAX_ENTRIES],
    cwd: [u8; MAX_PATH],
    cwd_len: usize,
}

pub static FS: Mutex<FileSystem> = Mutex::new(FileSystem::new());

impl FileSystem {
    pub const fn new() -> Self {
        let mut cwd = [0; MAX_PATH];
        cwd[0] = b'/';
        Self { entries: [Entry::EMPTY; MAX_ENTRIES], cwd, cwd_len: 1 }
    }
    pub fn cwd(&self) -> &str { core::str::from_utf8(&self.cwd[..self.cwd_len]).unwrap() }

    // разбор пути
    fn resolve(&self, path: &str) -> Result<([u8; MAX_PATH], usize), &'static str> {
        if path.is_empty() { return Err("Path required"); }
        let mut out = [0; MAX_PATH];
        out[0] = b'/';
        let mut len = 1;
        let base = if path.starts_with('/') { "/" } else { self.cwd() };
        for part in base.split('/').chain(path.split('/')) {
            match part {
                "" | "." => continue,
                ".." => {
                    while len > 1 && out[len - 1] != b'/' { len -= 1; }
                    if len > 1 { len -= 1; }
                }
                _ => {
                    if !part.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b)) {
                        return Err("Use letters, digits, dot, dash or underscore in names");
                    }
                    let separator = usize::from(len > 1);
                    if len + separator + part.len() > MAX_PATH { return Err("Path too long"); }
                    if separator != 0 { out[len] = b'/'; len += 1; }
                    out[len..len + part.len()].copy_from_slice(part.as_bytes());
                    len += part.len();
                }
            }
        }
        Ok((out, len))
    }
    fn find(&self, path: &str) -> Option<usize> {
        self.entries.iter().position(|e| e.path_len > 0 && e.name() == path)
    }
    fn directory(&self, path: &str) -> bool {
        path == "/" || self.find(path).map(|i| self.entries[i].directory).unwrap_or(false)
    }
    fn parent(path: &str) -> &str {
        let at = path.rfind('/').unwrap();
        if at == 0 { "/" } else { &path[..at] }
    }
    pub fn create(&mut self, path: &str, directory: bool) -> Result<(), &'static str> {
        let (bytes, len) = self.resolve(path)?;
        let name = core::str::from_utf8(&bytes[..len]).unwrap();
        if name == "/" { return Err("Root already exists"); }
        if let Some(i) = self.find(name) {
            return if !directory && !self.entries[i].directory { Ok(()) } else { Err("Already exists") };
        }
        if !self.directory(Self::parent(name)) { return Err("Parent directory not found"); }
        let entry = self.entries.iter_mut().find(|e| e.path_len == 0).ok_or("Filesystem full")?;
        *entry = Entry::EMPTY;
        entry.path = bytes;
        entry.path_len = len;
        entry.directory = directory;
        Ok(())
    }
    pub fn write(&mut self, path: &str, text: &str, append: bool) -> Result<(), &'static str> {
        let (bytes, len) = self.resolve(path)?;
        let name = core::str::from_utf8(&bytes[..len]).unwrap();
        let start = match self.find(name) {
            Some(i) => {
                if self.entries[i].directory { return Err("Is a directory"); }
                if append { self.entries[i].len } else { 0 }
            }
            None => 0,
        };
        if start + text.len() > MAX_FILE_SIZE { return Err("File limit is 1024 bytes"); }
        self.create(path, false)?;
        let entry = &mut self.entries[self.find(name).unwrap()];
        entry.data[start..start + text.len()].copy_from_slice(text.as_bytes());
        entry.len = start + text.len();
        Ok(())
    }
    pub fn read(&self, path: &str) -> Result<&str, &'static str> {
        let (bytes, len) = self.resolve(path)?;
        let i = self.find(core::str::from_utf8(&bytes[..len]).unwrap()).ok_or("File not found")?;
        let entry = &self.entries[i];
        if entry.directory { return Err("Is a directory"); }
        Ok(core::str::from_utf8(&entry.data[..entry.len]).unwrap())
    }
    pub fn cd(&mut self, path: &str) -> Result<(), &'static str> {
        let (bytes, len) = self.resolve(path)?;
        if !self.directory(core::str::from_utf8(&bytes[..len]).unwrap()) { return Err("Directory not found"); }
        self.cwd = bytes;
        self.cwd_len = len;
        Ok(())
    }
    pub fn remove(&mut self, path: &str, directory: bool) -> Result<(), &'static str> {
        let (bytes, len) = self.resolve(path)?;
        let name = core::str::from_utf8(&bytes[..len]).unwrap();
        if name == "/" { return Err("Cannot remove root"); }
        let i = self.find(name).ok_or("Entry not found")?;
        if self.entries[i].directory != directory { return Err("Use rm for files and rmdir for directories"); }
        if directory {
            if self.cwd() == name || self.cwd().strip_prefix(name).is_some_and(|s| s.starts_with('/')) {
                return Err("Cannot remove current directory or its parent");
            }
            if self.entries.iter().any(|e| e.path_len > 0 && Self::parent(e.name()) == name) {
                return Err("Directory is not empty");
            }
        }
        self.entries[i] = Entry::EMPTY;
        Ok(())
    }
    pub fn list(&self, path: &str, mut emit: impl FnMut(&str, bool, usize)) -> Result<(), &'static str> {
        let (bytes, len) = self.resolve(if path.is_empty() { "." } else { path })?;
        let name = core::str::from_utf8(&bytes[..len]).unwrap();
        if !self.directory(name) { return Err("Directory not found"); }
        for entry in &self.entries {
            if entry.path_len > 0 && Self::parent(entry.name()) == name {
                emit(entry.name().rsplit('/').next().unwrap(), entry.directory, entry.len);
            }
        }
        Ok(())
    }
    pub fn usage(&self) -> (usize, usize) {
        (self.entries.iter().filter(|e| e.path_len > 0).count(), self.entries.iter().map(|e| e.len).sum())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test_case]
    fn paths_and_file_lifecycle() {
        let mut fs = FileSystem::new();
        fs.create("docs", true).unwrap();
        fs.cd("docs").unwrap();
        fs.write("note.txt", "hello", false).unwrap();
        fs.write("./note.txt", " world", true).unwrap();
        assert_eq!(fs.read("/docs/note.txt"), Ok("hello world"));
        assert!(fs.remove("/docs", true).is_err());
        fs.cd("..").unwrap();
        assert!(fs.remove("docs", true).is_err());
        fs.remove("docs/note.txt", false).unwrap();
        fs.remove("docs", true).unwrap();
        assert_eq!(fs.usage(), (0, 0));
    }
    #[test_case]
    fn limits_preserve_existing_data() {
        let mut fs = FileSystem::new();
        fs.write("note", "safe", false).unwrap();
        let large = [b'x'; MAX_FILE_SIZE];
        assert!(fs.write("note", core::str::from_utf8(&large).unwrap(), true).is_err());
        assert_eq!(fs.read("note"), Ok("safe"));
        assert!(fs.create("missing/file", false).is_err());
        assert!(fs.create("bad name", false).is_err());
        for i in 1..MAX_ENTRIES {
            let name = [b'f', b'a' + i as u8];
            fs.create(core::str::from_utf8(&name).unwrap(), false).unwrap();
        }
        assert!(fs.create("extra", false).is_err());
        fs.write("note", "updated", false).unwrap();
        assert_eq!(fs.read("note"), Ok("updated"));
    }
}

impl FileSystem {
    // снимок файлов
    pub fn save(&self) -> Result<(), &'static str> {
        use crate::disk;
        let mut header = [0; 512];
        disk::read(0, &mut header)?;
        if &header[..8] != disk::MAGIC { return Err("Unrecognized storage disk"); }
        if header[8] > 2 { return Err("Invalid storage header"); }
        let slot = if header[8] == 1 { 2 } else { 1 };
        let base = 1 + (slot - 1) * 72;
        for (index, entry) in self.entries.iter().enumerate() {
            let at = base + index as u8 * 3;
            let mut meta = [0; 512];
            meta[0] = entry.path_len as u8;
            meta[1] = u8::from(entry.directory);
            meta[2..4].copy_from_slice(&(entry.len as u16).to_le_bytes());
            meta[4..4 + MAX_PATH].copy_from_slice(&entry.path);
            disk::write(at, &meta)?;
            disk::write(at + 1, entry.data[..512].try_into().unwrap())?;
            disk::write(at + 2, entry.data[512..].try_into().unwrap())?;
        }
        disk::flush()?;
        header[8] = slot;
        disk::write(0, &header)?;
        disk::flush()
    }

    pub fn load(&mut self) -> Result<bool, &'static str> {
        use crate::disk;
        let mut sector = [0; 512];
        disk::read(0, &mut sector)?;
        if &sector[..8] != disk::MAGIC { return Err("Unrecognized storage disk"); }
        let base = match sector[8] {
            0 => return Ok(false),
            1 => 1,
            2 => 73,
            _ => return Err("Invalid storage header"),
        };
        let mut next = Self::new();
        for index in 0..MAX_ENTRIES {
            let at = base + index as u8 * 3;
            disk::read(at, &mut sector)?;
            let path_len = sector[0] as usize;
            if path_len == 0 { continue; }
            let len = u16::from_le_bytes([sector[2], sector[3]]) as usize;
            let directory = sector[1] == 1;
            if path_len > MAX_PATH || len > MAX_FILE_SIZE || sector[1] > 1 || (directory && len != 0) {
                return Err("Invalid file metadata");
            }
            let path = core::str::from_utf8(&sector[4..4 + path_len]).map_err(|_| "Invalid saved path")?;
            let (normalized, size) = next.resolve(path)?;
            if size != path_len || &normalized[..size] != path.as_bytes() || path == "/" || next.find(path).is_some() {
                return Err("Invalid saved path");
            }
            let entry = &mut next.entries[index];
            entry.path = normalized;
            entry.path_len = size;
            entry.len = len;
            entry.directory = directory;
            disk::read(at + 1, (&mut entry.data[..512]).try_into().unwrap())?;
            disk::read(at + 2, (&mut entry.data[512..]).try_into().unwrap())?;
            core::str::from_utf8(&entry.data[..len]).map_err(|_| "Invalid saved text")?;
        }
        for entry in next.entries.iter().filter(|entry| entry.path_len != 0) {
            if !next.directory(Self::parent(entry.name())) { return Err("Invalid saved directory"); }
        }
        *self = next;
        Ok(true)
    }
}
