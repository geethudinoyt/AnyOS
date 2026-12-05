use std::io::Write;
use std::path::Path;

/// Build a cloud-init NoCloud seed disk: a FAT image with volume label CIDATA
/// containing `user-data` and `meta-data`. cloud-init finds it automatically.
pub fn write_seed(path: &Path, user_data: &str, meta_data: &str) -> anyhow::Result<()> {
    let size: usize = 8 * 1024 * 1024;
    let mut buf = vec![0u8; size];

    {
        let mut cur = std::io::Cursor::new(&mut buf[..]);
        fatfs::format_volume(
            &mut cur,
            fatfs::FormatVolumeOptions::new().volume_label(*b"CIDATA     "),
        )
        .map_err(|e| anyhow::anyhow!("format seed volume: {e}"))?;
    }

    {
        let mut cur = std::io::Cursor::new(&mut buf[..]);
        let fs = fatfs::FileSystem::new(&mut cur, fatfs::FsOptions::new())
            .map_err(|e| anyhow::anyhow!("open seed volume: {e}"))?;
        let root = fs.root_dir();
        for (name, contents) in [("user-data", user_data), ("meta-data", meta_data)] {
            let mut f = root
                .create_file(name)
                .map_err(|e| anyhow::anyhow!("create {name}: {e}"))?;
            f.write_all(contents.as_bytes())?;
            f.flush()?;
        }
    }

    std::fs::write(path, &buf)?;
    Ok(())
}
