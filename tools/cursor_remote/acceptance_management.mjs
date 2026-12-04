// Only the documented local key identity may be audited, revoked or recorded.
export function localAccessKeyId(value) {
  return typeof value === "string" &&
    /^local-ak-[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/.test(value)
    ? value : null;
}

export async function recoverAcceptanceKey(api, ownerId, displayName) {
  const { accessKeys } = await api("/v1/internal/gateway/access/catalog");
  const matches = accessKeys.filter((key) => key.ownerId === ownerId && key.displayName === displayName);
  if (matches.length === 0) return { id: null, status: "no_matching_key" };
  if (matches.length !== 1) return { id: null, status: "ambiguous_key" };
  const id = localAccessKeyId(matches[0].id);
  return { id, status: id ? "matched_key" : "invalid_key_identity" };
}

// An exception from a transport or parser may contain untrusted diagnostics.
const errorLabels = [
  "configuration_changed", "readonly_audit_failed", "local_key_missing", "local_key_invalid",
  "provider_mismatch", "exact_private_account_required", "route_revision_invalid",
  "fixture_baseline_invalid", "route_changed_before_send", "visual_fixture_failed",
  "invalid_protocol_endpoint", "protocol_response_too_large", "wrong_sse_content_type",
  "chat_missing_done", "wrong_json_content_type", "cursor_unproven_cache_details",
  "websocket_response_bound", "websocket_upstream_terminal_failure", "websocket_not_available",
  "metered_response_bound",
];

export function acceptanceErrorLabel(error) {
  if (error?.name === "TimeoutError") return "request_timeout";
  if (error?.code === "ERR_ASSERTION") return "acceptance_assertion_failed";
  return errorLabels.find((label) => label === error?.message) ?? "acceptance_failed";
}
