// The selector never accepts executable paths from the UI, registry, command line
// or network. A single pinned package is materialised in a fresh user directory.
use crate::catalog::{Package, matches_payload};
use sha2::{Digest, Sha256};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Idle,
    Verifying,
    Running,
    Closed,
    Error(Fault),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fault {
    Corrupt,
    Folder,
    Write,
    Start,
    Child,
    Worker,
}

impl State {
    pub fn busy(self) -> bool {
        matches!(self, Self::Verifying | Self::Running)
    }
    pub fn text(self) -> &'static str {
        match self {
            Self::Idle => "Проверим SHA-256 перед запуском",
            Self::Verifying => "Проверка содержимого…",
            Self::Running => "Мастер открыт в отдельном окне",
            Self::Closed => "Мастер закрыт",
            Self::Error(Fault::Corrupt) => "Файл повреждён. Скачайте заново.",
            Self::Error(Fault::Folder) => "Недоступна локальная папка.",
            Self::Error(Fault::Write) => "Проверьте свободное место.",
            Self::Error(Fault::Start) => "Не удалось открыть мастер.",
            Self::Error(Fault::Child) => "Мастер отменён или завершился с ошибкой.",
            Self::Error(Fault::Worker) => "Сбой задачи. Повторите запуск.",
        }
    }
}

fn rejected() -> io::Error {
    io::Error::other("unexpected filesystem object")
}

#[cfg(windows)]
fn user_root() -> io::Result<PathBuf> {
    use std::{ffi::OsString, os::windows::ffi::OsStringExt, ptr::null_mut};
    use windows_sys::Win32::{
        System::Com::CoTaskMemFree,
        UI::Shell::{FOLDERID_LocalAppData, SHGetKnownFolderPath},
    };
    let mut ptr = null_mut();
    // SHGetKnownFolderPath returns a null-terminated COM-owned buffer.
    let result = unsafe { SHGetKnownFolderPath(&FOLDERID_LocalAppData, 0, null_mut(), &mut ptr) };
    if result < 0 || ptr.is_null() {
        if !ptr.is_null() {
            unsafe { CoTaskMemFree(ptr.cast()) };
        }
        return Err(rejected());
    }
    let path = unsafe {
        let mut len = 0;
        while *ptr.add(len) != 0 {
            len += 1
        }
        let value = OsString::from_wide(std::slice::from_raw_parts(ptr, len));
        CoTaskMemFree(ptr.cast());
        PathBuf::from(value)
    };
    use std::path::{Component, Prefix};
    if !path.is_absolute()
        || !matches!(path.components().next(),Some(Component::Prefix(p)) if matches!(p.kind(),Prefix::Disk(_)))
        || path
            .components()
            .any(|c| matches!(c, Component::CurDir | Component::ParentDir))
    {
        return Err(rejected());
    }
    Ok(path)
}

#[cfg(windows)]
fn lock_dir(dir: &Path) -> io::Result<File> {
    use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
    use windows_sys::Win32::Storage::FileSystem::{
        FILE_ATTRIBUTE_REPARSE_POINT, FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT,
        FILE_READ_ATTRIBUTES, FILE_SHARE_READ, FILE_SHARE_WRITE,
    };
    let f = OpenOptions::new()
        .access_mode(FILE_READ_ATTRIBUTES)
        .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
        .open(dir)?;
    let md = f.metadata()?;
    if !md.is_dir() || md.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
        return Err(rejected());
    }
    Ok(f)
}
#[cfg(not(windows))]
fn lock_dir(dir: &Path) -> io::Result<File> {
    if !dir.symlink_metadata()?.file_type().is_dir() {
        return Err(rejected());
    }
    File::open(dir)
}

fn lock_chain(path: &Path) -> io::Result<Vec<File>> {
    if !path.is_absolute() {
        return Err(rejected());
    }
    let mut dirs = path
        .ancestors()
        .filter(|d| d.parent().is_some())
        .collect::<Vec<_>>();
    dirs.reverse();
    if dirs.is_empty() {
        return Err(rejected());
    }
    dirs.into_iter().map(lock_dir).collect()
}

