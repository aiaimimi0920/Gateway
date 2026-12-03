//! The old journal remains the deletion manifest until every unlink is durable.
//! A hash-bound intent permits only the deterministic old -> retained transition.
use super::*;
use crate::console::persistence::{remove_regular, sync_directory};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};

const RETAIN: usize = 50;
const INTENT: &str = "journal-checkpoint-v1";

fn terminal(phase: TransactionPhase) -> bool {
    matches!(
        phase,
        TransactionPhase::Committed | TransactionPhase::Aborted
    )
}

fn digest(entries: &[JournalEntry]) -> Result<String, PersistenceError> {
    let mut hash = Sha256::new();
    for entry in entries {
        serde_json::to_writer(&mut hash, entry)
            .map_err(|e| PersistenceError::io("hashing checkpoint", e))?;
        hash.update(b"\n");
    }
    Ok(hex::encode(hash.finalize()))
}

impl TransactionJournal {
    pub(super) fn checkpoint_pending(&self) -> Result<bool, PersistenceError> {
        let path = self.persistence.state_root().join(INTENT);
        self.persistence.validate_optional_managed_file(&path)?;
        path.try_exists()
            .map_err(|e| PersistenceError::io("checking checkpoint intent", e))
    }

    pub(crate) fn resume_checkpoint(
        &self,
        guard: &WriterLockGuard,
    ) -> Result<(), PersistenceError> {
        if self.checkpoint_pending()? {
            let entries = self.load_entries_read_only()?;
            self.checkpoint(guard, &entries, true)?;
        }
        Ok(())
    }

    pub(super) fn checkpoint(
        &self,
        guard: &WriterLockGuard,
        entries: &[JournalEntry],
        resume: bool,
    ) -> Result<(), PersistenceError> {
        self.checkpoint_inner(guard, entries, resume, None)
    }

    pub(super) fn checkpoint_before_prepare(
        &self,
        guard: &WriterLockGuard,
        entries: &[JournalEntry],
        new_revision: &str,
    ) -> Result<(), PersistenceError> {
        self.checkpoint_inner(guard, entries, false, Some(new_revision))
    }

