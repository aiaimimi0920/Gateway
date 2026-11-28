mod key_ring;
mod origin_policy;
mod types;
pub use key_ring::ManagementKeyView;

use types::{AdminRecord, SecretGrantRecord};
pub use types::{
    AuthenticatedConsoleActor, ConsoleBootstrapStatus, ConsoleRequestContext, ConsoleSessionView,
    SecretGrantView,
};

#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::fs;
use std::net::IpAddr;
use std::path::PathBuf;
use std::sync::Arc;

use argon2::password_hash::rand_core::OsRng;
use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use argon2::Argon2;
use parking_lot::Mutex;
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;
use time::OffsetDateTime;

use super::{ConsoleConfig, RouteConfigPersistence};
use crate::error::GatewayError;

const ADMIN_RECORD_VERSION: u32 = 1;
const ADMIN_FILE_NAME: &str = "admin.json";

#[derive(Clone, Debug)]
struct CachedAdminBytes {
    modified: Option<std::time::SystemTime>,
    len: u64,
    bytes: Arc<[u8]>,
}

#[derive(Clone, Debug)]
pub struct ConsoleAuthRuntime {
    persistence: RouteConfigPersistence,
    env_management_token: Option<String>,
    remote_access_enabled: bool,
    trusted_origins: Vec<String>,
    tauri_origins: Vec<String>,
    secret_grant_ttl_secs: u64,
    secret_grants: Arc<Mutex<HashMap<String, SecretGrantRecord>>>,
    key_verifications: Arc<Mutex<HashMap<String, String>>>,
    admin_file_cache: Arc<Mutex<Option<CachedAdminBytes>>>,
}

impl ConsoleAuthRuntime {
    pub fn new(
        console: &ConsoleConfig,
        env_management_token: Option<String>,
    ) -> Result<Self, GatewayError> {
        let persistence = RouteConfigPersistence::new(&console.state_dir, &console.routes_file)
            .map_err(persistence_to_gateway_error)?;
        Ok(Self {
            persistence,
            env_management_token,
            remote_access_enabled: console.remote_access_enabled,
            trusted_origins: console.trusted_origins.clone(),
            tauri_origins: console.tauri_origins.clone(),
            secret_grant_ttl_secs: console.secret_grant_ttl_secs,
            secret_grants: Arc::new(Mutex::new(HashMap::new())),
            key_verifications: Arc::new(Mutex::new(HashMap::new())),
            admin_file_cache: Arc::new(Mutex::new(None)),
        })
    }

    pub fn admin_path(&self) -> PathBuf {
        self.persistence.state_root().join(ADMIN_FILE_NAME)
    }

    pub fn bootstrap_status(
        &self,
        request: &ConsoleRequestContext,
    ) -> Result<ConsoleBootstrapStatus, GatewayError> {
        let key_ring_present = self.load_key_ring()?.is_some();
        let environment_override = !key_ring_present && self.env_management_token.is_some();
        let admin_present = key_ring_present || self.load_admin_record()?.is_some();
        let needs_bootstrap = !environment_override && !admin_present;
        if needs_bootstrap && !request.is_loopback() {
            return Err(forbidden_error(
                "Gateway console bootstrap is only available from loopback clients",
                "console_bootstrap_loopback_only",
            ));
        }
        self.assert_browser_origin_allowed(request)?;
        Ok(ConsoleBootstrapStatus {
            needs_bootstrap,
            management_configured: environment_override || admin_present,
            environment_override,
            passwordless_token: self.passwordless_token()?,
        })
    }

    pub fn bootstrap(
        &self,
        request: &ConsoleRequestContext,
        token: &str,
    ) -> Result<(), GatewayError> {
        if !request.is_loopback() {
            return Err(forbidden_error(
                "Gateway console bootstrap is only available from loopback clients",
                "console_bootstrap_loopback_only",
            ));
        }
        self.assert_browser_origin_allowed(request)?;
        let token = normalize_token(token)?;
        if self.load_key_ring()?.is_some()
            || self.env_management_token.is_some()
            || self.load_admin_record()?.is_some()
        {
            return Err(GatewayError::conflict(
                "Gateway console administrator is already configured",
            )
            .with_code("console_bootstrap_not_needed"));
        }
        let now = OffsetDateTime::now_utc();
        let record = AdminRecord {
            version: ADMIN_RECORD_VERSION,
            token_hash: hash_token(&token)?,
            created_at: now,
            updated_at: now,
        };
        let guard = self
            .persistence
            .try_writer_lock()
            .map_err(persistence_to_gateway_error)?;
        if self.load_key_ring()?.is_some() || self.load_admin_record()?.is_some() {
            return Err(GatewayError::conflict("Administrator already configured")
                .with_code("console_bootstrap_not_needed"));
        }
        self.persistence
            .atomic_write_json_locked(&guard, &self.admin_path(), &record)
            .map_err(persistence_to_gateway_error)?;
        self.invalidate_admin_file_cache();
        Ok(())
    }

