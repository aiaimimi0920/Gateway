import { Button, Dialog, Input, Notice } from "@neuro/ui";
import { useState } from "react";
import type {
  ConsoleAccessCatalog,
  ConsoleAccessKey,
} from "../../api/contracts";
import { AccessKeyGroupPicker } from "./AccessKeyGroupPicker";
import { validBatchKeyPatch } from "./accessKeyEditing";
import { accessKeyStatus } from "./accessKeyPresentation";
import type { AccessKeyBatchPatch, TranslateFn } from "./accessKeysTypes";
import { validKeyQuota } from "./accessKeyQuota";

const DEFAULT_BATCH_PATCH: AccessKeyBatchPatch = {
  groupMode: "keep",
  accountGroupIds: [],
  expiryMode: "keep",
  customExpiresAt: "",
  quotaMode: "keep",
  quotaLimit: "",
};

export function AccessKeyBatchDeleteDialog({
  open,
  keys,
  busy,
  error,
  onKeepInvalidOnly,
  onClose,
  onConfirm,
  t,
}: {
  open: boolean;
  keys: ConsoleAccessKey[];
  busy: boolean;
  error: string | null;
  onKeepInvalidOnly: () => void;
  onClose: () => void;
  onConfirm: () => void;
  t: TranslateFn;
}) {
  const activeKeys = keys.filter((key) => accessKeyStatus(key) === "active");
  const invalidKeys = keys.filter((key) => {
    const st = accessKeyStatus(key);
    return st === "expired" || st === "revoked";
  });

  return (
    <Dialog
      title={t(
        `批量删除 API Key（${keys.length} 个）`,
        `Batch delete API Keys (${keys.length})`,
      )}
      className="nt-key-dialog nt-key-dialog--structured"
      closeLabel={t("关闭", "Close")}
      busy={busy}
      open={open && keys.length > 0}
      onOpenChange={(next) => {
        if (!next && !busy) onClose();
      }}
    >
      <div className="nt-key-dialog__body nt-key-batch-body">
        {activeKeys.length > 0 ? (
          <Notice tone="warning">
            <div className="nt-key-batch-warning">
              <strong>
                {t(
                  `注意：所选项中包含 ${activeKeys.length} 个正在生效中的密钥！`,
                  `Warning: ${activeKeys.length} active key(s) are included!`,
                )}
              </strong>
              <span>
                {t(
                  "删除后正在使用这些密钥的客户端将立即报错中断；历史现金账单保留。",
                  "Clients using active keys will lose access immediately. Historical cash bills are retained.",
                )}
              </span>
              {invalidKeys.length > 0 ? (
                <Button
                  compact
                  type="button"
                  disabled={busy}
                  onClick={onKeepInvalidOnly}
                >
                  {t(
                    `剔除生效与停用项，仅保留 ${invalidKeys.length} 个已失效密钥`,
                    `Exclude active/disabled, keep ${invalidKeys.length} invalid key(s)`,
                  )}
                </Button>
              ) : null}
            </div>
          </Notice>
        ) : (
          <p className="nt-key-batch-note">
            {t(
              `即将永久删除所选 ${keys.length} 个密钥（不包含正在生效的密钥），删除后无法恢复；历史现金账单保留。`,
              `Permanently delete ${keys.length} selected key(s) (no active keys included). Historical cash bills are retained.`,
            )}
          </p>
        )}

        <ul className="nt-key-batch-preview" aria-label={t("待删除密钥预览", "Keys to delete")}>
          {keys.slice(0, 8).map((item) => (
            <li key={item.id}>
              <span>{item.displayName}</span>
              <code>{item.publicKeyPrefix}•••</code>
            </li>
          ))}
          {keys.length > 8 ? (
            <li className="is-more">
              {t(
                `…以及其余 ${keys.length - 8} 个密钥`,
                `…and ${keys.length - 8} more key(s)`,
              )}
            </li>
          ) : null}
        </ul>

        {error ? <Notice tone="danger">{error}</Notice> : null}
      </div>

      <footer className="nt-key-dialog__footer">
        <div className="n-dialog-actions">
          <Button type="button" disabled={busy} onClick={onClose}>
            {t("取消", "Cancel")}
          </Button>
          <Button
            variant="danger"
            type="button"
            loading={busy}
            disabled={busy || keys.length === 0}
            onClick={onConfirm}
          >
            {t(`确认删除 (${keys.length})`, `Delete (${keys.length})`)}
          </Button>
        </div>
      </footer>
    </Dialog>
  );
}

