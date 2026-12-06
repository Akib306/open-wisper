use std::ffi::CString;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::os::fd::{AsRawFd, FromRawFd};
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::time::Duration;

mod recovery;
pub use recovery::RecoveryReport;

pub struct SessionWorkspace {
    directory: PathBuf,
    root_fd: File,
    directory_fd: File,
    name: CString,
    device: u64,
    inode: u64,
    audio_identity: Option<(u64, u64)>,
    cleaned: bool,
    owner: File,
}
impl SessionWorkspace {
    pub fn create(root: &Path) -> io::Result<Self> {
        let root_fd = recovery::open_root(root)?;
        let mut random = [0u8; 16];
        if unsafe { libc::getentropy(random.as_mut_ptr().cast(), random.len()) } != 0 {
            return Err(io::Error::last_os_error());
        }
        let identifier: String = random.iter().map(|byte| format!("{byte:02x}")).collect();
        let name = CString::new(format!("session-{identifier}")).expect("hexadecimal name");
        let directory = root.join(name.to_str().expect("ASCII name"));
        if unsafe { libc::mkdirat(root_fd.as_raw_fd(), name.as_ptr(), 0o700) } != 0 {
            return Err(io::Error::last_os_error());
        }
        let directory_fd =
            recovery::open_at(&root_fd, &name, libc::O_RDONLY | libc::O_DIRECTORY, 0)?;
        if unsafe { libc::fchmod(directory_fd.as_raw_fd(), 0o700) } != 0 {
            return Err(io::Error::last_os_error());
        }
        let metadata = directory_fd.metadata()?;
        let mut created_owner = None;
        let result = (|| {
            recovery::check_directory(&root_fd, &name, &directory_fd)?;
            let owner = recovery::open_at(
                &directory_fd,
                recovery::OWNER,
                libc::O_RDWR | libc::O_CREAT | libc::O_EXCL,
                0o600,
            )?;
            created_owner = Some(owner);
            let owner = created_owner.as_mut().expect("created owner");
            if unsafe { libc::fchmod(owner.as_raw_fd(), 0o600) } != 0
                || unsafe { libc::flock(owner.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0
            {
                return Err(io::Error::last_os_error());
            }
            owner.write_all(&recovery::marker(&name))?;
            owner.sync_all()?;
            recovery::check_marker(&directory_fd, &name, owner)
        })();
        if let Err(error) = result {
            // Only the inode just created may be removed on an initialization failure.
            if recovery::check_directory(&root_fd, &name, &directory_fd).is_ok() {
                if let Some(owner) = created_owner {
                    if recovery::stat_at(&directory_fd, recovery::OWNER)
                        .ok()
                        .zip(owner.metadata().ok())
                        .is_some_and(|(named, opened)| {
                            recovery::identity(&named) == (opened.dev(), opened.ino())
                        })
                    {
                        let _ = recovery::unlink(&directory_fd, recovery::OWNER, 0);
                    }
                }
                let _ = recovery::unlink(&root_fd, &name, libc::AT_REMOVEDIR);
            }
            return Err(error);
        }
        Ok(Self {
            directory,
            root_fd,
            directory_fd,
            name,
            device: metadata.dev(),
            inode: metadata.ino(),
            audio_identity: None,
            cleaned: false,
            owner: created_owner.expect("validated ownership marker"),
        })
    }

    /// Removes only stale marked, unlocked workspaces under an owned private root.
    /// The caller must hold the application's instance lock. Unknown and legacy
    /// entries are retained. No audio contents are read; deletion is not erasure.
    pub fn recover_stale(root: &Path, minimum_age: Duration) -> io::Result<RecoveryReport> {
        recovery::recover(root, minimum_age)
    }

    pub fn directory(&self) -> &Path {
        &self.directory
    }
    pub fn audio_path(&self) -> PathBuf {
        self.directory.join("audio.wav")
    }
    pub fn write_pcm16(&mut self, samples: &[i16]) -> io::Result<()> {
        if self.cleaned
            || self.audio_identity.is_some()
            || samples.is_empty()
            || samples.len() > 16000 * 300
        {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "invalid audio"));
        }
        self.check_directory()?;
        let fd = unsafe {
            libc::openat(
                self.directory_fd.as_raw_fd(),
                c"audio.wav".as_ptr(),
                libc::O_WRONLY | libc::O_CREAT | libc::O_EXCL | libc::O_NOFOLLOW | libc::O_CLOEXEC,
                0o600,
            )
        };
        if fd < 0 {
            return Err(io::Error::last_os_error());
        }
        let mut file = unsafe { File::from_raw_fd(fd) };
        let metadata = file.metadata()?;
        self.audio_identity = Some((metadata.dev(), metadata.ino()));
        if unsafe { libc::fchmod(file.as_raw_fd(), 0o600) } != 0 {
            return Err(io::Error::last_os_error());
        }
        let bytes = (samples.len() * 2) as u32;
        file.write_all(b"RIFF")?;
        file.write_all(&(36 + bytes).to_le_bytes())?;
        file.write_all(b"WAVEfmt ")?;
        file.write_all(&16u32.to_le_bytes())?;
        file.write_all(&1u16.to_le_bytes())?;
        file.write_all(&1u16.to_le_bytes())?;
        file.write_all(&16000u32.to_le_bytes())?;
        file.write_all(&32000u32.to_le_bytes())?;
        file.write_all(&2u16.to_le_bytes())?;
        file.write_all(&16u16.to_le_bytes())?;
        file.write_all(b"data")?;
        file.write_all(&bytes.to_le_bytes())?;
        for sample in samples {
            file.write_all(&sample.to_le_bytes())?;
        }
        file.sync_all()
    }
    pub fn cleanup(&mut self) -> io::Result<()> {
        if self.cleaned {
            return Ok(());
        }
        self.check_directory()?;
        recovery::check_marker(&self.directory_fd, &self.name, &self.owner)?;
        let audio = recovery::validated_children(&self.directory_fd)?;
        if audio != self.audio_identity {
            return Err(recovery::denied());
        }
        if let Some(identity) = self.audio_identity {
            let current = recovery::stat_at(&self.directory_fd, c"audio.wav")?;
            if !recovery::owned_file(&current) || recovery::identity(&current) != identity {
                return Err(recovery::denied());
            }
            recovery::unlink(&self.directory_fd, c"audio.wav", 0)?;
            self.audio_identity = None;
        }
        recovery::check_marker(&self.directory_fd, &self.name, &self.owner)?;
        recovery::unlink(&self.directory_fd, recovery::OWNER, 0)?;
        self.check_directory()?;
        recovery::unlink(&self.root_fd, &self.name, libc::AT_REMOVEDIR)?;
        self.cleaned = true;
        Ok(())
    }
    fn check_directory(&self) -> io::Result<()> {
        recovery::check_directory(&self.root_fd, &self.name, &self.directory_fd)?;
        let metadata = self.directory_fd.metadata()?;
        if (metadata.dev(), metadata.ino()) != (self.device, self.inode) {
            return Err(recovery::denied());
        }
        Ok(())
    }
    pub(crate) fn validate_audio(&self) -> io::Result<()> {
        self.check_directory()?;
        let identity = self
            .audio_identity
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "missing audio"))?;
        let metadata = fs::symlink_metadata(self.audio_path())?;
        if !metadata.is_file()
            || (metadata.dev(), metadata.ino()) != identity
            || metadata.mode() & 0o077 != 0
        {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "audio ownership changed",
            ));
        }
        Ok(())
    }
}
impl Drop for SessionWorkspace {
    fn drop(&mut self) {
        let _ = self.cleanup();
    }
}
