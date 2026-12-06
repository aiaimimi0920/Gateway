/**
 * Smart auto-incrementing default credential IDs (`<providerId>-<nextNumber>`)
 * for Add Account flows. Preserves user-edited custom names across provider switches.
 */
function escapeRegExp(value: string): string {
  return value.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
}

export function nextAutoCredentialId(
  providerId: string,
  existingIds: readonly string[],
): string {
  const normalizedProvider = providerId.trim();
  if (!normalizedProvider) {
    return "";
  }
  const taken = new Set(existingIds.map((entry) => entry.trim()).filter(Boolean));
  let index = 1;
  while (taken.has(`${normalizedProvider}-${index}`)) {
    index += 1;
  }
  return `${normalizedProvider}-${index}`;
}

export function isAutoCredentialIdForProvider(
  credentialId: string,
  providerId: string,
): boolean {
  const trimmedId = credentialId.trim();
  if (!trimmedId) {
    return true;
  }
  const trimmedProvider = providerId.trim();
  if (!trimmedProvider) {
    return false;
  }
  const pattern = new RegExp(`^${escapeRegExp(trimmedProvider)}-\\d+$`);
  return pattern.test(trimmedId);
}
