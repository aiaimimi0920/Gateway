use super::*;
use anyhow::{ensure, Result};
use base64::{engine::general_purpose::STANDARD, Engine};
use sqlx::{
    sqlite::{SqliteAutoVacuum, SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions},
    SqlitePool,
};
use std::{
    fs::{File, OpenOptions},
    path::Path,
};

pub(super) struct Store {
    pool: SqlitePool,
    pub key: Arc<disk::Key>,
    _lock: File,
}
impl Store {
    #[cfg(test)]
    pub(super) async fn age_for_test(&self) {
        sqlx::query("UPDATE debug_traces SET started=0")
            .execute(&self.pool)
            .await
            .unwrap();
    }
    pub async fn open(root: &Path) -> Result<(Self, Settings)> {
        let path = root.join("audit.sqlite3");
        let dir = root.to_owned();
        let (lock, key) = tokio::task::spawn_blocking(move || -> Result<_> {
            disk::directory(&dir)?;
            for name in [
                "writer.lock",
                "audit.sqlite3",
                "audit.sqlite3-journal",
                "audit.sqlite3-wal",
                "audit.sqlite3-shm",
            ] {
                disk::check(&dir.join(name))?;
            }
            let lock = OpenOptions::new()
                .read(true)
                .write(true)
                .create(true)
                .truncate(false)
                .open(dir.join("writer.lock"))?;
            lock.try_lock()?;
            let key = disk::Key::open(
                &dir.join("seal.key"),
                dir.join("audit.sqlite3").try_exists()?,
            )?;
            Ok((lock, Arc::new(key)))
        })
        .await??;
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(
                SqliteConnectOptions::new()
                    .filename(&path)
                    .create_if_missing(true)
                    .auto_vacuum(SqliteAutoVacuum::Full)
                    .journal_mode(SqliteJournalMode::Delete)
                    .pragma("secure_delete", "ON")
                    .pragma("temp_store", "MEMORY"),
            )
            .await?;
        let version: i64 = sqlx::query_scalar("PRAGMA user_version")
            .fetch_one(&pool)
            .await?;
        let application: i64 = sqlx::query_scalar("PRAGMA application_id")
            .fetch_one(&pool)
            .await?;
        let empty: bool = sqlx::query_scalar("SELECT NOT EXISTS(SELECT 1 FROM sqlite_master)")
            .fetch_one(&pool)
            .await?;
        ensure!(
            (version == 0 && application == 0 && empty)
                || (version == 1 && application == 1195655745)
        );
        let mut tx = pool.begin().await?;
        sqlx::raw_sql(include_str!("schema.sql"))
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        let raw: Option<Vec<u8>> = sqlx::query_scalar("SELECT settings FROM debug_control")
            .fetch_one(&pool)
            .await?;
        let mut settings: Settings = match raw {
            Some(s) => serde_json::from_slice(&key.decrypt("settings:v1", s)?)?,
            None => Settings::default(),
        };
        settings.enabled = false; // Restart is always fail-closed, retain filters/limits only.
        settings
            .validate()
            .map_err(|_| anyhow::anyhow!("invalid settings"))?;
        Ok((
            Self {
                pool,
                key,
                _lock: lock,
            },
            settings,
        ))
    }
    pub async fn configure(&self, settings: &Settings) -> Result<()> {
        let raw = self
            .key
            .seal("settings:v1", serde_json::to_vec(settings)?)?;
        sqlx::query("UPDATE debug_control SET settings=?")
            .bind(raw)
            .execute(&self.pool)
            .await?;
        Ok(())
    }
    pub async fn stats(&self) -> Result<(i64, i64, Option<i64>)> {
        Ok(sqlx::query_as("SELECT count(*),coalesce(sum(size),0),(SELECT cleared FROM debug_control) FROM debug_traces").fetch_one(&self.pool).await?)
    }
    pub async fn clear(&self) -> Result<()> {
        let mut tx = self.pool.begin().await?;
        sqlx::query("INSERT OR REPLACE INTO debug_removed SELECT id,'cleared' FROM debug_traces")
            .execute(&mut *tx)
            .await?;
        sqlx::query("DELETE FROM debug_traces")
            .execute(&mut *tx)
            .await?;
        sqlx::query("UPDATE debug_control SET cleared=?")
            .bind(now())
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(())
    }
    pub async fn rotate(&self, hub: &Hub) -> Result<()> {
        let _guard = hub.write.lock().await;
        let cutoff = now() - hub.settings.load().retention_hours * 3_600_000;
        let mut tx = self.pool.begin().await?;
        sqlx::query("INSERT OR REPLACE INTO debug_removed SELECT id,'expired' FROM debug_traces WHERE started<?").bind(cutoff).execute(&mut *tx).await?;
        sqlx::query("DELETE FROM debug_traces WHERE started<?")
            .bind(cutoff)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(())
    }
    pub async fn save(&self, hub: &Hub, record: capture::Record) {
        if record.generation != hub.generation.load(Ordering::Acquire) {
            return;
        }
        let key = self.key.clone();
        let dir = hub.root.clone();
        let result = tokio::task::spawn_blocking(move || -> Result<_> {
            let (meta, body) = evidence::build(&record)?;
            let scope = (!record.session.is_empty()).then(|| {
                key.tag(&serde_json::to_vec(&(&record.key, &record.session)).expect("strings"))
            });
            let sealed = key.seal(
                &format!("meta:v1:{}", record.id),
                serde_json::to_vec(&meta)?,
            )?;
            let bytes = key.seal(&format!("body:v1:{}", record.id), body)?;
            Ok((record, scope, sealed, bytes, disk::free(&dir)?))
        })
        .await;
        let Ok(Ok((record, scope, meta, body, free))) = result else {
            hub.fail("encode_or_disk_failed");
            return;
        };
        let _guard = hub.write.lock().await;
        if record.generation != hub.generation.load(Ordering::Acquire) {
            return;
        }
        let settings = hub.settings.load_full();
        let size = (meta.len() + body.len()) as u64;
        let Ok((_, used, _)) = self.stats().await else {
            hub.fail("storage_read_failed");
            return;
        };
        if used as u64 + size > settings.max_mib << 20 {
            hub.fail("capacity_reached");
            return;
        }
        if free < (settings.reserve_mib << 20) + size * 2 + (1 << 20) {
            hub.fail("disk_reserve");
            return;
        }
        if sqlx::query(
            "INSERT INTO debug_traces(id,started,scope,metadata,body,size) VALUES(?,?,?,?,?,?)",
        )
        .bind(&record.id)
        .bind(record.at)
        .bind(scope)
        .bind(meta)
        .bind(body)
        .bind(size as i64)
        .execute(&self.pool)
        .await
        .is_err()
        {
            hub.fail("storage_write_failed");
        }
    }
    async fn manifest(&self, id: &str) -> Result<Option<Value>> {
        let blob: Option<Vec<u8>> =
            sqlx::query_scalar("SELECT metadata FROM debug_traces WHERE id=?")
                .bind(id)
                .fetch_optional(&self.pool)
                .await?;
        let Some(blob) = blob else { return Ok(None) };
        let key = self.key.clone();
        let aad = format!("meta:v1:{id}");
        tokio::task::spawn_blocking(move || {
            Ok(Some(serde_json::from_slice(&key.decrypt(&aad, blob)?)?))
        })
        .await?
    }
    pub async fn detail(&self, id: String, other: Option<String>, raw: bool) -> Result<Value> {
        let Some(mut meta) = self.manifest(&id).await? else {
            let reason: Option<String> =
                sqlx::query_scalar("SELECT reason FROM debug_removed WHERE id=?")
                    .bind(&id)
                    .fetch_optional(&self.pool)
                    .await?;
            return Ok(json!({"state":reason.as_deref().unwrap_or("not_retained")}));
        };
        let (prev,next):(Option<String>,Option<String>)=sqlx::query_as("SELECT
           (SELECT id FROM debug_traces WHERE scope=t.scope AND (started,id)<(t.started,t.id) ORDER BY started DESC,id DESC LIMIT 1),
           (SELECT id FROM debug_traces WHERE scope=t.scope AND (started,id)>(t.started,t.id) ORDER BY started,id LIMIT 1)
           FROM debug_traces t WHERE t.id=?").bind(&id).fetch_one(&self.pool).await?;
        let baseline = other.or_else(|| prev.clone());
        let before = match &baseline {
            Some(b) => self.manifest(b).await?,
            None => None,
        };
        meta["comparison"] = compare::report(&meta, before.as_ref());
        meta["baseline"] = json!(baseline);
        meta["previous"] = json!(prev);
        meta["next"] = json!(next);
        if raw {
            let blob: Vec<u8> = sqlx::query_scalar("SELECT body FROM debug_traces WHERE id=?")
                .bind(&id)
                .fetch_one(&self.pool)
                .await?;
            let key = self.key.clone();
            meta = tokio::task::spawn_blocking(move || -> Result<_> {
                let body = key.decrypt(&format!("body:v1:{id}"), blob)?;
                for part in meta["attachments"]
                    .as_array_mut()
                    .ok_or_else(|| anyhow::anyhow!("manifest"))?
                {
                    let start = part["offset"].as_u64().unwrap_or(u64::MAX) as usize;
                    let size = part["bytes"].as_u64().unwrap_or(u64::MAX) as usize;
                    let bytes = body
                        .get(start..start.saturating_add(size))
                        .ok_or_else(|| anyhow::anyhow!("size"))?;
                    ensure!(part["sha256"] == evidence::digest(bytes));
                    match std::str::from_utf8(bytes) {
                        Ok(text) => part["text"] = json!(text),
                        Err(_) => part["base64"] = json!(STANDARD.encode(bytes)),
                    };
                }
                Ok(meta)
            })
            .await??;
        }
        Ok(meta)
    }
}