    pub fn verify_session(
        &self,
        request: &ConsoleRequestContext,
        token: &str,
        active_revision: Option<&str>,
    ) -> Result<ConsoleSessionView, GatewayError> {
        let actor = self.authenticate_management_token(request, token)?;
        Ok(ConsoleSessionView {
            role: "administrator",
            capabilities: vec![
                "route-config:read".to_string(),
                "route-config:write".to_string(),
                "route-config:validate".to_string(),
                "route-config:revisions".to_string(),
            ],
            active_revision: active_revision.map(str::to_string),
            secret_access_granted: actor.secret_access_granted(),
        })
    }

    pub fn confirm_secret_access(
        &self,
        request: &ConsoleRequestContext,
        current_token: &str,
        confirmation_token: &str,
    ) -> Result<SecretGrantView, GatewayError> {
        let actor = self.authenticate_management_token(request, current_token)?;
        let confirmation_token = normalize_token(confirmation_token)?;
        if current_token != confirmation_token
            || !self.is_passwordless_token(&confirmation_token)?
        {
            self.verify_plaintext_token(&confirmation_token)?;
        }
        let now = OffsetDateTime::now_utc();
        let expires_at = now + time::Duration::seconds(self.secret_grant_ttl_secs as i64);
        let grant = format!("grant-{}", uuid::Uuid::new_v4());
        self.secret_grants.lock().insert(
            grant.clone(),
            SecretGrantRecord {
                token_fingerprint: actor.token_fingerprint().to_string(),
                origin_key: request.origin_key().to_string(),
                client_ip: request.client_ip(),
                expires_at,
            },
        );
        Ok(SecretGrantView {
            grant,
            expires_at: expires_at
                .format(&time::format_description::well_known::Rfc3339)
                .unwrap_or_else(|_| "unknown".to_string()),
        })
    }

    pub fn verify_secret_grant(
        &self,
        request: &ConsoleRequestContext,
        actor: &AuthenticatedConsoleActor,
        grant: &str,
    ) -> Result<(), GatewayError> {
        if grant.trim().is_empty() {
            return Err(console_secret_access_required_error());
        }

        let mut grants = self.secret_grants.lock();
        let now = OffsetDateTime::now_utc();
        grants.retain(|_, record| record.expires_at > now);
        let valid = grants.get(grant).is_some_and(|record| {
            record.token_fingerprint == actor.token_fingerprint()
                && record.origin_key == request.origin_key()
                && record.client_ip == request.client_ip()
                && record.expires_at > now
        });
        if valid {
            Ok(())
        } else {
            Err(console_secret_access_required_error())
        }
    }

    pub fn rotate_token(
        &self,
        request: &ConsoleRequestContext,
        current_token: &str,
        new_token: &str,
    ) -> Result<(), GatewayError> {
        let guard = self
            .persistence
            .try_writer_lock()
            .map_err(persistence_to_gateway_error)?;
        if self.load_key_ring()?.is_some() {
            return Err(GatewayError::conflict(
                "Use management key add/revoke instead of legacy rotation",
            )
            .with_code("console_keyring_rotation_required"));
        }
        if self.env_management_token.is_some() {
            return Err(GatewayError::bad_request(
                "Gateway console environment override token cannot be rotated from the UI",
            )
            .with_code("console_environment_token_read_only"));
        }
        let current_actor = self.authenticate_management_token(request, current_token)?;
        let existing = self.load_admin_record()?.ok_or_else(|| {
            GatewayError::service_unavailable(
                "Gateway console administrator has not been bootstrapped",
            )
            .with_code("console_bootstrap_required")
        })?;
        let new_token = normalize_token(new_token)?;
        let updated = AdminRecord {
            version: existing.version,
            token_hash: hash_token(&new_token)?,
            created_at: existing.created_at,
            updated_at: OffsetDateTime::now_utc(),
        };
        self.persistence
            .atomic_write_json_locked(&guard, &self.admin_path(), &updated)
            .map_err(persistence_to_gateway_error)?;
        self.invalidate_admin_file_cache();
        self.revoke_secret_grants(current_actor.token_fingerprint());
        Ok(())
    }

