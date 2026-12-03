use super::*;

#[cfg(test)]
#[path = "summary_tests.rs"]
mod tests;

#[derive(Default)]
struct ProviderWindowAccumulator {
    total_requests: usize,
    success_count: usize,
    failure_count: usize,
}

#[derive(Default)]
struct ProviderStatsAccumulator {
    total_requests: usize,
    completed_count: usize,
    failed_count: usize,
    cancelled_count: usize,
    running_count: usize,
    last_request_at: Option<String>,
    /// UTC half-hour starts (`YYYY-MM-DDTHH:mm`) preserve chronological order.
    windows: BTreeMap<String, ProviderWindowAccumulator>,
    /// Keyed by upstream model name; empty for the per-model accumulators
    /// themselves so the nesting stays one level deep.
    models: BTreeMap<String, ProviderStatsAccumulator>,
}

#[derive(Debug, Clone)]
pub struct AuditSummarySample<'a> {
    pub status: &'a str,
    pub created_at: &'a str,
    pub provider_account_id: Option<&'a str>,
    pub endpoint_kind: &'a str,
    pub model: Option<&'a str>,
    pub error_code: Option<&'a str>,
    pub fallback_eligible: bool,
    pub credential_ref: Option<&'a str>,
}

impl ProviderStatsAccumulator {
    fn accumulate_sample(&mut self, sample: &AuditSummarySample<'_>) {
        self.accumulate_totals_sample(sample);
        if let Some(model) = sample.model.map(str::trim).filter(|v| !v.is_empty()) {
            self.models
                .entry(model.to_string())
                .or_default()
                .accumulate_totals_sample(sample);
        }
    }

    fn accumulate_totals_sample(&mut self, sample: &AuditSummarySample<'_>) {
        self.total_requests += 1;
        match sample.status {
            "completed" => self.completed_count += 1,
            "failed" => self.failed_count += 1,
            "cancelled" => self.cancelled_count += 1,
            "running" => self.running_count += 1,
            _ => {}
        }

        if self
            .last_request_at
            .as_deref()
            .is_none_or(|current| sample.created_at > current)
        {
            self.last_request_at = Some(sample.created_at.to_string());
        }

        if let Some(bucket_key) = half_hour_bucket_key(sample.created_at) {
            let window = self.windows.entry(bucket_key).or_default();
            window.total_requests += 1;
            match sample.status {
                "completed" => window.success_count += 1,
                "failed" => window.failure_count += 1,
                _ => {}
            }
        }
    }

    fn into_view(self, provider_account_id: String) -> GatewayRequestAuditProviderStatsView {
        GatewayRequestAuditProviderStatsView {
            provider_account_id,
            total_requests: self.total_requests,
            completed_count: self.completed_count,
            failed_count: self.failed_count,
            cancelled_count: self.cancelled_count,
            running_count: self.running_count,
            last_request_at: self.last_request_at,
            windows: window_views(&self.windows),
            models: self
                .models
                .into_iter()
                .map(|(model, accumulator)| accumulator.into_model_view(model))
                .collect(),
        }
    }

    fn into_model_view(self, model: String) -> GatewayRequestAuditProviderModelStatsView {
        GatewayRequestAuditProviderModelStatsView {
            model,
            total_requests: self.total_requests,
            completed_count: self.completed_count,
            failed_count: self.failed_count,
            cancelled_count: self.cancelled_count,
            running_count: self.running_count,
            last_request_at: self.last_request_at,
            windows: window_views(&self.windows),
        }
    }
}

pub async fn summarize_request_audits(
    pool: &PgPool,
    filters: &RequestAuditFilters,
) -> Result<GatewayRequestAuditSummaryView, GatewayError> {
    let rows = list_request_audits(pool, filters).await?;
    Ok(summarize_request_audit_rows(&rows))
}

pub fn summarize_request_audit_rows(
    rows: &[GatewayRequestAuditView],
) -> GatewayRequestAuditSummaryView {
    summarize_audit_samples(rows.iter().map(|row| {
        AuditSummarySample {
            status: row.status.as_str(),
            created_at: row.created_at.as_str(),
            provider_account_id: row.provider_account_id.as_deref(),
            endpoint_kind: row.endpoint_kind.as_str(),
            model: audit_row_model(row),
            error_code: route_trace_error_code(row.route_trace.as_ref()),
            fallback_eligible: route_trace_fallback_eligible(row.route_trace.as_ref()),
            credential_ref: row
                .route_trace
                .as_ref()
                .and_then(|trace| trace.get("realCredentialRef"))
                .and_then(Value::as_str),
        }
    }))
}