export function AccessKeyBatchEditDialog({
  open,
  keys,
  skippedRevokedCount,
  catalog,
  busy,
  error,
  onClose,
  onSave,
  t,
}: {
  open: boolean;
  keys: ConsoleAccessKey[];
  skippedRevokedCount: number;
  catalog: ConsoleAccessCatalog;
  busy: boolean;
  error: string | null;
  onClose: () => void;
  onSave: (patch: AccessKeyBatchPatch) => Promise<boolean>;
  t: TranslateFn;
}) {
  const [patch, setPatch] = useState<AccessKeyBatchPatch>(() => {
    const enabled = (catalog.accountGroups ?? []).filter((g) => g.enabled);
    const def = enabled.find(
      (g) => g.id.toLowerCase() === "default" || g.name.toLowerCase() === "default",
    );
    return {
      ...DEFAULT_BATCH_PATCH,
      accountGroupIds: def ? [def.id] : enabled.length === 1 ? [enabled[0].id] : [],
    };
  });

  const update = (next: Partial<AccessKeyBatchPatch>) =>
    setPatch((cur) => ({ ...cur, ...next }));

  const cashSupported = Boolean(catalog.cashQuotaSupported);
  const valid = validBatchKeyPatch(patch, catalog.accountGroups, cashSupported);
  const limitedMode =
    patch.quotaMode === "message_prepaid" ||
    patch.quotaMode === "token_prepaid" ||
    patch.quotaMode === "cash_prepaid"
      ? patch.quotaMode
      : null;

  const tomorrow = new Date(Date.now() + 86_400_000).toISOString().slice(0, 10);

  return (
    <Dialog
      title={t(
        `批量编辑密钥（${keys.length} 个）`,
        `Batch edit keys (${keys.length})`,
      )}
      className="nt-key-dialog nt-key-dialog--structured"
      closeLabel={t("关闭", "Close")}
      busy={busy}
      open={open && keys.length > 0}
      onOpenChange={(next) => {
        if (!next && !busy) onClose();
      }}
    >
      <form
        className="nt-key-editor"
        onSubmit={(event) => {
          event.preventDefault();
          if (!busy && valid) {
            void onSave(patch).then((ok) => {
              if (ok) onClose();
            });
          }
        }}
      >
        <div className="nt-key-dialog__body nt-key-batch-body">
          <p className="nt-key-batch-note">
            {skippedRevokedCount > 0
              ? t(
                  `已自动跳过 ${skippedRevokedCount} 个已吊销密钥；选择「保持不变」的字段将保留各密钥原有独立配置。`,
                  `Skipped ${skippedRevokedCount} revoked key(s). Fields left as "Keep" retain each key's existing setting.`,
                )
              : t(
                  "仅更新下方选择修改的字段；选择「保持不变」不会覆盖各密钥原有名称或已消耗余额。",
                  'Only opted-in fields are updated; "Keep" preserves each key\'s own name and consumed allowance.',
                )}
          </p>

          <div className="nt-key-field-stack">
            <span className="nt-key-field-label">{t("权益组绑定", "Entitlement groups")}</span>
            <div className="n-segmented nt-key-seg-grid" role="radiogroup" aria-label={t("批量权益组模式", "Batch group mode")}>
              {(
                [
                  ["keep", t("保持不变", "Keep")],
                  ["replace", t("统一替换", "Replace")],
                  ["append", t("在原组上追加", "Append")],
                ] as const
              ).map(([mode, label]) => (
                <label className="n-segment" key={mode}>
                  <input
                    type="radio"
                    name="batch-group-mode"
                    checked={patch.groupMode === mode}
                    onChange={() => update({ groupMode: mode })}
                  />
                  <span>{label}</span>
                </label>
              ))}
            </div>
            {patch.groupMode !== "keep" ? (
              <AccessKeyGroupPicker
                inline
                hideHeading
                groups={catalog.accountGroups}
                selected={patch.accountGroupIds}
                onChange={(accountGroupIds) => update({ accountGroupIds })}
                disabled={busy}
                t={t}
              />
            ) : null}
          </div>

          <div className="nt-key-field-stack">
            <span className="nt-key-field-label">{t("有效期策略", "Validity")}</span>
            <div className="n-segmented nt-key-seg-grid" role="radiogroup" aria-label={t("批量有效期策略", "Batch validity")}>
              {(
                [
                  ["keep", t("保持不变", "Keep")],
                  ["never", t("永不过期", "Never")],
                  ["7", t("7 天", "7d")],
                  ["30", t("30 天", "30d")],
                  ["90", t("90 天", "90d")],
                  ["custom", t("自定义", "Custom")],
                ] as const
              ).map(([mode, label]) => (
                <label className="n-segment" key={mode}>
                  <input
                    type="radio"
                    name="batch-expiry-mode"
                    checked={patch.expiryMode === mode}
                    onChange={() => update({ expiryMode: mode })}
                  />
                  <span>{label}</span>
                </label>
              ))}
            </div>
            {patch.expiryMode === "custom" ? (
              <Input
                type="date"
                min={tomorrow}
                aria-label={t("批量自定义到期日期", "Batch custom expiry date")}
                value={patch.customExpiresAt ? patch.customExpiresAt.slice(0, 10) : ""}
                onChange={(event) =>
                  update({
                    customExpiresAt: event.target.value
                      ? `${event.target.value}T23:59:59.999`
                      : "",
                  })
                }
              />
            ) : null}
          </div>

          <div className="nt-key-field-stack">
            <span className="nt-key-field-label">{t("额度限制", "Quota")}</span>
            <div className="n-segmented nt-key-seg-grid" role="radiogroup" aria-label={t("批量额度模式", "Batch quota")}>
              {(
                [
                  ["keep", t("保持不变", "Keep")],
                  ["unlimited", t("不限额", "Unlimited")],
                  ["message_prepaid", t("请求次数", "Requests")],
                  ["token_prepaid", t("Token 总量", "Tokens")],
                  ...(cashSupported
                    ? ([["cash_prepaid", t("金额上限", "USD")]] as const)
                    : []),
                ] as const
              ).map(([mode, label]) => (
                <label className="n-segment" key={mode}>
                  <input
                    type="radio"
                    name="batch-quota-mode"
                    checked={patch.quotaMode === mode}
                    onChange={() =>
                      update({
                        quotaMode: mode as AccessKeyBatchPatch["quotaMode"],
                        quotaLimit: "",
                      })
                    }
                  />
                  <span>{label}</span>
                </label>
              ))}
            </div>
            {limitedMode ? (
              <div className="nt-key-quota-input-row">
                <Input
                  type="number"
                  min="0"
                  step={limitedMode === "cash_prepaid" ? "0.000001" : "1"}
                  aria-label={t("批量额度上限", "Batch allowance limit")}
                  aria-invalid={
                    !validKeyQuota({
                      quotaMode: limitedMode,
                      quotaLimit: patch.quotaLimit,
                    })
                  }
                  placeholder={
                    limitedMode === "cash_prepaid"
                      ? t("输入金额上限 (USD)", "Max spend (USD)")
                      : limitedMode === "token_prepaid"
                        ? t("输入最大 Token 数", "Max tokens")
                        : t("输入最大请求次数", "Max requests")
                  }
                  value={patch.quotaLimit}
                  onChange={(event) => update({ quotaLimit: event.target.value })}
                />
                <span className="nt-key-quota-unit">
                  {limitedMode === "cash_prepaid"
                    ? "USD"
                    : limitedMode === "token_prepaid"
                      ? "Tokens"
                      : t("次", "reqs")}
                </span>
              </div>
            ) : null}
          </div>

          {error ? <Notice tone="danger">{error}</Notice> : null}
        </div>

        <footer className="nt-key-dialog__footer">
          <div className="n-dialog-actions">
            <Button type="button" disabled={busy} onClick={onClose}>
              {t("取消", "Cancel")}
            </Button>
            <Button
              variant="primary"
              type="submit"
              loading={busy}
              disabled={busy || !valid}
            >
              {t(`保存批量修改 (${keys.length})`, `Save changes (${keys.length})`)}
            </Button>
          </div>
        </footer>
      </form>
    </Dialog>
  );
}