fn lock_binary(path: &Path) -> io::Result<File> {
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        use windows_sys::Win32::Storage::FileSystem::{
            FILE_FLAG_OPEN_REPARSE_POINT, FILE_SHARE_READ,
        };
        options
            .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
            .share_mode(FILE_SHARE_READ);
    }
    if !path.symlink_metadata()?.file_type().is_file() {
        return Err(rejected());
    }
    let lock = options.open(path)?;
    let meta = lock.metadata()?;
    if !meta.is_file() {
        return Err(rejected());
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        use windows_sys::Win32::Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT;
        if meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            return Err(rejected());
        }
    }
    Ok(lock)
}

fn verify(mut f: File, p: &Package) -> Result<File, Fault> {
    if f.metadata().map_err(|_| Fault::Corrupt)?.len() != p.bytes.len() as u64 {
        return Err(Fault::Corrupt);
    }
    let mut digest = Sha256::new();
    let mut buf = [0u8; 65536];
    loop {
        let got = f.read(&mut buf).map_err(|_| Fault::Corrupt)?;
        if got == 0 {
            break;
        }
        digest.update(&buf[..got]);
    }
    if digest.finalize().as_slice() != p.digest {
        return Err(Fault::Corrupt);
    }
    Ok(f)
}

struct Staged {
    dir: PathBuf,
    path: PathBuf,
    owned_file: bool,
    file: Option<File>,
    dir_lock: Option<File>,
    _root_locks: Vec<File>,
}
impl Drop for Staged {
    fn drop(&mut self) {
        drop(self.file.take());
        if self.owned_file {
            let _ = fs::remove_file(&self.path);
        }
        drop(self.dir_lock.take());
        // Never recurse: don't touch other files even if staging was interrupted.
        let _ = fs::remove_dir(&self.dir);
    }
}
impl Staged {
    fn prepare(root: &Path, p: &Package) -> Result<Self, Fault> {
        if !matches_payload(p.bytes, &p.digest) {
            return Err(Fault::Corrupt);
        }
        let mut random = [0u8; 16];
        getrandom::fill(&mut random).map_err(|_| Fault::Folder)?;
        Self::prepare_new(root, p, random, |_| {})
    }
    fn prepare_new(
        root: &Path,
        p: &Package,
        random: [u8; 16],
        between: impl FnOnce(&Path),
    ) -> Result<Self, Fault> {
        if Path::new(p.filename).file_name() != Some(std::ffi::OsStr::new(p.filename))
            || !p.filename.ends_with("-Setup.exe")
            || !p
                .filename
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'-'))
        {
            return Err(Fault::Corrupt);
        }
        let guards = lock_chain(root).map_err(|_| Fault::Folder)?;
        let dir = root.join(format!(
            "OrbitInstaller-{:032x}",
            u128::from_le_bytes(random)
        ));
        #[cfg(unix)]
        let create = {
            use std::os::unix::fs::DirBuilderExt;
            let mut builder = fs::DirBuilder::new();
            builder.mode(0o700);
            builder
        };
        #[cfg(not(unix))]
        let create = fs::DirBuilder::new();
        create.create(&dir).map_err(|_| Fault::Folder)?;
        let mut item = Self {
            path: dir.join(p.filename),
            dir,
            owned_file: false,
            file: None,
            dir_lock: None,
            _root_locks: guards,
        };
        item.dir_lock = Some(lock_dir(&item.dir).map_err(|_| Fault::Folder)?);
        let mut options = OpenOptions::new();
        options.create_new(true).write(true);
        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt;
            options.share_mode(0);
        }
        let mut file = options.open(&item.path).map_err(|_| Fault::Write)?;
        item.owned_file = true;
        file.write_all(p.bytes)
            .and_then(|_| file.sync_all())
            .map_err(|_| Fault::Write)?;
        drop(file);
        between(&item.path);
        item.file = Some(verify(
            lock_binary(&item.path).map_err(|_| Fault::Corrupt)?,
            p,
        )?);
        Ok(item)
    }
}

