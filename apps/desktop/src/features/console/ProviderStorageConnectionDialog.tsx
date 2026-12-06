import { Button, Checkbox, Dialog, Input, Notice } from "@neuro/ui";
import { useId, useRef, useState } from "react";
import type { TranslateFn } from "./accountsLedgerTypes";
import { ProviderStorageSecrets } from "./ProviderStorageSecrets";
import { resolveProviderCardDialogFocus } from "./providerCardDialogFocus";
import {
  storageConnectionIdentity,
  storageSecretFields,
  validateStorageConnection,
  type StorageConnection,
  type StorageSecretChanges,
  type StorageTarget,
} from "./providerStorageConnection";

type Props = {
  providerLabel: string;
  target: StorageTarget;
  connection?: StorageConnection;
  defaultPath: string;
  configuredSecrets: readonly string[];
  disabled: boolean;
  onCancel: () => void;
  onSave: (connection: StorageConnection, secrets: StorageSecretChanges) => boolean;
  t: TranslateFn;
};

/** Only non-secret connection metadata enters the route JSON; auth stays in secret patches. */
export function ProviderStorageConnectionDialog({
  target,
  connection,
  defaultPath,
  configuredSecrets,
  disabled,
  onCancel,
  onSave,
  t,
}: Props) {
  const initial = connection ?? { type: "local" as const, path: defaultPath };
  const [draft, setDraft] = useState<StorageConnection>({ ...initial });
  const [secrets, setSecrets] = useState<StorageSecretChanges>({});
  const [error, setError] = useState("");
  const activeTabRef = useRef<HTMLButtonElement | null>(null);
  const errorId = useId();
  const submitting = useRef(false);
  const identityChanged = storageConnectionIdentity(draft) !== storageConnectionIdentity(connection);
  const title =
    target === "archive"
      ? t("归档连接", "Archive connection")
      : t("补号存储连接", "Refill storage connection");

  const switchProtocol = (type: StorageConnection["type"]) => {
    if (disabled || type === draft.type) return;
    setDraft(
      type === "local"
        ? { type, path: defaultPath }
        : type === "s3"
          ? { type, endpoint: "", bucket: "", region: "auto", prefix: "" }
          : { type, endpoint: "", directory: "", username: "" },
    );
    setSecrets({});
    setError("");
  };

  const update = (field: keyof StorageConnection, value: string) => {
    setDraft((current) => ({ ...current, [field]: value }));
    setError("");
  };

  const prefixCapsule = (
    field: keyof StorageConnection,
    shortLabel: string,
    ariaLabel: string,
    placeholder?: string,
  ) => (
    <label key={field} className="u-prefix-field nt-storage-capsule">
      <span className="u-prefix-field__label">{shortLabel}</span>
      <Input
        compact
        aria-label={ariaLabel}
        className="nt-storage-mono"
        value={String(draft[field] ?? "")}
        placeholder={placeholder}
        onChange={(event) => update(field, event.currentTarget.value)}
        autoComplete="off"
      />
    </label>
  );

  const save = () => {
    if (disabled || submitting.current) return;
    if (draft.type === "webdav" && secrets.password?.operation === "replace" && !draft.username?.trim()) {
      setError(t("WebDAV 密码需要同时填写用户名。", "A WebDAV password requires a username."));
      return;
    }
    const invalid = validateStorageConnection(draft);
    if (invalid) {
      setError(invalid);
      return;
    }
    if (
      identityChanged &&
      configuredSecrets.some(
        (field) =>
          storageSecretFields(draft.type).includes(field as keyof StorageSecretChanges) &&
          !secrets[field as keyof StorageSecretChanges],
      )
    ) {
      setError(
        t(
          "连接目标已变化，请替换或明确清除已有认证值，不能自动沿用。",
          "Connection identity changed. Replace or explicitly clear saved authentication.",
        ),
      );
      return;
    }
    submitting.current = true;
    try {
      if (onSave(draft, secrets)) onCancel();
    } finally {
      submitting.current = false;
    }
  };

  return (
    <Dialog
      open
      title={title}
      closeLabel={t("关闭", "Close")}
      className="nt-storage-connection u-modal--420"
      initialFocusRef={activeTabRef}
      resolveReturnFocus={resolveProviderCardDialogFocus}
      aria-describedby={error ? errorId : undefined}
      onOpenChange={(open) => {
        if (!open) onCancel();
      }}
    >
      <div
        className="u-modal-head-right u-segments"
        role="tablist"
        aria-label={t("存储协议", "Storage protocol")}
      >
        {(
          [
            ["local", t("本地", "Local")],
            ["webdav", "WebDAV"],
            ["s3", "S3"],
          ] as const
        ).map(([type, label]) => {
          const active = draft.type === type;
          return (
            <button
              key={type}
              ref={active ? activeTabRef : undefined}
              type="button"
              role="tab"
              aria-selected={active}
              disabled={disabled}
              onClick={() => switchProtocol(type)}
            >
              {label}
            </button>
          );
        })}
      </div>

      <form
        className="nt-storage-connection__form"
        onSubmit={(event) => {
          event.preventDefault();
          save();
        }}
      >
        <div className="nt-storage-connection__body">
          <fieldset
            disabled={disabled}
            className="nt-storage-connection__fields"
          >
            {draft.type === "local" ? (
              prefixCapsule("path", t("目录", "Dir"), t("目录路径", "Directory path"))
            ) : draft.type === "webdav" ? (
              <>
                {prefixCapsule("endpoint", "URL", t("服务地址", "Endpoint"), "https://")}
                <div className="nt-storage-grid-2">
                  {prefixCapsule("directory", t("目录", "Dir"), t("相对目录", "Relative directory"), "gateway")}
                  {prefixCapsule("username", t("用户", "User"), t("WebDAV 用户名", "WebDAV username"))}
                </div>
              </>
            ) : (
              <>
                {prefixCapsule("endpoint", "URL", t("服务地址", "Endpoint"), "https://")}
                <div className="nt-storage-grid-3">
                  {prefixCapsule("bucket", "Bucket", "Bucket")}
                  {prefixCapsule("region", "Region", "Region", "auto")}
                  {prefixCapsule("prefix", t("前缀", "Prefix"), t("对象前缀", "Object prefix"), "gateway")}
                </div>
              </>
            )}
          </fieldset>

          {draft.type !== "local" ? (
            <ProviderStorageSecrets
              type={draft.type}
              configured={configuredSecrets}
              changes={secrets}
              onChange={setSecrets}
              disabled={disabled}
              t={t}
            />
          ) : null}

          {draft.type !== "local" && draft.endpoint?.toLowerCase().startsWith("http:") ? (
            <Checkbox
              disabled={disabled}
              checked={draft.allow_insecure_http === true}
              label={t(
                "我理解 HTTP 会明文发送认证凭据和账号数据，仍允许此连接（建议 HTTPS）",
                "I understand HTTP sends authentication and account data unencrypted, and allow this connection (HTTPS recommended)",
              )}
              onChange={(event) => {
                const checked = event.currentTarget.checked;
                setDraft((current) => ({ ...current, allow_insecure_http: checked }));
              }}
            />
          ) : null}

          {identityChanged && configuredSecrets.length > 0 && draft.type !== "local" ? (
            <Notice tone="warning" role="note">
              {t("连接身份已改变，原认证不会自动沿用", "Connection identity changed; saved authentication is not automatically reused")}
            </Notice>
          ) : null}

          {error ? (
            <Notice id={errorId} tone="danger">
              {error}
            </Notice>
          ) : null}
        </div>

        <div className="u-modal-footer u-modal-footer--end nt-storage-connection__footer">
          <Button compact type="button" className="u-btn-52" onClick={onCancel}>
            {t("取消", "Cancel")}
          </Button>
          <Button compact variant="primary" type="submit" className="u-btn-52" disabled={disabled}>
            {t("保存", "Save")}
          </Button>
        </div>
      </form>
    </Dialog>
  );
}
