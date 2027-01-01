import type { ConsoleRequestAudit } from "../../api/contracts";
import type { TranslateFn } from "./operations-contracts";

const object = (value: unknown): Record<string, unknown> =>
  value !== null && typeof value === "object" && !Array.isArray(value)
    ? (value as Record<string, unknown>)
    : {};
const text = (value: unknown) =>
  typeof value === "string" && value.trim() ? value : null;

export type RejectedCandidateOrigin = {
  provider: string;
  account: string | null;
  stage: string | null;
  reason: string;
};

export type RequestOrigin = {
  provider: string | null;
  providerId: string | null;
  account: string | null;
  code: string | null;
  failureClass: string | null;
  terminationReason: string | null;
  networkCategory: string | null;
  authoritySource: string | null;
  routeRevision: string | null;
  projectionVersion: string | null;
  attemptCount: number | null;
  attempts: string[];
  noSend: boolean;
  rejected: RejectedCandidateOrigin[];
};

/** Recorded failures and skipped candidates are separate facts; never guess from model names. */
export function requestOrigin(row: ConsoleRequestAudit): RequestOrigin {
  const trace = object(row.routeTrace);
  const selected = object(trace.selectedCandidate);
  const rejected = (
    Array.isArray(trace.rejectedCandidates) ? trace.rejectedCandidates : []
  )
    .slice(0, 100)
    .flatMap((value) => {
      const candidate = object(value);
      const provider =
        text(candidate.providerLabel) ?? text(candidate.providerAccountId);
      const reason = text(candidate.reason);
      return provider && reason
        ? [
            {
              provider,
              account: text(candidate.realCredentialRef),
              stage: text(candidate.stage),
              reason,
            },
          ]
        : [];
    });
  const providerId = text(selected.providerAccountId) ?? row.providerAccountId;
  const provider =
    text(selected.providerLabel) ??
    text(selected.label) ??
    text(trace.providerLabel) ??
    providerId;
  const attemptCount =
    typeof trace.routeAttemptCount === "number" &&
    Number.isFinite(trace.routeAttemptCount)
      ? trace.routeAttemptCount
      : null;
  return {
    provider:
      provider ??
      (rejected.length
        ? [...new Set(rejected.map((candidate) => candidate.provider))].join(
            " / ",
          )
        : null),
    providerId,
    account: text(trace.realCredentialRef) ?? text(selected.realCredentialRef),
    code: text(trace.errorCode),
    failureClass: text(trace.failureClass),
    terminationReason: text(trace.terminationReason),
    networkCategory: text(trace.networkCategory),
    authoritySource: text(trace.authoritySource),
    routeRevision: text(trace.routeRevision),
    projectionVersion: text(trace.projectionVersion),
    attemptCount,
    attempts: Array.isArray(trace.attemptedProviderIds)
      ? trace.attemptedProviderIds
          .filter((id): id is string => typeof id === "string")
          .slice(0, 100)
      : [],
    noSend: attemptCount === 0,
    rejected,
  };
}

export function rejectionReason(reason: string, t: TranslateFn) {
  const labels: Record<string, [string, string]> = {
    upstream_balance_unavailable: ["账号余额被限制", "Account balance restricted"],
    upstream_credential_unavailable: ["账号暂不可用", "Account unavailable"],
    oauth_reauthorization_required: [
      "账号需要重新授权",
      "Account requires reauthorization",
    ],
    site_health_route_restricted: ["站点健康策略限制", "Site health restricted"],
    model_circuit_open: ["账号模型熔断", "Account model circuit open"],
    admission_rejected: ["发送前校验失败", "Pre-send admission rejected"],
    account_disabled: ["账号已停用", "Account disabled"],
    credential_inactive: ["账号认证已停用", "Credential inactive"],
    discovery_required: ["账号尚未完成发现", "Account discovery required"],
    model_not_supported: ["账号未配置此模型", "Model not configured for account"],
    credential_auth_policy: [
      "账号不符合认证策略",
      "Account excluded by authentication policy",
    ],
    temporarily_unavailable: ["账号被临时限制", "Account temporarily restricted"],
    credential_model_unavailable: [
      "账号模型被临时限制",
      "Account model temporarily restricted",
    ],
    access_balance_exhausted: ["访问密钥额度不足", "Access key balance exhausted"],
    provider_not_found: ["服务商记录缺失", "Provider record missing"],
    provider_payload_missing: ["服务商配置缺失", "Provider payload missing"],
    provider_cooling: ["服务商冷却中", "Provider cooling"],
    credential_cooling: ["凭据冷却中", "Credential cooling"],
    credential_token_expired: ["凭据令牌已过期", "Credential token expired"],
    protocol_not_supported: ["所需协议不支持", "Protocol not supported"],
    upstream_client_restricted: ["上游客户端接入受限", "Upstream client restricted"],
    account_group_restricted: ["权益组未包含此账号", "Excluded by entitlement group"],
    provider_catalog_not_synced: ["模型能力目录未同步", "Capability catalog unsynced"],
    config_publication_inconsistent: ["配置发布/缓存不一致", "Config publication mismatch"],
  };
  return labels[reason] ? t(...labels[reason]) : reason;
}

