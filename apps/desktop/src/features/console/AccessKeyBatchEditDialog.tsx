import { Button, Dialog, Input, Notice } from "@neuro/ui";
import { useState } from "react";
import type {
  ConsoleAccessCatalog,
  ConsoleAccessKey,
} from "../../api/contracts";
import { AccessKeyGroupPicker } from "./AccessKeyGroupPicker";
import { validBatchKeyPatch } from "./accessKeyEditing";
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

function localTomorrowDate(): string {
  const date = new Date();
  date.setDate(date.getDate() + 1);
  return `${date.getFullYear()}-${String(date.getMonth() + 1).padStart(2, "0")}-${String(date.getDate()).padStart(2, "0")}`;
}

export function AccessKeyBatchEditDialog({
  open,
  keys,
  skippedRevokedCount: _skippedRevokedCount,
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
      (g) =>
        g.id.toLowerCase() === "default" || g.name.toLowerCase() === "default",
    );
    return {
      ...DEFAULT_BATCH_PATCH,
      accountGroupIds: def
        ? [def.id]
        : enabled.length === 1
          ? [enabled[0].id]
          : [],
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

  const tomorrow = localTomorrowDate();
  const unitLabel =
    limitedMode === "cash_prepaid"
      ? "USD"
      : limitedMode === "token_prepaid"
        ? "Tokens"
        : t("次", "reqs");
  const presets: [string, string][] =
    limitedMode === "cash_prepaid"
      ? [
          ["$5", "5"],
          ["$20", "20"],
          ["$100", "100"],
        ]
      : limitedMode === "token_prepaid"
        ? [
            ["100K", "100000"],
            ["1M", "1000000"],
            ["10M", "10000000"],
          ]
        : [
            ["1K", "1000"],
            ["5K", "5000"],
            ["50K", "50000"],
          ];

  return (
    <Dialog
      title={t(
        `批量编辑密钥（${keys.length} 个）`,
        `Batch edit keys (${keys.length})`,
      )}
      className="nt-key-dialog nt-key-dialog--structured u-modal--440"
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
          <div className="u-prefix-field nt-key-prefix-segments">
            <span className="u-prefix-field__label">
              {t("权益组", "Groups")}
            </span>
            <div
              className="nt-key-inline-radios"
              role="radiogroup"
              aria-label={t("批量权益组模式", "Batch group mode")}
            >
              {(
                [
                  ["keep", t("保持不变", "Keep")],
                  ["replace", t("统一替换", "Replace")],
                  ["append", t("在原组上追加", "Append")],
                ] as const
              ).map(([mode, label]) => (
                <label className="nt-key-radio-pill" key={mode}>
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

          <div className="u-prefix-field nt-key-prefix-segments">
            <span className="u-prefix-field__label">
              {t("有效期", "Validity")}
            </span>
            <div
              className="nt-key-inline-radios"
              role="radiogroup"
              aria-label={t("批量有效期策略", "Batch validity")}
            >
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
                <label className="nt-key-radio-pill" key={mode}>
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
          </div>

          {patch.expiryMode === "custom" ? (
            <label className="u-prefix-field">
              <span className="u-prefix-field__label">
                {t("到期日", "Expires")}
              </span>
              <input
                type="date"
                min={tomorrow}
                aria-label={t("批量自定义到期日期", "Batch custom expiry date")}
                value={
                  patch.customExpiresAt
                    ? patch.customExpiresAt.slice(0, 10)
                    : ""
                }
                onChange={(event) =>
                  update({
                    customExpiresAt: event.target.value
                      ? `${event.target.value}T23:59:59.999`
                      : "",
                  })
                }
              />
            </label>
          ) : null}

          <div className="u-prefix-field nt-key-prefix-segments">
            <span className="u-prefix-field__label">{t("限额", "Quota")}</span>
            <div
              className="nt-key-inline-radios"
              role="radiogroup"
              aria-label={t("批量额度模式", "Batch quota")}
            >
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
                <label className="nt-key-radio-pill" key={mode}>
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
          </div>

          {limitedMode ? (
            <div className="nt-key-quota-single-row">
              <div className="u-prefix-field nt-key-quota-capsule">
                <span className="u-prefix-field__label">
                  {t("额度", "Limit")}
                </span>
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
                      ? t("例如 10.00", "e.g. 10.00")
                      : limitedMode === "token_prepaid"
                        ? t("例如 1000000", "e.g. 1000000")
                        : t("例如 5000", "e.g. 5000")
                  }
                  value={patch.quotaLimit}
                  onChange={(event) =>
                    update({ quotaLimit: event.target.value })
                  }
                />
                <span className="nt-key-quota-unit-slot" aria-hidden="true">
                  {unitLabel}
                </span>
              </div>
              <div className="nt-key-quota-presets">
                {presets.map(([label, preset]) => (
                  <button
                    key={preset}
                    type="button"
                    className="nt-key-preset-btn"
                    onClick={() => update({ quotaLimit: preset })}
                  >
                    {label}
                  </button>
                ))}
              </div>
            </div>
          ) : null}

          {error ? <Notice tone="danger">{error}</Notice> : null}
        </div>

        <footer className="u-modal-footer u-modal-footer--end">
          <Button
            compact
            type="button"
            className="u-btn-52"
            disabled={busy}
            onClick={onClose}
          >
            {t("取消", "Cancel")}
          </Button>
          <Button
            compact
            variant="primary"
            type="submit"
            className="u-btn-52"
            loading={busy}
            disabled={busy || !valid}
          >
            {t("保存", "Save")}
          </Button>
        </footer>
      </form>
    </Dialog>
  );
}