pub fn summarize_audit_samples<'a, I>(samples: I) -> GatewayRequestAuditSummaryView
where
    I: IntoIterator<Item = AuditSummarySample<'a>>,
{
    let mut by_status = BTreeMap::new();
    let mut by_provider_account = BTreeMap::new();
    let mut by_endpoint_kind = BTreeMap::new();
    let mut by_error_code = BTreeMap::new();

    let mut total_requests = 0;
    let mut completed_count = 0;
    let mut failed_count = 0;
    let mut cancelled_count = 0;
    let mut running_count = 0;
    let mut fallback_eligible_failures = 0;
    let mut fallback_exhausted_failures = 0;
    let mut provider_stats: BTreeMap<String, ProviderStatsAccumulator> = BTreeMap::new();
    let mut credential_stats: BTreeMap<(String, String), ProviderStatsAccumulator> =
        BTreeMap::new();

    for sample in samples {
        total_requests += 1;
        accumulate_bucket(&mut by_status, Some(sample.status));
        accumulate_bucket(&mut by_provider_account, sample.provider_account_id);
        accumulate_bucket(&mut by_endpoint_kind, Some(sample.endpoint_kind));
        accumulate_bucket(&mut by_error_code, sample.error_code);

        match sample.status {
            "completed" => completed_count += 1,
            "failed" => {
                failed_count += 1;
                if sample.fallback_eligible {
                    fallback_eligible_failures += 1;
                } else {
                    fallback_exhausted_failures += 1;
                }
            }
            "cancelled" => cancelled_count += 1,
            "running" => running_count += 1,
            _ => {}
        }

        if let Some(provider_account_id) = sample
            .provider_account_id
            .map(str::trim)
            .filter(|value| !value.is_empty())
        {
            provider_stats
                .entry(provider_account_id.to_string())
                .or_default()
                .accumulate_sample(&sample);
            // Missing attribution in older audits must never be guessed from pool size.
            if let Some(credential_ref) = sample
                .credential_ref
                .map(str::trim)
                .filter(|value| !value.is_empty())
            {
                credential_stats
                    .entry((provider_account_id.to_string(), credential_ref.to_string()))
                    .or_default()
                    .accumulate_sample(&sample);
            }
        }
    }

    let provider_accounts = provider_stats
        .into_iter()
        .map(|(provider_account_id, stats)| stats.into_view(provider_account_id))
        .collect();

    GatewayRequestAuditSummaryView {
        total_requests,
        completed_count,
        failed_count,
        cancelled_count,
        running_count,
        fallback_eligible_failures,
        fallback_exhausted_failures,
        by_status: into_summary_buckets(by_status),
        by_provider_account: into_summary_buckets(by_provider_account),
        by_endpoint_kind: into_summary_buckets(by_endpoint_kind),
        by_error_code: into_summary_buckets(by_error_code),
        provider_accounts,
        credentials: credential_stats
            .into_iter()
            .map(|((provider_account_id, credential_ref), stats)| {
                GatewayRequestAuditCredentialStatsView {
                    credential_ref,
                    stats: stats.into_view(provider_account_id),
                }
            })
            .collect(),
    }
}

fn route_trace_error_code(route_trace: Option<&Value>) -> Option<&str> {
    route_trace
        .and_then(|value| value.get("errorCode"))
        .and_then(Value::as_str)
}

fn route_trace_fallback_eligible(route_trace: Option<&Value>) -> bool {
    route_trace
        .and_then(|value| value.get("fallbackEligible"))
        .and_then(Value::as_bool)
        .unwrap_or(false)
}

/// The name the cost overview aggregates by, so audit stats and cost rows share
/// one key: the model the upstream was actually called with, falling back to
/// what the client asked for.
fn audit_row_model(row: &GatewayRequestAuditView) -> Option<&str> {
    [
        row.resolved_model.as_deref(),
        row.requested_model.as_deref(),
        row.model_alias.as_deref(),
    ]
    .into_iter()
    .flatten()
    .map(str::trim)
    .find(|value| !value.is_empty())
}

fn window_views(
    windows: &BTreeMap<String, ProviderWindowAccumulator>,
) -> Vec<GatewayRequestAuditProviderWindowView> {
    windows
        .iter()
        .map(
            |(bucket_key, window)| GatewayRequestAuditProviderWindowView {
                label: bucket_key
                    .rsplit('T')
                    .next()
                    .unwrap_or(bucket_key)
                    .to_string(),
                bucket_start: format!("{bucket_key}:00Z"),
                total_requests: window.total_requests,
                success_count: window.success_count,
                failure_count: window.failure_count,
            },
        )
        .collect()
}

/// Normalize offsets before bucketing; malformed dates must not invent traffic windows.
fn half_hour_bucket_key(created_at: &str) -> Option<String> {
    let timestamp = OffsetDateTime::parse(created_at.trim(), &Rfc3339)
        .ok()?
        .to_offset(time::UtcOffset::UTC);
    Some(format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}",
        timestamp.year(),
        u8::from(timestamp.month()),
        timestamp.day(),
        timestamp.hour(),
        timestamp.minute() / 30 * 30,
    ))
}