    pub fn logout(&self, request: &ConsoleRequestContext, token: &str) -> Result<(), GatewayError> {
        let actor = self.authenticate_management_token(request, token)?;
        self.revoke_secret_grants(actor.token_fingerprint());
        Ok(())
    }

    pub fn authenticate_management_token(
        &self,
        request: &ConsoleRequestContext,
        token: &str,
    ) -> Result<AuthenticatedConsoleActor, GatewayError> {
        self.authenticate_console_actor(request, token, true)
    }

    /// A public passwordless marker cannot own persisted management data.
    pub(crate) fn authenticate_persistent_management_token(
        &self,
        request: &ConsoleRequestContext,
        token: &str,
    ) -> Result<AuthenticatedConsoleActor, GatewayError> {
        self.authenticate_console_actor(request, token, false)
    }

    fn authenticate_console_actor(
        &self,
        request: &ConsoleRequestContext,
        token: &str,
        allow_passwordless: bool,
    ) -> Result<AuthenticatedConsoleActor, GatewayError> {
        if !request.is_loopback() && !self.remote_access_enabled {
            return Err(forbidden_error(
                "Gateway console remote access is disabled for non-loopback clients",
                "console_remote_access_forbidden",
            ));
        }
        self.assert_browser_origin_allowed(request)?;
        let token = normalize_token(token)?;
        if self.is_passwordless_token(&token)? {
            if !allow_passwordless {
                return Err(console_invalid_token_error());
            }
        } else {
            self.verify_plaintext_token(&token)?;
        }
        let token_fingerprint = token_fingerprint(&token);
        let secret_access_granted = self.has_active_secret_grant(
            &token_fingerprint,
            request.origin_key(),
            request.client_ip(),
        );
        Ok(AuthenticatedConsoleActor {
            token_fingerprint,
            secret_access_granted,
        })
    }

    /// Verify a service-to-service management token against the same
    /// environment override or bootstrapped administrator record used by the
    /// browser console. UI origin and client-IP policy intentionally remain in
    /// [`Self::authenticate_management_token`].
    pub fn verify_management_token(&self, token: &str) -> Result<(), GatewayError> {
        let token = normalize_token(token)?;
        self.verify_plaintext_token(&token)
    }

    fn verify_plaintext_token(&self, token: &str) -> Result<(), GatewayError> {
        if let Some(ring) = self.load_key_ring()? {
            return ring.verify(self, token).map(|_| ());
        }
        if let Some(expected) = self.env_management_token.as_deref() {
            if expected.as_bytes().ct_eq(token.as_bytes()).into() {
                return Ok(());
            }
            return Err(console_invalid_token_error());
        }
        let Some(record) = self.load_admin_record()? else {
            return Err(GatewayError::service_unavailable(
                "Gateway console administrator has not been bootstrapped",
            )
            .with_code("console_bootstrap_required"));
        };
        let cache_key = format!("v1:{}:{}", record.token_hash, token_fingerprint(token));
        if self.key_verifications.lock().contains_key(&cache_key) {
            return Ok(());
        }
        let parsed_hash = PasswordHash::new(&record.token_hash).map_err(|error| {
            GatewayError::service_unavailable(format!(
                "Gateway console admin record is invalid: {error}"
            ))
            .with_code("console_admin_record_invalid")
        })?;
        Argon2::default()
            .verify_password(token.as_bytes(), &parsed_hash)
            .map_err(|_| console_invalid_token_error())?;
        let mut cache = self.key_verifications.lock();
        if cache.len() >= 64 {
            cache.clear();
        }
        cache.insert(cache_key, "admin".to_string());
        Ok(())
    }

    pub(super) fn invalidate_admin_file_cache(&self) {
        *self.admin_file_cache.lock() = None;
    }

