//! Reverse lookup for permanent OAuth evidence: rebuild legacy pins once, before retiring archives.
use super::{file_io, paths, validation, *};

impl RouteConfigPersistence {
    pub(crate) fn pin_gc_revision(
        &self,
        guard: &WriterLockGuard,
        revision: &str,
    ) -> Result<(), PersistenceError> {
        self.ensure_guard(guard)?;
        self.ensure_writable()?;
        validation::validate_revision_id(revision)?;
        let dir = self.state_root().join("archive-pins");
        paths::ensure_secure_directory(&dir)?;
        let path = dir.join(revision);
        self.validate_optional_managed_file(&path)?;
        if !path
            .try_exists()
            .map_err(|e| PersistenceError::io("checking archive pin", e))?
        {
            file_io::create_new_bytes(&path, b"")?;
            file_io::sync_directory(&dir)?;
            file_io::sync_directory(self.state_root())?;
        }
        Ok(())
    }

    pub(crate) fn gc_revision_pinned(&self, id: &str) -> Result<bool, PersistenceError> {
        let path = self.state_root().join("archive-pins").join(id);
        paths::reject_existing_links(&path)?;
        path.try_exists()
            .map_err(|e| PersistenceError::io("checking archive pin", e))
    }

    pub(crate) fn import_legacy_pins(
        &self,
        guard: &WriterLockGuard,
        historical: &std::collections::BTreeSet<&str>,
    ) -> Result<(), PersistenceError> {
        let marker = self.state_root().join("archive-pins-v1.ready");
        self.validate_optional_managed_file(&marker)?;
        if marker
            .try_exists()
            .map_err(|e| PersistenceError::io("checking pin migration", e))?
        {
            return Ok(());
        }
        for dir in children(&self.state_root().join("refresh-publications"))? {
            let id = dir
                .file_name()
                .and_then(|s| s.to_str())
                .ok_or_else(|| PersistenceError::corruption("Invalid publication directory"))?;
            for publication in self.load_refresh_publications_locked(guard, id)? {
                self.pin_gc_revision(guard, id)?;
                if let Some(parent) = publication.intent.prepared.old_revision() {
                    self.pin_gc_revision(guard, parent)?;
                }
            }
        }
        for family in children(&self.state_root().join("refresh-grants"))? {
            for file in children(&family)? {
                if file.file_name().is_some_and(|s| s == "head.json") {
                    continue;
                }
                let record: crate::console::refresh_grants::GrantRecord =
                    file_io::read_json_limited(&file)?;
                record.validate()?;
                self.pin_gc_revision(guard, record.source_revision())?;
            }
        }
        // A pre-upgrade server may have remote-only grant receipts. Never guess
        // that an eligible historical revision had no grant. This finite pass
        // is not repeated on the hot path; new reservations write an exact pin.
        let active = self.local_active_revision()?;
        self.finish_orphan_retirement()?;
        for path in children(&self.revisions_dir())? {
            let id = path
                .file_name()
                .and_then(|s| s.to_str())
                .ok_or_else(|| PersistenceError::corruption("Invalid archive ID"))?;
            let orphan = !historical.contains(id) && active.as_deref() != Some(id);
            if !orphan && active.is_some() {
                continue;
            }
            let archive = self
                .load_revision(id)?
                .ok_or_else(|| PersistenceError::corruption("Missing archive"))?;
            if active.is_none()
                && archive.document().providers.iter().any(|provider| {
                    provider.credentials.iter().any(|c| {
                        crate::console::refresh_grants::GrantMaterial::from_credential(
                            c,
                            &provider.api_key,
                        )
                        .is_ok()
                    })
                })
            {
                self.pin_gc_revision(guard, id)?;
            }
            if orphan && !self.gc_revision_pinned(id)? {
                // The archive was verified in full. Rename out of the visible listing
                // before unlinking, so a crash cannot leave a partial orphan to parse.
                fs::rename(&path, self.state_root().join("checkpoint-retiring"))
                    .map_err(|e| PersistenceError::io("retiring unreferenced archive", e))?;
                file_io::sync_directory(&self.revisions_dir())?;
                file_io::sync_directory(self.state_root())?;
                self.finish_orphan_retirement()?;
            }
        }
        self.publish_checkpoint_bytes(&marker, b"1\n")
    }

    fn finish_orphan_retirement(&self) -> Result<(), PersistenceError> {
        let path = self.state_root().join("checkpoint-retiring");
        paths::reject_existing_links(&path)?;
        if !path
            .try_exists()
            .map_err(|e| PersistenceError::io("checking archive retirement", e))?
        {
            return Ok(());
        }
        for leaf in ["document.json", "metadata.json", "routes.yaml"] {
            remove_regular(&path.join(leaf))?;
        }
        fs::remove_dir(&path)
            .map_err(|e| PersistenceError::io("finishing archive retirement", e))?;
        file_io::sync_directory(self.state_root())
    }
}

fn children(dir: &Path) -> Result<Vec<PathBuf>, PersistenceError> {
    paths::reject_existing_links(dir)?;
    let iter = match fs::read_dir(dir) {
        Ok(i) => i,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(PersistenceError::io("listing refresh evidence", e)),
    };
    iter.map(|e| {
        e.map(|e| e.path())
            .map_err(|e| PersistenceError::io("listing refresh evidence", e))
    })
    .collect()
}
