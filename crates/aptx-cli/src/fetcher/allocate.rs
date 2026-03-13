use std::fs::File;
use std::io;
use std::os::unix::io::AsRawFd;

/// Pre-allocate disk space for a file using `fallocate`, falling back to
/// `ftruncate` on filesystems that don't support `fallocate` (e.g. ZFS, NFS).
pub fn preallocate(file: &File, size: u64) -> io::Result<()> {
    if size == 0 {
        return Ok(());
    }

    let fd = file.as_raw_fd();

    let size_off = libc::off_t::try_from(size)
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "size exceeds off_t range"))?;

    // Try fallocate first (ext4, btrfs, xfs)
    let ret = unsafe { libc::fallocate(fd, 0, 0, size_off) };

    if ret == 0 {
        return Ok(());
    }

    let err = io::Error::last_os_error();
    match err.raw_os_error() {
        // EOPNOTSUPP or ENOSYS — filesystem doesn't support fallocate
        Some(libc::EOPNOTSUPP | libc::ENOSYS) => {
            file.set_len(size)?;
            Ok(())
        }
        // Any other error — propagate
        _ => Err(err),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_preallocate_creates_file_of_correct_size() {
        let dir = std::env::temp_dir().join("aptx-fetch-test-alloc");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("test_alloc.bin");

        let file = File::create(&path).unwrap();
        preallocate(&file, 4096).unwrap();
        drop(file);

        let meta = std::fs::metadata(&path).unwrap();
        assert_eq!(meta.len(), 4096);

        std::fs::remove_file(&path).unwrap();
        let _ = std::fs::remove_dir(&dir);
    }

    #[test]
    fn test_preallocate_zero_size() {
        let dir = std::env::temp_dir().join("aptx-fetch-test-alloc0");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("test_alloc0.bin");

        let file = File::create(&path).unwrap();
        preallocate(&file, 0).unwrap();
        drop(file);

        let meta = std::fs::metadata(&path).unwrap();
        assert_eq!(meta.len(), 0);

        std::fs::remove_file(&path).unwrap();
        let _ = std::fs::remove_dir(&dir);
    }
}
