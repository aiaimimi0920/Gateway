//! Bound query parameters; filter before limiting, with the same console DTOs.
use super::{audits::decode, storage_error, LocalRuntime};
use crate::{
    db::{
        request_audits::summarize_request_audit_rows, GatewayRequestAuditSummaryView,
        GatewayRequestAuditView, RequestAuditFilters,
    },
    error::GatewayError,
};
use sqlx::{QueryBuilder, Sqlite};
use time::{format_description::well_known::Rfc3339, OffsetDateTime};

const MAX_AUDIT_OFFSET: usize = 1_000_000;

fn push_audit_filters(
    query: &mut QueryBuilder<'_, Sqlite>,
    filters: &RequestAuditFilters,
    from: Option<OffsetDateTime>,
    to: Option<OffsetDateTime>,
) {
    if let Some(status) = filters
        .status
        .as_deref()
        .map(str::trim)
        .filter(|v| !v.is_empty())
    {
        // Match the DTO status even in legacy rows whose maintenance column disagrees.
        query
            .push(" AND json_extract(payload,'$.status') = ")
            .push_bind(status.to_owned());
    }
    for (field, value) in [
        ("projectId", &filters.project_id),
        ("routePolicyId", &filters.route_policy_id),
        ("providerAccountId", &filters.provider_account_id),
        ("sessionId", &filters.session_id),
        ("apiKeyId", &filters.api_key_id),
        ("userCredentialId", &filters.user_credential_id),
        ("accessKeyId", &filters.access_key_id),
        ("sourceAccessKeyId", &filters.source_access_key_id),
        ("responseId", &filters.response_id),
        ("protocolFamily", &filters.protocol_family),
        ("endpointKind", &filters.endpoint_kind),
        ("routeTrace.errorCode", &filters.error_code),
    ] {
        if let Some(value) = value.as_deref().map(str::trim).filter(|v| !v.is_empty()) {
            query
                .push(" AND json_extract(payload, '$.")
                .push(field)
                .push("') = ")
                .push_bind(value.to_owned());
        }
    }
    for (field, value) in [
        ("stream", filters.stream),
        ("routeTrace.fallbackEligible", filters.fallback_eligible),
    ] {
        if let Some(value) = value {
            query
                .push(" AND coalesce(json_extract(payload, '$.")
                .push(field)
                .push("'), 0) = ")
                .push_bind(value);
        }
    }
    if let Some(value) = filters.artifact_available {
        query
            .push(
                " AND (json_extract(payload, '$.requestArtifactObjectKey') IS NOT NULL OR
                json_extract(payload, '$.responseArtifactObjectKey') IS NOT NULL) = ",
            )
            .push_bind(value);
    }
    if let Some(time) = from {
        // SQLite also accepts numeric Julian-day strings: a lexical bound is not equivalent.
        query
            .push(" AND julianday(created) >= julianday(")
            .push_bind(time.format(&Rfc3339).expect("timestamp"))
            .push(")");
    }
    if let Some(time) = to {
        query
            .push(" AND julianday(created) <= julianday(")
            .push_bind(time.format(&Rfc3339).expect("timestamp"))
            .push(")");
    }
}

fn validate_range(
    filters: &RequestAuditFilters,
) -> Result<(Option<OffsetDateTime>, Option<OffsetDateTime>), GatewayError> {
    let from = parse_time(filters.created_from.as_deref())?;
    let to = parse_time(filters.created_to.as_deref())?;
    if from.zip(to).is_some_and(|(from, to)| from > to) {
        return Err(GatewayError::bad_request(
            "createdFrom cannot exceed createdTo",
        ));
    }
    Ok((from, to))
}

