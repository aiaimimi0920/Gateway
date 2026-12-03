//! Fixed checkpoint paths are private to the writer. Never recursively unlink archive contents.
use super::{file_io, paths, validation, *};

pub(crate) fn remove_regular(path: &Path) -> Result<(), PersistenceError> {
    paths::reject_existing_links(path)?;
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(PersistenceError::io("unlinking checkpoint artifact", e)),
    }
}

impl RouteConfigPersistence {
    pub(crate) fn remove_settled_backup(&self, leaf: &str) -> Result<(), PersistenceError> {
        let id = leaf
            .strip_prefix(".gateway-console-")
            .and_then(|s| s.strip_suffix("-bak"));
        // Historical constructors accepted arbitrary safe leaves. They are NOT GC capabilities.
        if !id.is_some_and(|s| uuid::Uuid::parse_str(s).is_ok_and(|id| id.to_string() == s)) {
            return Ok(());
        }
        let parent = self.routes_path().parent().expect("absolute routes path");
        let path = parent.join(leaf);
        if path == self.routes_path()
            || !path
                .try_exists()
                .map_err(|e| PersistenceError::io("checking settled backup", e))?
        {
            return Ok(());
        }
        remove_regular(&path)?;
        file_io::sync_directory(parent)
    }

    pub(crate) fn discard_archive(&self, id: &str) -> Result<(), PersistenceError> {
        validation::validate_revision_id(id)?;
        let path = self.revisions_dir().join(id);
        paths::reject_existing_links(&path)?;
        if !path
            .try_exists()
            .map_err(|e| PersistenceError::io("checking retired archive", e))?
        {
            return Ok(());
        }
        for leaf in ["document.json", "metadata.json", "routes.yaml"] {
            remove_regular(&path.join(leaf))?;
        }
        fs::remove_dir(&path)
            .map_err(|e| PersistenceError::io("removing empty retired archive", e))?;
        file_io::sync_directory(&self.revisions_dir())
    }

    pub(crate) fn publish_checkpoint_bytes(
        &self,
        destination: &Path,
        bytes: &[u8],
    ) -> Result<(), PersistenceError> {
        let staging = self.state_root().join("checkpoint-staging.tmp");
        remove_regular(&staging)?;
        file_io::create_new_bytes(&staging, bytes)?;
        self.validate_optional_managed_file(destination)?;
        #[cfg(windows)]
        {
            use windows_sys::Win32::Storage::FileSystem::{
                MoveFileExW, MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH,
            };
            let path = |p| {
                platform::windows_path(p)
                    .map_err(|e| PersistenceError::io("encoding checkpoint path", e))
            };
            let (src, dst) = (path(&staging)?, path(destination)?);
            if unsafe {
                MoveFileExW(
                    src.as_ptr(),
                    dst.as_ptr(),
                    MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
                )
            } == 0
            {
                return Err(PersistenceError::io(
                    "publishing checkpoint",
                    io::Error::last_os_error(),
                ));
            }
        }
        #[cfg(not(windows))]
        fs::rename(staging, destination)
            .map_err(|e| PersistenceError::io("publishing checkpoint", e))?;
        file_io::sync_directory(self.state_root())
    }
}
