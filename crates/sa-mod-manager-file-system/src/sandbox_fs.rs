//! `std::fs`-shaped read access for sandboxed WebAssembly guests.
//!
//! Native builds re-export `std::fs`; WebAssembly builds read contained files
//! and directory entries through the plugin host's read-only imports.

#[cfg(not(target_arch = "wasm32"))]
mod native
{
    use std::path::Path;

    pub use std::fs::{
        DirEntry, File, FileType, Metadata, OpenOptions, ReadDir, canonicalize, create_dir_all,
        metadata, read, read_dir, read_to_string, remove_dir_all, remove_file, rename, write,
    };

    pub fn configure_root(_root: &Path)
    {
    }

    pub fn exists(path: &Path) -> bool
    {
        return metadata(path).is_ok();
    }

    pub fn is_file(path: &Path) -> bool
    {
        return metadata(path).map(|entry| entry.is_file()).unwrap_or(false);
    }

    pub fn is_dir(path: &Path) -> bool
    {
        return metadata(path).map(|entry| entry.is_dir()).unwrap_or(false);
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub use native::*;

#[cfg(target_arch = "wasm32")]
mod wasm
{
    use std::cell::RefCell;
    use std::ffi::OsString;
    use std::io::{self, Read, Seek, SeekFrom};
    use std::path::{Path, PathBuf};
    use std::time::{Duration, SystemTime, UNIX_EPOCH};

    const READ_FILE_BUFFER_TOO_SMALL: i32 = -4;

    #[link(wasm_import_module = "host")]
    unsafe extern "C"
    {
        fn read_file(
            path_ptr: *const u8,
            path_len: i32,
            out_ptr: *mut u8,
            out_cap: i32,
        ) -> i32;
        fn file_size(path_ptr: *const u8, path_len: i32) -> i64;
        fn read_file_range(
            path_ptr: *const u8,
            path_len: i32,
            offset: i64,
            out_ptr: *mut u8,
            out_cap: i32,
        ) -> i32;
        fn list_directory(
            path_ptr: *const u8,
            path_len: i32,
            out_ptr: *mut u8,
            out_cap: i32,
        ) -> i32;
    }

    thread_local! {
        static ROOT: RefCell<Option<String>> = const { RefCell::new(None) };
    }

    /// Set the host install root paths are resolved against.
    pub fn configure_root(root: &Path)
    {
        let text = root
            .to_string_lossy()
            .replace('\\', "/")
            .trim_end_matches('/')
            .to_string();
        ROOT.with(|slot| {
            *slot.borrow_mut() = Some(text);
        });
    }

    fn io_error(message: impl Into<String>) -> io::Error
    {
        return io::Error::new(io::ErrorKind::NotFound, message.into());
    }

    fn relative(path: &Path) -> io::Result<String>
    {
        let text = path.to_string_lossy().replace('\\', "/");
        let root = ROOT.with(|slot| {
            return slot.borrow().clone();
        });
        let Some(root) = root else
        {
            return Err(io_error("sandbox filesystem root is not configured"));
        };
        if root == "."
        {
            let cleaned = text.trim_start_matches("./").trim_start_matches('/');
            return Ok(if cleaned.is_empty() || cleaned == "." { ".".to_string() } else { cleaned.to_string() });
        }
        if text == root
        {
            return Ok(".".to_string());
        }
        if let Some(rest) = text.strip_prefix(&root)
        {
            let rest = rest.trim_start_matches('/');
            return Ok(if rest.is_empty() { ".".to_string() } else { rest.to_string() });
        }
        if !text.contains(':') && !text.starts_with('/')
        {
            return Ok(if text.is_empty() { ".".to_string() } else { text });
        }
        return Err(io_error(format!("path `{text}` is outside the sandbox root")));
    }

    fn call_size(relative: &str) -> i64
    {
        let bytes = relative.as_bytes();
        let Ok(length) = i32::try_from(bytes.len()) else
        {
            return -2;
        };
        // SAFETY: the pointer and length describe a live Rust byte slice.
        let result = unsafe { file_size(bytes.as_ptr(), length) };
        if result < 0 && result >= i64::from(i32::MIN) && result <= -1
        {
            return result;
        }
        return result;
    }

    pub fn read(path: &Path) -> io::Result<Vec<u8>>
    {
        let relative = relative(path)?;
        let size = call_size(&relative);
        if size < 0
        {
            return Err(io_error(format!("cannot stat {}", path.display())));
        }
        let length = usize::try_from(size).map_err(|_| io_error("file is too large"))?;
        let mut buffer = vec![0u8; length];
        let path_bytes = relative.as_bytes();
        let path_len = i32::try_from(path_bytes.len()).map_err(|_| io_error("path is too long"))?;
        let out_cap = i32::try_from(length).map_err(|_| io_error("file is too large"))?;
        // SAFETY: the path slice and output buffer live across the call.
        let written = unsafe {
            read_file(
                path_bytes.as_ptr(),
                path_len,
                buffer.as_mut_ptr(),
                out_cap,
            )
        };
        if written < 0
        {
            return Err(io_error(format!("cannot read {}", path.display())));
        }
        let written = usize::try_from(written).map_err(|_| io_error("invalid read length"))?;
        buffer.truncate(written.min(buffer.len()));
        return Ok(buffer);
    }

    pub fn read_to_string(path: &Path) -> io::Result<String>
    {
        let bytes = read(path)?;
        return String::from_utf8(bytes)
            .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error));
    }

