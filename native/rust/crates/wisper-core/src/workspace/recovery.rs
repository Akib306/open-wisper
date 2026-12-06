use super::*;
use std::ffi::CStr;
use std::os::unix::fs::FileExt;
use std::time::{Duration, SystemTime};

pub(super) const OWNER: &CStr = c".owner";

/// Counts only entries in the supplied private sessions root. Retained entries
/// include fresh, active, legacy and unrecognized files; their contents are unread.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct RecoveryReport {
    pub removed: usize,
    pub retained: usize,
}

pub(super) fn denied() -> io::Error {
    io::Error::new(
        io::ErrorKind::PermissionDenied,
        "workspace ownership could not be established",
    )
}

pub(super) fn owned_directory(metadata: &fs::Metadata) -> bool {
    metadata.is_dir()
        && metadata.uid() == unsafe { libc::geteuid() }
        && metadata.mode() & 0o7777 == 0o700
}

pub(super) fn open_root(root: &Path) -> io::Result<File> {
    let before = fs::symlink_metadata(root)?;
    if !owned_directory(&before) {
        return Err(denied());
    }
    let file = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_DIRECTORY | libc::O_NOFOLLOW | libc::O_CLOEXEC)
        .open(root)?;
    let after = file.metadata()?;
    if !owned_directory(&after) || (before.dev(), before.ino()) != (after.dev(), after.ino()) {
        return Err(denied());
    }
    Ok(file)
}

pub(super) fn open_at(directory: &File, name: &CStr, flags: i32, mode: u32) -> io::Result<File> {
    let fd = unsafe {
        libc::openat(
            directory.as_raw_fd(),
            name.as_ptr(),
            flags | libc::O_NOFOLLOW | libc::O_CLOEXEC | libc::O_NONBLOCK,
            mode,
        )
    };
    if fd < 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(unsafe { File::from_raw_fd(fd) })
    }
}

pub(super) fn stat_at(directory: &File, name: &CStr) -> io::Result<libc::stat> {
    let mut value = std::mem::MaybeUninit::uninit();
    if unsafe {
        libc::fstatat(
            directory.as_raw_fd(),
            name.as_ptr(),
            value.as_mut_ptr(),
            libc::AT_SYMLINK_NOFOLLOW,
        )
    } != 0
    {
        return Err(io::Error::last_os_error());
    }
    Ok(unsafe { value.assume_init() })
}

pub(super) fn owned_file(value: &libc::stat) -> bool {
    value.st_mode & libc::S_IFMT == libc::S_IFREG
        && value.st_mode & 0o7777 == 0o600
        && value.st_uid == unsafe { libc::geteuid() }
        && value.st_nlink == 1
}

pub(super) fn identity(value: &libc::stat) -> (u64, u64) {
    (value.st_dev as u64, value.st_ino)
}

pub(super) fn entries(directory: &File, limit: usize) -> io::Result<Vec<CString>> {
    let scan = open_at(directory, c".", libc::O_RDONLY | libc::O_DIRECTORY, 0)?;
    use std::os::fd::IntoRawFd;
    let fd = scan.into_raw_fd();
    let stream = unsafe { libc::fdopendir(fd) };
    if stream.is_null() {
        unsafe {
            libc::close(fd);
        }
        return Err(io::Error::last_os_error());
    }
    struct Stream(*mut libc::DIR);
    impl Drop for Stream {
        fn drop(&mut self) {
            unsafe {
                libc::closedir(self.0);
            }
        }
    }
    let stream = Stream(stream);
    let mut names = Vec::new();
    loop {
        #[cfg(target_os = "macos")]
        unsafe {
            *libc::__error() = 0;
        }
        #[cfg(target_os = "linux")]
        unsafe {
            *libc::__errno_location() = 0;
        }
        let entry = unsafe { libc::readdir(stream.0) };
        if entry.is_null() {
            let error = io::Error::last_os_error();
            return if error.raw_os_error() == Some(0) {
                Ok(names)
            } else {
                Err(error)
            };
        }
        let name = unsafe { CStr::from_ptr((*entry).d_name.as_ptr()) };
        if name == c"." || name == c".." {
            continue;
        }
        if names.len() >= limit {
            return Err(io::Error::other("workspace entry bound exceeded"));
        }
        names.push(name.to_owned());
    }
}

pub(super) fn marker(name: &CStr) -> Vec<u8> {
    [
        b"open-wisper-rust-session-v1\n".as_slice(),
        name.to_bytes(),
        b"\n",
    ]
    .concat()
}

