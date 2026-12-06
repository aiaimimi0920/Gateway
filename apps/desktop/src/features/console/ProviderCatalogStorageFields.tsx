import { Checkbox, Input } from "@neuro/ui";
import type { Dispatch, SetStateAction } from "react";
import type { ProviderCatalogDraft } from "./providerCatalog";
import type { StorageConnection, StorageTarget } from "./providerStorageConnection";
import { CatalogField, type CatalogFieldsProps } from "./ProviderCatalogFields";

const STORAGE_MODES: ReadonlyArray<readonly [StorageConnection["type"], string, string]> = [
  ["local", "本地", "Local"],
  ["webdav", "WebDAV", "WebDAV"],
  ["s3", "S3", "S3"],
];

export function ProviderCatalogStorageFields({
  t,
  workflow,
  update,
  locked,
  draft,
  setDraft,
  target,
  onBack,
}: CatalogFieldsProps & {
  draft: ProviderCatalogDraft;
  setDraft: Dispatch<SetStateAction<ProviderCatalogDraft>>;
  target: StorageTarget;
  onBack(): void;
}) {
  const connection: StorageConnection = workflow[target] ?? { type: "local", path: "" };
  const set = (patch: Partial<StorageConnection>) =>
    update({ [target]: { ...connection, ...patch } });

  const switchStorageType = (nextType: StorageConnection["type"]) => {
    if (locked || nextType === connection.type) return;
    update({
      [target]: {
        type: nextType,
        ...(nextType === "s3" ? { region: "auto" } : {}),
      },
    });
    setDraft((current) => ({
      ...current,
      secrets: Object.fromEntries(
        Object.entries(current.secrets ?? {}).filter(
          ([key]) => !key.startsWith(`credential_${target}_connection/`),
        ),
      ),
    }));
  };

  const field = (
    key: keyof StorageConnection,
    shortLabel: string,
    ariaLabel: string,
    mono = false,
  ) => (
    <CatalogField name={shortLabel} key={key} mono={mono}>
      <Input
        compact
        aria-label={ariaLabel}
        disabled={locked}
        value={String(connection[key] ?? "")}
        onChange={(event) => {
          set({ [key]: event.target.value });
          if (["endpoint", "username", "bucket", "region"].includes(key)) {
            setDraft((current) => ({
              ...current,
              secrets: Object.fromEntries(
                Object.entries(current.secrets ?? {}).filter(
                  ([name]) => !name.startsWith(`credential_${target}_connection/`),
                ),
              ),
            }));
          }
        }}
      />
    </CatalogField>
  );

  const secret = (key: string, shortLabel: string, ariaLabel: string) => {
    const path = `credential_${target}_connection/${key}`;
    return (
      <CatalogField name={shortLabel} key={key} mono>
        <Input
          compact
          type="password"
          aria-label={ariaLabel}
          autoComplete="new-password"
          disabled={locked}
          value={draft.secrets?.[path] ?? ""}
          onChange={(event) =>
            setDraft((current) => ({
              ...current,
              secrets: { ...current.secrets, [path]: event.target.value },
            }))
          }
        />
      </CatalogField>
    );
  };

  return (
    <div className="nt-stack">
      <div className="nt-catalog-storage-head">
        <span className="nt-catalog-storage-title">
          {target === "storage"
            ? t("补号存储连接", "Refill storage")
            : t("归档连接", "Archive connection")}
        </span>
        <div style={{ display: "flex", alignItems: "center", gap: 6 }}>
          <div
            className="u-segments"
            role="group"
            aria-label={t("连接方式", "Connection type")}
          >
            {STORAGE_MODES.map(([mode, zh, en]) => (
              <button
                type="button"
                key={mode}
                disabled={locked}
                aria-pressed={connection.type === mode}
                onClick={() => switchStorageType(mode)}
              >
                {t(zh, en)}
              </button>
            ))}
          </div>
          <button type="button" className="nt-catalog-mini-btn" onClick={onBack}>
            {t("完成", "Done")}
          </button>
        </div>
      </div>

      <div className="nt-stack" style={{ gap: 6 }}>
        {connection.type === "local" ? (
          field("path", t("目录", "Dir"), t("目录路径", "Directory path"), true)
        ) : connection.type === "webdav" ? (
          <>
            {field("endpoint", "URL", t("服务地址", "Endpoint"), true)}
            <div className="nt-catalog-grid-2">
              {field("directory", t("目录", "Dir"), t("相对目录", "Relative directory"), true)}
              {field("username", t("用户", "User"), t("用户名", "Username"))}
            </div>
            {secret("password", t("密码", "Pass"), t("密码", "Password"))}
            <CatalogField name={t("允许 HTTP", "Allow HTTP")}>
              <Checkbox
                disabled={locked}
                checked={connection.allow_insecure_http === true}
                onChange={(event) => set({ allow_insecure_http: event.target.checked })}
              />
            </CatalogField>
          </>
        ) : (
          <>
            {field("endpoint", "URL", t("服务地址", "Endpoint"), true)}
            <div className="nt-catalog-test-topgrid">
              {field("bucket", "Bucket", "Bucket", true)}
              {field("region", "Region", "Region", true)}
              {field("prefix", t("前缀", "Prefix"), "Prefix", true)}
            </div>
            <div className="nt-catalog-grid-2">
              {secret("access_key_id", "AK", "Access Key ID")}
              {secret("secret_access_key", "SK", "Secret Key")}
            </div>
            {secret("session_token", "Token", "Session Token")}
            <CatalogField name={t("允许 HTTP", "Allow HTTP")}>
              <Checkbox
                disabled={locked}
                checked={connection.allow_insecure_http === true}
                onChange={(event) => set({ allow_insecure_http: event.target.checked })}
              />
            </CatalogField>
          </>
        )}
      </div>
    </div>
  );
}
