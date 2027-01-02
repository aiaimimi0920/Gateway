//! PostgreSQL is the authoritative ledger; Redis projections never authorize spending.
use super::*;
use crate::access_balance::{Change, Mutation};

pub(crate) async fn load(
    pool: &PgPool,
    id: &str,
) -> Result<Option<GatewayAccessKeyBalanceView>, GatewayError> {
    sqlx::query_as::<_, AccessKeyBalanceRow>(
        "SELECT * FROM gateway_access_key_balances WHERE access_key_id = $1",
    )
    .bind(id)
    .fetch_optional(pool)
    .await
    .map_err(map_db_error)
    .map(|row| row.map(views::to_access_key_balance_view))
}

pub(crate) async fn mutate<T, F>(
    pool: &PgPool,
    id: &str,
    operation: Mutation,
    change: F,
) -> Result<T, GatewayError>
where
    F: FnOnce(Option<GatewayAccessKeyBalanceView>) -> Result<Change<T>, GatewayError>,
{
    let mut tx = pool.begin().await.map_err(map_db_error)?;
    let current = lock(&mut tx, id, operation).await?;
    let prior_mode = if operation == Mutation::Adjust {
        current.as_ref().map(|old| old.balance_mode.clone())
    } else {
        None
    };
    let (balance, result, _) = change(current)?;
    if prior_mode.is_some_and(|old| old != balance.balance_mode) {
        ensure_no_sap_hold(&mut tx, id).await?;
    }
    write(&mut tx, id, &balance).await?;
    tx.commit().await.map_err(map_db_error)?;
    Ok(result)
}

pub(crate) async fn lock(
    tx: &mut Transaction<'_, Postgres>,
    id: &str,
    operation: Mutation,
) -> Result<Option<GatewayAccessKeyBalanceView>, GatewayError> {
    // Serialize reservations, initialization, revocation, rotation and deletion.
    // We never change the parent key. FOR UPDATE here also conflicts with
    // concurrent audit FK checks (KEY SHARE), causing deadlocks on busy keys.
    // Keep the exclusive balance-row lock below for the actual debit.
    let key: Option<(String, Option<OffsetDateTime>)> = sqlx::query_as(
        "SELECT status, expires_at FROM gateway_access_keys WHERE id = $1 FOR NO KEY UPDATE",
    )
    .bind(id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(map_db_error)?;
    let (status, expiry) = key.ok_or_else(|| GatewayError::not_found("Access key not found"))?;
    if operation == Mutation::Reserve
        && (status != "active" || expiry.is_some_and(|expiry| expiry <= now_utc()))
    {
        return Err(GatewayError::unauthorized(
            "Access key is inactive or expired",
        ));
    }
    let current = sqlx::query_as::<_, AccessKeyBalanceRow>(
        "SELECT * FROM gateway_access_key_balances WHERE access_key_id = $1 FOR UPDATE",
    )
    .bind(id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(map_db_error)?;
    Ok(current.map(views::to_access_key_balance_view))
}

// Call with the parent key locked. Older Hosted installations may not have
// enabled the additive SAP ledger yet; ordinary key operations still work.
pub(super) async fn ensure_no_sap_hold(
    tx: &mut Transaction<'_, Postgres>,
    id: &str,
) -> Result<(), GatewayError> {
    let supported: bool =
        sqlx::query_scalar("SELECT to_regclass('gateway_sap_response_balance_holds') IS NOT NULL")
            .fetch_one(&mut **tx)
            .await
            .map_err(map_db_error)?;
    if supported {
        let pending: bool = sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM gateway_sap_response_balance_holds WHERE account_ref = $1 AND open = 1)")
            .bind(id).fetch_one(&mut **tx).await.map_err(map_db_error)?;
        if pending {
            return Err(GatewayError::conflict(
                "Access key has unsettled SAP Responses",
            ));
        }
    }
    Ok(())
}

pub(super) async fn set_key_quota(
    tx: &mut Transaction<'_, Postgres>,
    id: &str,
    quota: &crate::access_balance::quota::KeyQuotaInput,
) -> Result<(), GatewayError> {
    let current = sqlx::query_as::<_, AccessKeyBalanceRow>(
        "SELECT * FROM gateway_access_key_balances WHERE access_key_id=$1 FOR UPDATE",
    )
    .bind(id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(map_db_error)?;
    let current = current.map(views::to_access_key_balance_view);
    quota.validate_server_mode(current.as_ref())?;
    let balance = quota.apply(id, current.clone())?;
    if current
        .as_ref()
        .is_some_and(|old| old.balance_mode != balance.balance_mode)
    {
        ensure_no_sap_hold(tx, id).await?;
    }
    if quota.mode == "cash_prepaid" {
        crate::cash_billing::store::set_limit(
            &mut crate::cash_billing::sql::CashConnection::Postgres(tx),
            id,
            quota.limit.expect("validated cash limit"),
        )
        .await?;
    }
    write(tx, id, &balance).await
}

pub(crate) async fn write(
    tx: &mut Transaction<'_, Postgres>,
    id: &str,
    balance: &GatewayAccessKeyBalanceView,
) -> Result<(), GatewayError> {
    sqlx::query("INSERT INTO gateway_access_key_balances (
        access_key_id, balance_mode, status, unlimited_until, period_starts_at, period_ends_at,
        total_tokens, remaining_tokens, total_messages, remaining_messages, updated_at
        ) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11)
        ON CONFLICT (access_key_id) DO UPDATE SET
        balance_mode=excluded.balance_mode, status=excluded.status, unlimited_until=excluded.unlimited_until,
        period_starts_at=excluded.period_starts_at, period_ends_at=excluded.period_ends_at,
        total_tokens=excluded.total_tokens, remaining_tokens=excluded.remaining_tokens,
        total_messages=excluded.total_messages, remaining_messages=excluded.remaining_messages,
        updated_at=excluded.updated_at")
        .bind(id).bind(&balance.balance_mode).bind(&balance.status)
        .bind(parse_optional_timestamp(balance.unlimited_until.as_deref()))
        .bind(parse_optional_timestamp(balance.period_starts_at.as_deref()))
        .bind(parse_optional_timestamp(balance.period_ends_at.as_deref()))
        .bind(balance.total_tokens).bind(balance.remaining_tokens)
        .bind(balance.total_messages).bind(balance.remaining_messages)
        .bind(parse_optional_timestamp(Some(&balance.updated_at)).unwrap_or_else(now_utc))
        .execute(&mut **tx).await.map_err(map_db_error)?;
    Ok(())
}
