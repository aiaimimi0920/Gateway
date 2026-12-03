//! Launch-time retention. Never let a housekeeping failure prevent sidecar startup.
use std::{fs, path::Path};

pub(crate) fn rotate(directory: &Path, active: &Path) {
    let Ok(entries) = fs::read_dir(directory) else {
        return;
    };
    let mut candidates = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        let Some(name) = path.file_name().and_then(|s| s.to_str()) else {
            continue;
        };
        if path == active || !name.starts_with("gateway-v2-") || !name.ends_with(".log") {
            continue;
        }
        let Ok(meta) = fs::symlink_metadata(&path) else {
            continue;
        };
        if !meta.is_file() {
            continue;
        }
        #[cfg(windows)]
        if std::os::windows::fs::MetadataExt::file_attributes(&meta) & 0x400 != 0 {
            continue;
        }
        if let Ok(time) = meta.modified() {
            candidates.push((time, path, meta.len()));
        }
    }
    candidates.sort_unstable_by(|a, b| b.cmp(a));
    let mut bytes = 0u64;
    for (index, (_, path, size)) in candidates.into_iter().enumerate() {
        if index >= 19 || bytes.saturating_add(size) > 100 * 1024 * 1024 {
            discard_inactive(&path);
        } else {
            bytes += size;
        }
    }
}

#[cfg(windows)]
fn discard_inactive(path: &Path) {
    use std::os::windows::fs::OpenOptionsExt;
    // DELETE + exclusive sharing + DELETE_ON_CLOSE: test exclusivity and unlink the
    // same handle, rather than closing a probe and racing a new reader/writer.
    let _ = fs::OpenOptions::new()
        .access_mode(0x10000)
        .share_mode(0)
        .custom_flags(0x04000000 | 0x00200000)
        .open(path);
}

#[cfg(unix)]
fn discard_inactive(path: &Path) {
    if let Ok(file) = fs::File::open(path) {
        if file.try_lock().is_ok() {
            let _ = fs::remove_file(path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preserves_active_locked_and_foreign_files_and_bounds_count_and_bytes() {
        let root = std::env::temp_dir().join(format!(
            "log-rotation-{}-{:?}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&root).unwrap();
        let active = root.join("gateway-v2-active.log");
        let foreign = root.join("operator.log");
        let busy = root.join("gateway-v2-busy.log");
        let handle = fs::File::create(&busy).unwrap();
        handle.set_len(101 << 20).unwrap();
        handle.try_lock().unwrap();
        fs::write(&active, []).unwrap();
        fs::write(&foreign, []).unwrap();
        for i in 0..30 {
            fs::write(root.join(format!("gateway-v2-{i:02}.log")), []).unwrap();
        }
        rotate(&root, &active);
        assert!(active.exists() && busy.exists() && foreign.exists());
        assert!(fs::read_dir(&root).unwrap().count() <= 22);
        drop(handle);
        rotate(&root, &active);
        assert!(!busy.exists());
        fs::remove_dir_all(root).unwrap();
    }
}