    fn checkpoint_inner(
        &self,
        guard: &WriterLockGuard,
        entries: &[JournalEntry],
        resume: bool,
        pending_revision: Option<&str>,
    ) -> Result<(), PersistenceError> {
        self.persistence.ensure_guard(guard)?;
        let root = self.persistence.state_root();
        let marker = root.join(INTENT);
        let invalid = || {
            PersistenceError::recovery_required(
                "Checkpoint does not match durable transaction history",
            )
        };
        let witness = if resume {
            if fs::metadata(&marker)
                .map_err(|e| PersistenceError::io("checking checkpoint", e))?
                .len()
                != 129
            {
                return Err(invalid());
            }
            let text = fs::read_to_string(&marker)
                .map_err(|e| PersistenceError::io("reading checkpoint", e))?;
            let (before, after) = text.split_once(':').ok_or_else(invalid)?;
            let current = digest(entries)?;
            if current == after {
                remove_regular(&marker)?;
                return sync_directory(root);
            }
            if current != before {
                return Err(invalid());
            }
            Some(text)
        } else {
            None
        };
        let mut latest = BTreeMap::new();
        for entry in entries {
            latest.insert(entry.tx_id(), entry);
        }
        // Defer all compaction while any authority or rollback is unresolved.
        if latest.values().any(|e| !terminal(e.phase())) {
            return if resume { Err(invalid()) } else { Ok(()) };
        }
        let mut keep = BTreeSet::new();
        // Startup without a remote pointer still needs the last committed archive,
        // even after a long consecutive run of aborted saves.
        if let Some(e) = entries
            .iter()
            .rev()
            .find(|e| e.phase() == TransactionPhase::Committed)
        {
            keep.insert(e.tx_id());
        }
        for entry in entries.iter().rev() {
            if keep.len() >= RETAIN {
                break;
            }
            keep.insert(entry.tx_id());
        }
        if latest.len() <= keep.len() {
            return if resume { Err(invalid()) } else { Ok(()) };
        }
        validate_journal_order(entries)?;
        let records = self.load_transactions()?;
        let present: BTreeSet<_> = records.iter().map(|r| r.tx_id()).collect();
        let existing_entries: Vec<_> = entries
            .iter()
            .filter(|e| present.contains(e.tx_id()))
            .cloned()
            .collect();
        validate_journal_transaction_cross_refs(&existing_entries, &records)?;
        if !keep.is_subset(&present) || (!resume && present.len() != latest.len()) {
            return Err(invalid());
        }
        for record in &records {
            if JournalEntry::from_record(record) != *latest[record.tx_id()] {
                return if resume { Err(invalid()) } else { Ok(()) };
            }
            if !resume && !keep.contains(record.tx_id()) {
                self.persistence.verify_transaction_archive(record)?;
            }
        }
        if !resume {
            self.validate_scratch_files(&records)?;
            // A save can be the first writer to encounter a pre-checkpoint store.
            self.clean_backups(entries, &records)?;
        }
        let historical = latest
            .values()
            .flat_map(|e| std::iter::once(e.new_revision.as_str()).chain(e.old_revision.as_deref()))
            // The archive was staged before Prepared is appended to the journal.
            .chain(pending_revision)
            .collect();
        self.persistence.import_legacy_pins(guard, &historical)?;
        let mut protected: BTreeSet<_> = keep
            .iter()
            .map(|id| latest[id].new_revision.as_str())
            .collect();
        let active = self.persistence.local_active_revision()?;
        protected.extend(active.as_deref());
        protected.extend(pending_revision);
        // A terminal commit's parent is ancestry, not a rollback dependency.
        // Aborted saves instead leave the previous authority in place.
        protected.extend(keep.iter().filter_map(|id| {
            let e = latest[id];
            (e.phase() == TransactionPhase::Aborted)
                .then_some(e.old_revision.as_deref())
                .flatten()
        }));
        let retained: Vec<_> = entries
            .iter()
            .filter(|e| keep.contains(e.tx_id()))
            .cloned()
            .collect();
        let expected = format!("{}:{}", digest(entries)?, digest(&retained)?);
        if let Some(witness) = witness {
            if witness != expected {
                return Err(invalid());
            }
        } else {
            self.persistence
                .publish_checkpoint_bytes(&marker, expected.as_bytes())?;
        }
        let mut retired = BTreeSet::new();
        for (id, entry) in latest {
            if !keep.contains(id) {
                if let Some(leaf) = &entry.same_dir_backup_leaf {
                    self.persistence.remove_settled_backup(leaf)?;
                }
                remove_regular(&self.persistence.transaction_path(id)?)?;
                retired.insert(entry.new_revision.as_str());
                // Includes the original bootstrap archive which has no transaction of its own.
                retired.extend(entry.old_revision.as_deref());
            }
        }
        sync_directory(&self.persistence.transactions_dir())?;
        for revision in retired.difference(&protected) {
            if !self.persistence.gc_revision_pinned(revision)? {
                self.persistence.discard_archive(revision)?;
            }
        }
        let mut bytes = Vec::new();
        for entry in retained {
            serde_json::to_writer(&mut bytes, &entry)
                .map_err(|e| PersistenceError::io("encoding compact journal", e))?;
            bytes.push(b'\n');
        }
        self.persistence
            .publish_checkpoint_bytes(&self.persistence.journal_path(), &bytes)?;
        remove_regular(&marker)?;
        sync_directory(root)
    }

    pub(super) fn clean_backups(
        &self,
        entries: &[JournalEntry],
        records: &[TransactionRecord],
    ) -> Result<(), PersistenceError> {
        let latest: BTreeMap<_, _> = entries.iter().map(|e| (e.tx_id(), e)).collect();
        let settled = |r: &TransactionRecord| {
            terminal(r.phase())
                && latest
                    .get(r.tx_id())
                    .is_some_and(|e| **e == JournalEntry::from_record(r))
        };
        let reserved: BTreeSet<_> = records
            .iter()
            .filter(|r| !settled(r))
            .filter_map(|r| r.same_dir_backup_leaf())
            .collect();
        for r in records.iter().filter(|r| settled(r)) {
            if let Some(leaf) = r.same_dir_backup_leaf().filter(|l| !reserved.contains(l)) {
                self.persistence.remove_settled_backup(leaf)?;
            }
        }
        Ok(())
    }

    /// JSON is published first. Only the already-validated, one-step terminal
    /// gap can be closed here; never invent a Prepared entry or settle remote work.
    pub(super) fn finish_terminal_appends(
        &self,
        guard: &WriterLockGuard,
        entries: &mut Vec<JournalEntry>,
        records: &[TransactionRecord],
    ) -> Result<(), PersistenceError> {
        let latest: BTreeMap<_, _> = entries
            .iter()
            .map(|e| (e.tx_id().to_owned(), e.phase()))
            .collect();
        for r in records {
            if terminal(r.phase()) && latest.get(r.tx_id()).is_some_and(|p| *p != r.phase()) {
                if entries.len() >= self.max_records {
                    return Err(PersistenceError::recovery_required(
                        "Journal limit reached during terminal recovery",
                    ));
                }
                self.append_bytes_locked(guard, &self.serialize_entry(r)?)?;
                entries.push(JournalEntry::from_record(r));
            }
        }
        Ok(())
    }
}