#[cfg(windows)]
pub fn run(p: &'static Package, notify: impl Fn(State)) -> Result<(), Fault> {
    let root = user_root().map_err(|_| Fault::Folder)?;
    let stage = Staged::prepare(&root, p)?;
    // No shell, no CLI parameters, no silent or elevated execution.
    // The verified file and its parents remain locked through child exit.
    let mut child = std::process::Command::new(&stage.path)
        .current_dir(&stage.dir)
        .spawn()
        .map_err(|_| Fault::Start)?;
    notify(State::Running);
    let status = child.wait().map_err(|_| Fault::Child)?;
    if !status.success() {
        return Err(Fault::Child);
    }
    drop(stage);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> Package {
        let mut bytes = vec![0u8; 1024];
        bytes[..2].copy_from_slice(b"MZ");
        bytes[60] = 64;
        bytes[64..70].copy_from_slice(b"PE\0\0\x64\x86");
        bytes[88..90].copy_from_slice(&[11, 2]);
        bytes[156] = 2;
        Package {
            id: "test",
            name: "Test",
            version: "0.1.0",
            filename: "Test-0.1.0-Setup.exe",
            digest: Sha256::digest(&bytes).into(),
            bytes: Box::leak(bytes.into_boxed_slice()),
            icon: "app",
            description: "test",
        }
    }
    fn work() -> PathBuf {
        let mut s = [0u8; 16];
        getrandom::fill(&mut s).unwrap();
        let p = std::env::temp_dir().join(format!("os-test-{:032x}", u128::from_le_bytes(s)));
        fs::create_dir(&p).unwrap();
        p
    }
    #[test]
    fn cleanup() {
        let root = work();
        let p = fixture();
        let stage = Staged::prepare(&root, &p).unwrap();
        assert_eq!(fs::read(&stage.path).unwrap(), p.bytes);
        let d = stage.dir.clone();
        drop(stage);
        assert!(!d.exists());
        fs::remove_dir(root).unwrap()
    }
    #[test]
    fn refuse_collision() {
        let root = work();
        let p = fixture();
        let d = root.join("OrbitInstaller-00000000000000000000000000000000");
        fs::create_dir(&d).unwrap();
        fs::write(d.join(p.filename), b"safe").unwrap();
        assert!(matches!(
            Staged::prepare_new(&root, &p, [0; 16], |_| {}),
            Err(Fault::Folder)
        ));
        assert_eq!(fs::read(d.join(p.filename)).unwrap(), b"safe");
        fs::remove_file(d.join(p.filename)).unwrap();
        fs::remove_dir(d).unwrap();
        fs::remove_dir(root).unwrap()
    }
    #[test]
    fn reject_modified_after_write() {
        let root = work();
        let p = fixture();
        for changed in [vec![0u8; 1024], vec![0u8; 12]] {
            assert!(matches!(
                Staged::prepare_new(&root, &p, [1; 16], |path| fs::write(path, changed).unwrap()),
                Err(Fault::Corrupt)
            ));
        }
        fs::remove_dir(root).unwrap()
    }
    #[test]
    fn invalid_digest_before_disk() {
        let root = work();
        let mut p = fixture();
        p.digest[9] ^= 1;
        assert!(matches!(Staged::prepare(&root, &p), Err(Fault::Corrupt)));
        assert_eq!(root.read_dir().unwrap().count(), 0);
        fs::remove_dir(root).unwrap()
    }
    #[test]
    fn path_validation() {
        let mut p = fixture();
        let root = work();
        for name in [
            "../Test-Setup.exe",
            "\\test.exe",
            "C:/Test-Setup.exe",
            "bad.cmd",
            "One:Two-Setup.exe",
        ] {
            p.filename = name;
            assert!(matches!(Staged::prepare(&root, &p), Err(Fault::Corrupt)));
        }
        fs::remove_dir(root).unwrap()
    }
    #[test]
    fn no_recursive_cleanup() {
        let root = work();
        let p = fixture();
        let stage = Staged::prepare(&root, &p).unwrap();
        let d = stage.dir.clone();
        fs::write(d.join("keep.txt"), b"safe").unwrap();
        drop(stage);
        assert_eq!(fs::read(d.join("keep.txt")).unwrap(), b"safe");
        fs::remove_file(d.join("keep.txt")).unwrap();
        fs::remove_dir(d).unwrap();
        fs::remove_dir(root).unwrap()
    }
    #[cfg(unix)]
    #[test]
    fn reject_redirected_ancestor() {
        let root = work();
        let p = fixture();
        let temp = work();
        let link = root.join("junction");
        std::os::unix::fs::symlink(&temp, &link).unwrap();
        assert!(matches!(Staged::prepare(&link, &p), Err(Fault::Folder)));
        assert_eq!(temp.read_dir().unwrap().count(), 0);
        fs::remove_file(link).unwrap();
        fs::remove_dir(root).unwrap();
        fs::remove_dir(temp).unwrap();
    }
}