fn valid_name(name: &CStr) -> bool {
    let bytes = name.to_bytes();
    bytes.len() == 40
        && bytes.starts_with(b"session-")
        && bytes[8..]
            .iter()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(byte))
}

pub(super) fn check_directory(root: &File, name: &CStr, directory: &File) -> io::Result<()> {
    let opened = directory.metadata()?;
    let named = stat_at(root, name)?;
    if !owned_directory(&opened)
        || named.st_mode & libc::S_IFMT != libc::S_IFDIR
        || identity(&named) != (opened.dev(), opened.ino())
    {
        return Err(denied());
    }
    Ok(())
}

pub(super) fn check_marker(directory: &File, name: &CStr, owner: &File) -> io::Result<()> {
    let info = owner.metadata()?;
    let named = stat_at(directory, OWNER)?;
    let expected = marker(name);
    if !valid_name(name)
        || !owned_file(&named)
        || identity(&named) != (info.dev(), info.ino())
        || info.len() != expected.len() as u64
    {
        return Err(denied());
    }
    let mut actual = vec![0u8; expected.len()];
    if owner.read_at(&mut actual, 0)? != expected.len() || actual != expected {
        return Err(denied());
    }
    Ok(())
}

pub(super) fn validated_children(directory: &File) -> io::Result<Option<(u64, u64)>> {
    let children = entries(directory, 2)?;
    if !children.iter().any(|name| name.as_c_str() == OWNER) {
        return Err(denied());
    }
    let mut audio = None;
    for name in children {
        if name.as_c_str() != OWNER && name.as_c_str() != c"audio.wav" {
            return Err(denied());
        }
        let info = stat_at(directory, &name)?;
        if !owned_file(&info) {
            return Err(denied());
        }
        if name.as_c_str() == c"audio.wav" {
            audio = Some(identity(&info));
        }
    }
    Ok(audio)
}

