import { Input } from "@neuro/ui";
import type { StorageConnection, StorageSecretChanges, StorageSecretField } from "./providerStorageConnection";
import type { TranslateFn } from "./accountsLedgerTypes";

type Props = {
  type: StorageConnection["type"];
  configured: readonly string[];
  changes: StorageSecretChanges;
  onChange: (changes: StorageSecretChanges) => void;
  disabled: boolean;
  t: TranslateFn;
};

const fullLabels: Record<StorageSecretField, [string, string]> = {
  password: ["WebDAV 密码", "WebDAV password"],
  access_key_id: ["Access Key ID", "Access Key ID"],
  secret_access_key: ["Secret Access Key", "Secret Access Key"],
  session_token: ["Session Token（可选）", "Session token (optional)"],
};

const shortLabels: Record<StorageSecretField, [string, string]> = {
  password: ["密码", "Pass"],
  access_key_id: ["AK", "AK"],
  secret_access_key: ["SK", "SK"],
  session_token: ["Token", "Token"],
};

export function ProviderStorageSecrets({
  type,
  configured,
  changes,
  onChange,
  disabled,
  t,
}: Props) {
  const renderSecretCapsule = (field: StorageSecretField) => {
    const fullLabel = t(...fullLabels[field]);
    const isConfigured = configured.includes(field);
    return (
      <div className="u-prefix-field nt-storage-capsule" key={field}>
        <span className="u-prefix-field__label">{t(...shortLabels[field])}</span>
        <Input
          compact
          type="password"
          autoComplete="new-password"
          aria-label={fullLabel}
          className="nt-storage-mono"
          value={changes[field]?.operation === "replace" ? changes[field]?.value || "" : ""}
          placeholder={
            isConfigured && changes[field]?.operation !== "clear"
              ? t("已配置；留空保留", "Configured; leave blank to keep")
              : field === "session_token"
                ? t("选填（STS 临时凭证）", "Optional (STS)")
                : t("未配置", "Not configured")
          }
          onChange={(event) => {
            const value = event.currentTarget.value;
            const next = { ...changes };
            if (value) next[field] = { operation: "replace", value };
            else delete next[field];
            onChange(next);
          }}
        />
        {isConfigured ? (
          <label className="nt-storage-clear-check">
            <input
              type="checkbox"
              disabled={disabled}
              aria-label={`${fullLabel}：${t("清除已保存的认证值", "Clear saved authentication value")}`}
              checked={changes[field]?.operation === "clear"}
              onChange={(event) => {
                const next = { ...changes };
                if (event.currentTarget.checked) next[field] = { operation: "clear" };
                else delete next[field];
                onChange(next);
              }}
            />
            <span>{t("清除", "Clear")}</span>
          </label>
        ) : null}
      </div>
    );
  };

  return (
    <fieldset className="nt-storage-connection__secrets" disabled={disabled}>
      {type === "webdav" ? (
        renderSecretCapsule("password")
      ) : (
        <>
          <div className="nt-storage-grid-2">
            {renderSecretCapsule("access_key_id")}
            {renderSecretCapsule("secret_access_key")}
          </div>
          {renderSecretCapsule("session_token")}
        </>
      )}
    </fieldset>
  );
}
