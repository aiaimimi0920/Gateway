import { z } from "zod";
import { createGatewayApiClient } from "../../api/client";
import type { GatewayHostAdapter } from "../../platform/types";

export type BackupDestination = { kind: "webdav" | "s3" | "github" } & Record<string, string>;
const destination = z.record(z.string(), z.string()).and(z.object({ kind: z.enum(["webdav", "s3", "github"]) }));
const preview = z.object({ createdAt: z.string(), files: z.number(), providers: z.number(), accounts: z.number(), replacesAccessKeysAndBalances: z.literal(true) });
export type BackupPreview = z.infer<typeof preview>;
const result = z.object({
  destination: destination.nullable().optional(), pending: z.boolean().optional(), revision: z.string().optional(),
  preview: preview.optional(), content: z.string().max(45 * 1024 * 1024).optional(),
  fileName: z.literal("gateway-backup.ngbk").optional(), remoteRevision: z.string().optional(),
  saved: z.boolean().optional(), uploaded: z.boolean().optional(),
});
export function gatewayBackupApi(host: GatewayHostAdapter) {
  const client = createGatewayApiClient({ host });
  return async (action: Record<string, unknown>, managementToken: string, secretGrant: string, signal: AbortSignal) => {
    const controller = new AbortController();
    const abort = () => controller.abort();
    if (signal.aborted) abort(); else signal.addEventListener("abort", abort, { once: true });
    const timer = setTimeout(abort, 180_000);
    try {
      return await client.request("/v1/internal/gateway/console/backup", result, {
        method: "POST", body: action, managementToken, secretGrant, signal: controller.signal,
      });
    } finally { clearTimeout(timer); signal.removeEventListener("abort", abort); }
  };
}

export async function readBackupFile(file: File): Promise<string> {
  if (file.size > 32 * 1024 * 1024 + 52) throw new Error("备份文件超过 32 MiB 限制。");
  const bytes = new Uint8Array(await file.arrayBuffer());
  let binary = "";
  for (let offset = 0; offset < bytes.length; offset += 8192) binary += String.fromCharCode(...bytes.subarray(offset, offset + 8192));
  return btoa(binary);
}
export function saveBackupFile(content: string) {
  const bytes = Uint8Array.from(atob(content), value => value.charCodeAt(0));
  const url = URL.createObjectURL(new Blob([bytes], { type: "application/octet-stream" }));
  const anchor = document.createElement("a"); anchor.href = url; anchor.download = "gateway-backup.ngbk";
  document.body.appendChild(anchor); anchor.click(); anchor.remove();
  setTimeout(() => URL.revokeObjectURL(url), 1000);
}

function isValidHttpsUrl(raw: string, requireFilePath = false): boolean {
  try {
    const parsed = new URL(raw.trim());
    if (parsed.protocol !== "https:" || !parsed.hostname || parsed.username || parsed.password || /[?#]/.test(parsed.href)) {
      return false;
    }
    if (requireFilePath && (parsed.pathname.length <= 1 || parsed.pathname.endsWith("/"))) {
      return false;
    }
    return true;
  } catch {
    return false;
  }
}

export function validateBackupDestination(
  value: BackupDestination,
): [zh: string, en: string] | null {
  if (value.kind === "webdav") {
    if (!value.url?.trim()) {
      return ["请填写 WebDAV 备份文件地址（HTTPS）。", "Enter the WebDAV backup file URL (HTTPS)."];
    }
    if (!isValidHttpsUrl(value.url, true)) {
      return ["WebDAV 地址需为包含备份文件路径的有效 HTTPS URL。", "WebDAV URL must be a valid HTTPS URL pointing to a backup file."];
    }
    if (!value.username?.trim() || !value.password) {
      return ["请完整填写 WebDAV 用户名与密码。", "Enter both WebDAV username and password."];
    }
    return null;
  }
  if (value.kind === "s3") {
    if (!value.endpoint?.trim()) {
      return ["请填写 S3 服务地址（HTTPS）。", "Enter the S3 endpoint URL (HTTPS)."];
    }
    if (!isValidHttpsUrl(value.endpoint, false)) {
      return ["S3 服务地址必须为有效的 HTTPS URL。", "S3 endpoint must be a valid HTTPS URL."];
    }
    if (!value.region?.trim() || !value.bucket?.trim() || !value.key?.trim()) {
      return ["请完整填写 S3 区域、存储桶与备份文件路径。", "Enter S3 region, bucket, and backup object key."];
    }
    if (!value.accessKeyId?.trim() || !value.secretAccessKey) {
      return ["请完整填写 S3 Access Key ID 与 Secret Access Key。", "Enter both S3 Access Key ID and Secret Access Key."];
    }
    return null;
  }
  if (
    !value.owner?.trim() ||
    !value.repository?.trim() ||
    !value.branch?.trim() ||
    !value.path?.trim() ||
    !value.token?.trim()
  ) {
    return ["请完整填写 GitHub 仓库所有者、仓库名、分支、路径与访问令牌。", "Enter GitHub owner, repository, branch, path, and access token."];
  }
  return null;
}