export function rejectionStageLabel(stage: string, t: TranslateFn) {
  const labels: Record<string, [string, string]> = {
    access_projection: ["访问目录", "Access catalog"],
    access_balance: ["余额检查", "Balance"],
    provider_status: ["服务商状态", "Provider status"],
    credential_pool: ["凭据池", "Credential pool"],
    credential_filter: ["模型过滤", "Model filter"],
    protocol_resolution: ["协议匹配", "Protocol"],
    account_group: ["权益组", "Entitlement group"],
    model_health: ["模型健康", "Model health"],
    route_config_selection: ["路由筛选", "Route selection"],
  };
  return labels[stage] ? t(...labels[stage]) : stage;
}

function knownFailureLabel(origin: RequestOrigin, t: TranslateFn): string | null {
  if (origin.terminationReason === "deadline") {
    return t("请求超时", "Deadline exceeded");
  }
  if (
    origin.terminationReason === "caller_cancelled" ||
    origin.terminationReason === "cancelled"
  ) {
    return t("已取消", "Cancelled");
  }
  const byClass: Record<string, [string, string]> = {
    rate_limited: ["速率限制", "Rate limited"],
    quota_exhausted: ["额度耗尽", "Quota exhausted"],
    credential_invalid: ["凭据无效", "Invalid credential"],
    credential_expired: ["凭据过期", "Credential expired"],
    model_unsupported: ["模型不支持", "Model unsupported"],
    content_rejected: ["内容被拒", "Content rejected"],
    client_request_invalid: ["请求参数错误", "Invalid request"],
    gateway_protocol_error: ["协议错误", "Protocol error"],
    provider_transient: ["上游暂不可用", "Upstream unavailable"],
  };
  if (origin.failureClass && byClass[origin.failureClass]) {
    return t(...byClass[origin.failureClass]);
  }
  const byCode: Record<string, [string, string]> = {
    access_key_not_authorized: ["密钥未授权模型", "Model not authorized for key"],
    provider_catalog_not_synced: ["能力目录未同步", "Capability catalog unsynced"],
    access_balance_exhausted: ["访问额度不足", "Access balance exhausted"],
    credential_token_expired: ["凭据已过期", "Credential expired"],
    authorized_candidates_disabled: ["已授权账号已停用", "Authorized accounts disabled"],
    authorized_candidates_cooling: ["已授权账号冷却中", "Authorized accounts cooling"],
    protocol_not_supported: ["协议不支持", "Protocol unsupported"],
    upstream_client_restricted: ["上游接入受限", "Upstream client restricted"],
    config_publication_inconsistent: ["配置版本不一致", "Config version mismatch"],
    access_candidates_exhausted: ["无可用访问候选", "No available access candidates"],
    authorized_candidates_unavailable: ["无可用账号", "No available account"],
    rate_limit_exceeded: ["速率限制", "Rate limited"],
    too_many_requests: ["速率限制", "Rate limited"],
    insufficient_quota: ["额度耗尽", "Quota exhausted"],
    insufficient_balance: ["余额不足", "Insufficient balance"],
    prepaid_balance_insufficient: ["余额不足", "Insufficient balance"],
    stream_failed: ["流传输中断", "Stream interrupted"],
    upstream_timeout: ["上游超时", "Upstream timeout"],
    timeout: ["上游超时", "Upstream timeout"],
  };
  if (origin.code && byCode[origin.code]) {
    return t(...byCode[origin.code]);
  }
  return null;
}

/** Concise single-line failure label derived strictly from audited status, code, and summary. */
export function compactFailureSummary(
  row: ConsoleRequestAudit,
  origin: RequestOrigin,
  t: TranslateFn,
): string {
  const cleanSummary = row.errorSummary?.replace(/\s+/g, " ").trim() || null;
  const known = knownFailureLabel(origin, t);
  if (origin.noSend) {
    const distinctReasons = [
      ...new Set(origin.rejected.map((item) => item.reason)),
    ];
    const singleSkipReason =
      distinctReasons.length === 1
        ? rejectionReason(distinctReasons[0], t)
        : null;
    const reason = known ?? singleSkipReason ?? cleanSummary ?? origin.code;
    return reason
      ? `${t("未发送", "Not sent")} · ${reason}`
      : t("未发送", "Not sent");
  }
  const fallbackCode =
    origin.code === "upstream_failed"
      ? t("上游错误", "Upstream error")
      : origin.code;
  const reason = known ?? cleanSummary ?? fallbackCode;
  if (row.upstreamStatus !== null) {
    const codeText = String(row.upstreamStatus);
    if (!reason) return `HTTP ${codeText}`;
    return /^(?:HTTP\s+)?\d{3}\b/i.test(reason) && reason.includes(codeText)
      ? reason
      : `${codeText} ${reason}`;
  }
  return reason ?? t("失败", "Failed");
}