pub(super) fn unlink(directory: &File, name: &CStr, flags: i32) -> io::Result<()> {
    if unsafe { libc::unlinkat(directory.as_raw_fd(), name.as_ptr(), flags) } == 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

pub(super) fn recover(root: &Path, minimum_age: Duration) -> io::Result<RecoveryReport> {
    let root = open_root(root)?;
    // Enumerate before any mutation: an oversized root is refused as a whole.
    let names = entries(&root, 4096)?;
    let now = SystemTime::now();
    let mut report = RecoveryReport::default();
    for name in names {
        let remove = || -> io::Result<()> {
            if !valid_name(&name) {
                return Err(denied());
            }
            let directory = open_at(&root, &name, libc::O_RDONLY | libc::O_DIRECTORY, 0)?;
            check_directory(&root, &name, &directory)?;
            let age = now
                .duration_since(directory.metadata()?.modified()?)
                .map_err(|_| denied())?;
            if age < minimum_age {
                return Err(denied());
            }
            let owner = open_at(&directory, OWNER, libc::O_RDWR, 0)?;
            if unsafe { libc::flock(owner.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0 {
                return Err(denied());
            }
            check_marker(&directory, &name, &owner)?;
            let audio = validated_children(&directory)?;
            check_directory(&root, &name, &directory)?;
            check_marker(&directory, &name, &owner)?;
            if let Some(audio) = audio {
                let current = stat_at(&directory, c"audio.wav")?;
                if !owned_file(&current) || identity(&current) != audio {
                    return Err(denied());
                }
                unlink(&directory, c"audio.wav", 0)?;
            }
            unlink(&directory, OWNER, 0)?;
            unlink(&root, &name, libc::AT_REMOVEDIR)
        };
        if remove().is_ok() {
            report.removed += 1;
        } else {
            report.retained += 1;
        }
    }
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::{symlink, DirBuilderExt, PermissionsExt};
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTER: AtomicU64 = AtomicU64::new(0);
    struct Root(PathBuf);
    impl Root {
        fn new() -> Self {
            let path = std::env::temp_dir().join(format!(
                "wisper-recovery-test-{}-{}",
                std::process::id(),
                COUNTER.fetch_add(1, Ordering::Relaxed)
            ));
            fs::DirBuilder::new().mode(0o700).create(&path).unwrap();
            Self(path)
        }
    }
    impl Drop for Root {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn abandoned(root: &Root) -> PathBuf {
        let mut workspace = SessionWorkspace::create(&root.0).unwrap();
        workspace.write_pcm16(&[0, 1, -1]).unwrap();
        let path = workspace.directory().to_owned();
        // Model abrupt termination: close every descriptor without normal cleanup.
        workspace.cleaned = true;
        drop(workspace);
        path
    }

    #[test]
    fn recovers_only_stale_unlocked_owned_workspaces() {
        let root = Root::new();
        let mut active = SessionWorkspace::create(&root.0).unwrap();
        active.write_pcm16(&[1]).unwrap();
        let old = abandoned(&root);
        let report = SessionWorkspace::recover_stale(&root.0, Duration::ZERO).unwrap();
        assert_eq!(
            report,
            RecoveryReport {
                removed: 1,
                retained: 1
            }
        );
        assert!(!old.exists());
        assert!(active.audio_path().exists());
        active.cleanup().unwrap();
        active.cleanup().unwrap();
        assert_eq!(
            SessionWorkspace::recover_stale(&root.0, Duration::ZERO).unwrap(),
            RecoveryReport::default()
        );
    }

    #[test]
    fn retains_fresh_legacy_and_unknown_entries() {
        let root = Root::new();
        let fresh = abandoned(&root);
        let legacy = root.0.join("session-1234-0");
        fs::create_dir(&legacy).unwrap();
        fs::write(legacy.join("audio.wav"), b"legacy").unwrap();
        fs::write(root.0.join("unrelated"), b"keep").unwrap();
        let report = SessionWorkspace::recover_stale(&root.0, Duration::from_secs(86_400)).unwrap();
        assert_eq!(
            report,
            RecoveryReport {
                removed: 0,
                retained: 3
            }
        );
        assert!(fresh.join("audio.wav").exists());
        assert_eq!(fs::read(legacy.join("audio.wav")).unwrap(), b"legacy");
        assert_eq!(fs::read(root.0.join("unrelated")).unwrap(), b"keep");
    }

    #[test]
    fn rejects_tampering_before_deleting_any_child() {
        for case in 0..6 {
            let root = Root::new();
            let directory = abandoned(&root);
            let audio = directory.join("audio.wav");
            match case {
                0 => {
                    fs::write(directory.join("extra"), b"keep").unwrap();
                }
                1 => {
                    fs::write(directory.join(".owner"), b"not our marker").unwrap();
                }
                2 => {
                    fs::set_permissions(&audio, fs::Permissions::from_mode(0o644)).unwrap();
                }
                3 => {
                    fs::hard_link(&audio, root.0.join("outside-link")).unwrap();
                }
                4 => {
                    fs::remove_file(&audio).unwrap();
                    symlink(".owner", &audio).unwrap();
                }
                _ => {
                    fs::set_permissions(&directory, fs::Permissions::from_mode(0o755)).unwrap();
                }
            }
            let marker_before = fs::read(directory.join(".owner")).unwrap();
            let report = SessionWorkspace::recover_stale(&root.0, Duration::ZERO).unwrap();
            assert_eq!(report.removed, 0, "tamper case {case}");
            assert_eq!(fs::read(directory.join(".owner")).unwrap(), marker_before);
            assert!(fs::symlink_metadata(&audio).is_ok());
        }
    }

    #[test]
    fn rejects_symlinked_roots_and_marker_replacements() {
        let root = Root::new();
        let directory = abandoned(&root);
        let marker = directory.join(".owner");
        fs::rename(&marker, root.0.join("original-marker")).unwrap();
        symlink(root.0.join("original-marker"), &marker).unwrap();
        symlink(&root.0, root.0.join("root-link")).unwrap();
        assert!(
            SessionWorkspace::recover_stale(&root.0.join("root-link"), Duration::ZERO).is_err()
        );
        assert_eq!(
            SessionWorkspace::recover_stale(&root.0, Duration::ZERO)
                .unwrap()
                .removed,
            0
        );
        assert!(directory.join("audio.wav").exists());
    }

    #[test]
    fn oversized_scan_refuses_without_partial_cleanup() {
        let root = Root::new();
        let directory = abandoned(&root);
        for index in 0..4096 {
            fs::write(root.0.join(format!("unknown-{index}")), []).unwrap();
        }
        assert!(SessionWorkspace::recover_stale(&root.0, Duration::ZERO).is_err());
        assert!(directory.join("audio.wav").exists());
        assert!(directory.join(".owner").exists());
    }
}