    pub(super) fn read_admin_file_cached(&self) -> Result<Option<Arc<[u8]>>, GatewayError> {
        let path = self.admin_path();
        let meta = match fs::metadata(&path) {
            Ok(meta) => meta,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                *self.admin_file_cache.lock() = None;
                return Ok(None);
            }
            Err(error) => {
                return Err(GatewayError::service_unavailable(format!(
                    "Failed to stat Gateway console admin record: {error}"
                ))
                .with_code("console_admin_record_unreadable"));
            }
        };
        let modified = meta.modified().ok();
        let len = meta.len();
        if let Some(cached) = self.admin_file_cache.lock().as_ref() {
            if cached.modified == modified && cached.len == len {
                return Ok(Some(Arc::clone(&cached.bytes)));
            }
        }
        self.persistence
            .validate_optional_managed_file(&path)
            .map_err(persistence_to_gateway_error)?;
        let bytes: Arc<[u8]> = fs::read(&path)
            .map_err(|error| {
                GatewayError::service_unavailable(format!(
                    "Failed to read Gateway console admin record: {error}"
                ))
                .with_code("console_admin_record_unreadable")
            })?
            .into();
        *self.admin_file_cache.lock() = Some(CachedAdminBytes {
            modified,
            len,
            bytes: Arc::clone(&bytes),
        });
        Ok(Some(bytes))
    }

    fn load_admin_record(&self) -> Result<Option<AdminRecord>, GatewayError> {
        let Some(bytes) = self.read_admin_file_cached()? else {
            return Ok(None);
        };
        let record: AdminRecord = serde_json::from_slice(&bytes).map_err(|error| {
            GatewayError::service_unavailable(format!(
                "Gateway console admin record is invalid: {error}"
            ))
            .with_code("console_admin_record_invalid")
        })?;
        if record.version != ADMIN_RECORD_VERSION || !record.token_hash.starts_with("$argon2id$") {
            return Err(GatewayError::service_unavailable(
                "Gateway console admin record is invalid",
            )
            .with_code("console_admin_record_invalid"));
        }
        Ok(Some(record))
    }

    fn has_active_secret_grant(
        &self,
        token_fingerprint: &str,
        origin_key: &str,
        client_ip: IpAddr,
    ) -> bool {
        let mut grants = self.secret_grants.lock();
        let now = OffsetDateTime::now_utc();
        grants.retain(|_, record| record.expires_at > now);
        grants.values().any(|record| {
            record.token_fingerprint == token_fingerprint
                && record.origin_key == origin_key
                && record.client_ip == client_ip
                && record.expires_at > now
        })
    }

    fn revoke_secret_grants(&self, token_fingerprint: &str) {
        self.secret_grants
            .lock()
            .retain(|_, record| record.token_fingerprint != token_fingerprint);
    }
}

fn normalize_token(token: &str) -> Result<String, GatewayError> {
    let normalized = token.trim();
    if normalized.is_empty() {
        return Err(GatewayError::unauthorized("Management token is required")
            .with_code("console_management_token_invalid"));
    }
    Ok(normalized.to_string())
}

fn hash_token(token: &str) -> Result<String, GatewayError> {
    let salt = SaltString::generate(&mut OsRng);
    Argon2::default()
        .hash_password(token.as_bytes(), &salt)
        .map(|hash| hash.to_string())
        .map_err(|error| {
            GatewayError::service_unavailable(format!(
                "Failed to hash the Gateway console management token: {error}"
            ))
            .with_code("console_admin_hash_failed")
        })
}

fn token_fingerprint(token: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(token.as_bytes());
    hex::encode(hasher.finalize())
}

fn console_invalid_token_error() -> GatewayError {
    GatewayError::unauthorized("Management token is invalid")
        .with_code("console_management_token_invalid")
}

pub(crate) fn console_secret_access_required_error() -> GatewayError {
    forbidden_error(
        "Secret access confirmation is required before accessing credential secrets",
        "console_secret_access_required",
    )
}

fn forbidden_error(message: impl Into<String>, code: &'static str) -> GatewayError {
    let mut error = GatewayError::unauthorized(message.into()).with_code(code);
    error.http_status = Some(403);
    error
}

fn persistence_to_gateway_error(error: crate::console::PersistenceError) -> GatewayError {
    GatewayError::service_unavailable(error.to_string()).with_code(error.code())
}
