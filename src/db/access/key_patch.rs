use super::*;
use crate::access_key_patch::{parse_expiry, AccessKeyPatch};

pub(crate) async fn patch_access_key(
    pool: &PgPool,
    redis: &RedisPool,
    id: &str,
    patch: AccessKeyPatch,
) -> Result<(), GatewayError> {
    let mut tx = pool.begin().await.map_err(map_db_error)?;
    let (status, kind, mut metadata, mut expires): (String, String, Option<Value>, Option<OffsetDateTime>) =
        sqlx::query_as("SELECT status, key_kind, metadata, expires_at FROM gateway_access_keys WHERE id=$1 FOR UPDATE")
        .bind(id).fetch_optional(&mut *tx).await.map_err(map_db_error)?
        .ok_or_else(|| GatewayError::not_found("Access key not found"))?;
    patch.apply(&status, &kind, &mut metadata)?;
    if let Some(value) = &patch.expires_at {
        expires = value.as_deref().map(parse_expiry).transpose()?;
    }
    sqlx::query(
        "UPDATE gateway_access_keys SET metadata=$2, expires_at=$3, updated_at=$4 WHERE id=$1",
    )
    .bind(id)
    .bind(metadata)
    .bind(expires)
    .bind(now_utc())
    .execute(&mut *tx)
    .await
    .map_err(map_db_error)?;
    if let Some(quota) = &patch.quota {
        balance_store::set_key_quota(&mut tx, id, quota).await?;
    }
    tx.commit().await.map_err(map_db_error)?;
    projection::clear_access_projection_cache(redis).await
}