impl LocalRuntime {
    pub async fn list_audits(
        &self,
        filters: &RequestAuditFilters,
    ) -> Result<Vec<GatewayRequestAuditView>, GatewayError> {
        let (from, to) = validate_range(filters)?;
        let mut query =
            QueryBuilder::<Sqlite>::new("SELECT payload FROM request_audits WHERE 1 = 1");
        push_audit_filters(&mut query, filters, from, to);
        query
            .push(" ORDER BY created DESC, id DESC LIMIT ")
            .push_bind(filters.limit.unwrap_or(200).clamp(1, 1000) as i64);
        let payloads: Vec<String> = query
            .build_query_scalar()
            .fetch_all(&self.read_pool)
            .await
            .map_err(storage_error)?;
        payloads.iter().map(|payload| decode(payload)).collect()
    }

    pub async fn summarize_audits(
        &self,
        filters: &RequestAuditFilters,
    ) -> Result<GatewayRequestAuditSummaryView, GatewayError> {
        let (from, to) = validate_range(filters)?;
        let mut query = QueryBuilder::<Sqlite>::new(
            // Drop bulky unneeded JSON at the storage boundary. The arrow operator
            // preserves JSON types (notably true vs 1); Rust still owns DTO validation,
            // Unicode trim, model fallback and half-hour bucketing.
            "SELECT json_set(json_remove(payload,'$.analysisProfile'),'$.routeTrace',json_object(
             'errorCode',payload -> '$.routeTrace.errorCode',
             'fallbackEligible',payload -> '$.routeTrace.fallbackEligible',
             'realCredentialRef',payload -> '$.routeTrace.realCredentialRef'))
             FROM request_audits WHERE 1 = 1",
        );
        push_audit_filters(&mut query, filters, from, to);
        query
            .push(" ORDER BY created DESC, id DESC LIMIT ")
            .push_bind(filters.limit.unwrap_or(200).clamp(1, 1000) as i64);
        let payloads: Vec<String> = query
            .build_query_scalar()
            .fetch_all(&self.read_pool)
            .await
            .map_err(storage_error)?;
        let rows = payloads
            .into_iter()
            .map(|payload| decode(&payload))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(summarize_request_audit_rows(&rows))
    }

    pub async fn list_audits_page(
        &self,
        filters: &RequestAuditFilters,
        offset: usize,
    ) -> Result<(Vec<GatewayRequestAuditView>, u64), GatewayError> {
        let (from, to) = validate_range(filters)?;
        let limit = filters.limit.unwrap_or(200).clamp(1, 1000);
        let clamped_offset = offset.min(MAX_AUDIT_OFFSET);
        // A concurrent audit insert or retention pass must not change the page's total.
        let mut snapshot = self.read_pool.begin().await.map_err(storage_error)?;

        let mut query =
            QueryBuilder::<Sqlite>::new("SELECT payload FROM request_audits WHERE 1 = 1");
        push_audit_filters(&mut query, filters, from, to);
        query
            .push(" ORDER BY created DESC, id DESC LIMIT ")
            .push_bind(limit as i64)
            .push(" OFFSET ")
            .push_bind(clamped_offset as i64);
        let payloads: Vec<String> = query
            .build_query_scalar()
            .fetch_all(&mut *snapshot)
            .await
            .map_err(storage_error)?;

        // Skip the full COUNT(*) scan when page 0 already fits strictly below LIMIT.
        let total = if clamped_offset == 0 && payloads.len() < limit {
            payloads.len() as u64
        } else {
            let mut count_query =
                QueryBuilder::<Sqlite>::new("SELECT COUNT(*) FROM request_audits WHERE 1 = 1");
            push_audit_filters(&mut count_query, filters, from, to);
            let count: i64 = count_query
                .build_query_scalar()
                .fetch_one(&mut *snapshot)
                .await
                .map_err(storage_error)?;
            count as u64
        };
        snapshot.commit().await.map_err(storage_error)?;
        let rows = payloads
            .iter()
            .map(|payload| decode(payload))
            .collect::<Result<Vec<_>, _>>()?;
        Ok((rows, total))
    }
}

fn parse_time(value: Option<&str>) -> Result<Option<OffsetDateTime>, GatewayError> {
    value
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(|value| {
            OffsetDateTime::parse(value, &Rfc3339)
                .map_err(|_| GatewayError::bad_request("Invalid RFC3339 audit time filter"))
        })
        .transpose()
}
