import { useUiLocale } from "../../i18n/UiLocaleProvider";
import type { BackupDestination } from "./gatewayBackupApi";
import { PrefixTextInput } from "./SettingsControls";

type FieldSpec = [
  key: string,
  shortLabel: [zh: string, en: string],
  fullLabel: [zh: string, en: string],
  secret?: boolean,
];

const fields: Record<BackupDestination["kind"], FieldSpec[]> = {
  webdav: [
    ["url", ["地址", "URL"], ["备份文件地址（HTTPS）", "Backup file URL (HTTPS)"]],
    ["username", ["用户", "User"], ["用户名", "Username"]],
    ["password", ["密码", "Pass"], ["密码", "Password"], true],
  ],
  s3: [
    ["endpoint", ["端点", "Endpoint"], ["服务地址（HTTPS）", "Endpoint URL (HTTPS)"]],
    ["region", ["区域", "Region"], ["区域", "Region"]],
    ["bucket", ["存储桶", "Bucket"], ["存储桶", "Bucket"]],
    ["key", ["路径", "Key"], ["备份文件路径", "Backup file path"]],
    ["accessKeyId", ["AK", "AK"], ["Access Key ID", "Access Key ID"]],
    ["secretAccessKey", ["SK", "SK"], ["Secret Access Key", "Secret Access Key"], true],
    ["sessionToken", ["Token", "Token"], ["Session Token（可选）", "Session Token (optional)"], true],
  ],
  github: [
    ["owner", ["所有者", "Owner"], ["仓库所有者", "Repository owner"]],
    ["repository", ["仓库", "Repo"], ["仓库名称", "Repository name"]],
    ["branch", ["分支", "Branch"], ["分支", "Branch"]],
    ["path", ["路径", "Path"], ["备份文件路径", "Backup file path"]],
    ["token", ["令牌", "Token"], ["访问令牌", "Access token"], true],
  ],
};

export function emptyDestination(kind: BackupDestination["kind"]): BackupDestination {
  return Object.fromEntries([
    ["kind", kind],
    ...fields[kind].map(([key]) => [
      key,
      key === "branch" ? "main" : key === "region" ? "us-east-1" : "",
    ]),
  ]) as BackupDestination;
}

export function BackupDestinationForm({
  value,
  disabled,
  onChange,
}: {
  value: BackupDestination;
  disabled: boolean;
  onChange: (value: BackupDestination) => void;
}) {
  const { t } = useUiLocale();
  return (
    <div className="nt-backup-dialog-fields">
      {fields[value.kind].map(([key, shortLabel, fullLabel, secret]) => (
        <PrefixTextInput
          key={key}
          label={t(...shortLabel)}
          ariaLabel={t(...fullLabel)}
          secret={Boolean(secret)}
          value={value[key] ?? ""}
          disabled={disabled}
          maxLength={secret ? 8192 : 4096}
          onChange={(next) => onChange({ ...value, [key]: next })}
        />
      ))}
    </div>
  );
}