    pub fn exists(path: &Path) -> bool
    {
        return metadata(path).is_ok();
    }

    pub fn is_file(path: &Path) -> bool
    {
        return metadata(path).map(|entry| entry.is_file()).unwrap_or(false);
    }

    pub fn is_dir(path: &Path) -> bool
    {
        return metadata(path).map(|entry| entry.is_dir()).unwrap_or(false);
    }

    #[derive(Clone, Copy, Debug)]
    pub struct FileType
    {
        dir: bool,
    }

    impl FileType
    {
        pub fn is_dir(&self) -> bool
        {
            return self.dir;
        }

        pub fn is_file(&self) -> bool
        {
            return !self.dir;
        }
    }

    #[derive(Clone, Debug)]
    pub struct Metadata
    {
        len: u64,
        dir: bool,
        modified_unix: u64,
    }

    impl Metadata
    {
        pub fn len(&self) -> u64
        {
            return self.len;
        }

        pub fn is_empty(&self) -> bool
        {
            return self.len == 0;
        }

        pub fn is_dir(&self) -> bool
        {
            return self.dir;
        }

        pub fn is_file(&self) -> bool
        {
            return !self.dir;
        }

        pub fn modified(&self) -> io::Result<SystemTime>
        {
            let mut time = UNIX_EPOCH;
            if self.modified_unix > 0
            {
                time = time
                    .checked_add(Duration::from_secs(self.modified_unix))
                    .unwrap_or(UNIX_EPOCH);
            }
            return Ok(time);
        }
    }

    #[derive(Clone, Debug)]
    pub struct DirEntry
    {
        path: PathBuf,
        name: OsString,
        dir: bool,
        len: u64,
        modified_unix: u64,
    }

    impl DirEntry
    {
        pub fn path(&self) -> PathBuf
        {
            return self.path.clone();
        }

        pub fn file_name(&self) -> OsString
        {
            return self.name.clone();
        }

        pub fn file_type(&self) -> io::Result<FileType>
        {
            return Ok(FileType { dir: self.dir });
        }

        pub fn metadata(&self) -> io::Result<Metadata>
        {
            return Ok(Metadata {
                len: self.len,
                dir: self.dir,
                modified_unix: self.modified_unix,
            });
        }
    }

    pub struct ReadDir
    {
        entries: std::vec::IntoIter<io::Result<DirEntry>>,
    }

    impl Iterator for ReadDir
    {
        type Item = io::Result<DirEntry>;

        fn next(&mut self) -> Option<Self::Item>
        {
            return self.entries.next();
        }
    }

    fn list_entries(path: &Path, relative: &str) -> io::Result<Vec<DirEntry>>
    {
        let path_bytes = relative.as_bytes();
        let path_len = i32::try_from(path_bytes.len()).map_err(|_| io_error("path is too long"))?;
        let mut capacity = 4096usize;
        // unbounded-loop: allow: buffer grows and caps at the sandbox's 64 MiB memory limit
        loop
        {
            if capacity > 64 * 1024 * 1024
            {
                return Err(io_error("directory listing is too large"));
            }
            let mut buffer = vec![0u8; capacity];
            let out_cap = i32::try_from(capacity).map_err(|_| io_error("listing is too large"))?;
            // SAFETY: the path slice and output buffer live across the call.
            let written = unsafe {
                list_directory(
                    path_bytes.as_ptr(),
                    path_len,
                    buffer.as_mut_ptr(),
                    out_cap,
                )
            };
            if written >= 0
            {
                let written = usize::try_from(written)
                    .map_err(|_| io_error("invalid listing length"))?;
                if written > buffer.len()
                {
                    return Err(io_error("listing exceeded its buffer"));
                }
                buffer.truncate(written);
                let parsed: serde_json::Value = serde_json::from_slice(&buffer)
                    .map_err(|_| io_error("invalid directory listing"))?;
                let mut entries = Vec::new();
                for item in parsed.as_array().into_iter().flatten()
                {
                    let Some(name) = item.get("name").and_then(serde_json::Value::as_str) else
                    {
                        continue;
                    };
                    let dir = item.get("dir").and_then(serde_json::Value::as_bool).unwrap_or(false);
                    let len = item.get("len").and_then(serde_json::Value::as_u64).unwrap_or(0);
                    let modified_unix = item
                        .get("modified_unix")
                        .and_then(serde_json::Value::as_u64)
                        .unwrap_or(0);
                    entries.push(DirEntry {
                        path: path.join(name),
                        name: OsString::from(name),
                        dir,
                        len,
                        modified_unix,
                    });
                }
                return Ok(entries);
            }
            if written == READ_FILE_BUFFER_TOO_SMALL
            {
                capacity = capacity.saturating_mul(2);
                continue;
            }
            return Err(io_error(format!("cannot list {}", path.display())));
        }
    }

    pub fn read_dir(path: &Path) -> io::Result<ReadDir>
    {
        let relative_path = relative(path)?;
        let entries = list_entries(path, &relative_path)?;
        return Ok(ReadDir {
            entries: entries.into_iter().map(Ok).collect::<Vec<_>>().into_iter(),
        });
    }

    pub fn metadata(path: &Path) -> io::Result<Metadata>
    {
        let relative_path = relative(path)?;
        if relative_path == "."
        {
            return Ok(Metadata {
                len: 0,
                dir: true,
                modified_unix: 0,
            });
        }
        let (parent_relative, name) = match relative_path.rsplit_once('/')
        {
            Some((parent, name)) => (parent, name),
            None => (".", relative_path.as_str()),
        };
        let parent_path = path
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."))
            .to_path_buf();
        let entries = list_entries(&parent_path, parent_relative)?;
        for entry in entries
        {
            if entry.name.to_string_lossy().eq_ignore_ascii_case(name)
            {
                return entry.metadata();
            }
        }
        return Err(io_error(format!("path `{}` was not found", path.display())));
    }

    pub struct File
    {
        relative: String,
        len: u64,
        position: u64,
    }

    impl File
    {
        pub fn open(path: &Path) -> io::Result<Self>
        {
            let relative = relative(path)?;
            let size = call_size(&relative);
            if size < 0
            {
                return Err(io_error(format!("cannot open {}", path.display())));
            }
            return Ok(Self {
                relative,
                len: size as u64,
                position: 0,
            });
        }

        pub fn metadata(&self) -> io::Result<Metadata>
        {
            return Ok(Metadata {
                len: self.len,
                dir: false,
                modified_unix: 0,
            });
        }
    }

    impl Read for File
    {
        fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize>
        {
            if self.position >= self.len || buffer.is_empty()
            {
                return Ok(0);
            }
            let remaining = self.len.saturating_sub(self.position);
            let wanted = usize::try_from(remaining.min(buffer.len() as u64))
                .map_err(|_| io_error("read size overflow"))?;
            let path_bytes = self.relative.as_bytes();
            let path_len = i32::try_from(path_bytes.len()).map_err(|_| io_error("path is too long"))?;
            let offset = i64::try_from(self.position).map_err(|_| io_error("offset is too large"))?;
            let out_cap = i32::try_from(wanted).map_err(|_| io_error("read is too large"))?;
            // SAFETY: the path slice and output buffer live across the call.
            let read = unsafe {
                read_file_range(
                    path_bytes.as_ptr(),
                    path_len,
                    offset,
                    buffer.as_mut_ptr(),
                    out_cap,
                )
            };
            if read < 0
            {
                return Err(io_error("cannot read file range"));
            }
            let read = usize::try_from(read).map_err(|_| io_error("invalid read length"))?;
            let read = read.min(wanted);
            self.position = self.position.saturating_add(read as u64);
            return Ok(read);
        }
    }

    impl Seek for File
    {
        fn seek(&mut self, position: SeekFrom) -> io::Result<u64>
        {
            let next = match position
            {
                SeekFrom::Start(offset) => offset,
                SeekFrom::Current(delta) => self.position.checked_add_signed(delta).ok_or_else(|| io_error("seek overflow"))?,
                SeekFrom::End(delta) => self.len.checked_add_signed(delta).ok_or_else(|| io_error("seek overflow"))?,
            };
            self.position = next;
            return Ok(next);
        }
    }
}

#[cfg(target_arch = "wasm32")]
pub use wasm::*;
