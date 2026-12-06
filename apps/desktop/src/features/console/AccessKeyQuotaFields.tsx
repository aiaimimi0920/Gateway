import { Input } from "@neuro/ui";
import { useId } from "react";
import type { ConsoleAccessKeyBalance } from "../../api/contracts";
import type { AccessKeyDraft, TranslateFn } from "./accessKeysTypes";
import { cashRemaining, formatCashMicros } from "./cashAmount";
import { validKeyQuota } from "./accessKeyQuota";

export function AccessKeyQuotaFields({
  draft,
  onChange,
  balance,
  cashQuotaSupported = false,
  t,
}: {
  draft: AccessKeyDraft;
  onChange(value: Partial<AccessKeyDraft>): void;
  balance?: ConsoleAccessKeyBalance;
  cashQuotaSupported?: boolean;
  t: TranslateFn;
}) {
  const id = useId();
  const limited =
    draft.quotaMode === "message_prepaid" ||
    draft.quotaMode === "token_prepaid" ||
    draft.quotaMode === "cash_prepaid";
  const token = draft.quotaMode === "token_prepaid";
  const cash = draft.quotaMode === "cash_prepaid";
  const total = token ? balance?.totalTokens : balance?.totalMessages;
  const remaining = token
    ? balance?.remainingTokens
    : balance?.remainingMessages;

  const selectMode = (nextMode: AccessKeyDraft["quotaMode"]) => {
    onChange({
      quotaMode: nextMode,
      // Switching units never silently turns a token count into dollars.
      quotaLimit:
        nextMode === "cash_prepaid"
          ? balance?.cash
            ? formatCashMicros(balance.cash.totalMicros)
            : ""
          : nextMode === "token_prepaid"
            ? balance?.totalTokens == null
              ? ""
              : String(balance.totalTokens)
            : nextMode === "message_prepaid"
              ? balance?.totalMessages == null
                ? ""
                : String(balance.totalMessages)
              : "",
    });
  };

  const modes: {
    value: AccessKeyDraft["quotaMode"];
    label: string;
    disabled?: boolean;
  }[] = [
    ...(draft.quotaMode === "unchanged"
      ? [
          {
            value: "unchanged" as const,
            label: t("保持现有额度", "Keep current"),
          },
        ]
      : []),
    { value: "unlimited", label: t("不限额", "Unlimited") },
    { value: "message_prepaid", label: t("请求次数", "Requests") },
    { value: "token_prepaid", label: t("Token 总量", "Tokens") },
    ...(cashQuotaSupported || cash
      ? [
          {
            value: "cash_prepaid" as const,
            label: t("金额上限", "Total spend"),
            disabled: !cashQuotaSupported,
          },
        ]
      : []),
  ];

  const presets: [string, string][] = cash
    ? [
        ["$5", "5"],
        ["$20", "20"],
        ["$100", "100"],
      ]
    : token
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

  const unitLabel = cash ? "USD" : token ? "Tokens" : t("次", "reqs");

  const usageSummary =
    limited && cash && balance?.cash
      ? t(
          `已结算 ${formatCashMicros(balance.cash.spentMicros)} · 预占 ${formatCashMicros(balance.cash.reservedMicros)} · 可用 ${formatCashMicros(cashRemaining(balance.cash))} USD`,
          `Settled ${formatCashMicros(balance.cash.spentMicros)} · Reserved ${formatCashMicros(balance.cash.reservedMicros)} · Available ${formatCashMicros(cashRemaining(balance.cash))} USD`,
        )
      : limited && !cash && total != null && remaining != null
        ? t(
            `已用 ${Math.max(0, total - remaining).toLocaleString()} · 剩余 ${remaining.toLocaleString()}`,
            `Used ${Math.max(0, total - remaining).toLocaleString()} · Remaining ${remaining.toLocaleString()}`,
          )
        : null;

  return (
    <div className="nt-key-quota-group">
      <div className="u-prefix-field nt-key-prefix-segments">
        <span className="u-prefix-field__label">{t("限额", "Quota")}</span>
        <div
          className="nt-key-inline-radios"
          role="radiogroup"
          aria-label={t("额度限制", "Quota")}
        >
          {modes.map((option) => (
            <label className="nt-key-radio-pill" key={option.value}>
              <input
                type="radio"
                name={`${id}-quota-mode`}
                value={option.value}
                checked={draft.quotaMode === option.value}
                disabled={option.disabled}
                onChange={() => selectMode(option.value)}
              />
              <span>{option.label}</span>
            </label>
          ))}
        </div>
      </div>

      {limited ? (
        <div className="nt-key-quota-single-row">
          <div className="u-prefix-field nt-key-quota-capsule">
            <span className="u-prefix-field__label">{t("额度", "Limit")}</span>
            <Input
              aria-label={
                cash
                  ? t("总花费（USD）", "Total spend (USD)")
                  : token
                    ? t("总 Token 额度", "Total token allowance")
                    : t("总请求次数", "Total request allowance")
              }
              aria-describedby={usageSummary ? `${id}-usage` : undefined}
              type="number"
              aria-invalid={!validKeyQuota(draft)}
              min="0"
              max={
                cash
                  ? Number.MAX_SAFE_INTEGER / 1_000_000
                  : Number.MAX_SAFE_INTEGER
              }
              step={cash ? "0.000001" : "1"}
              required
              placeholder={
                cash
                  ? t("例如 10.00", "e.g. 10.00")
                  : token
                    ? t("例如 1000000", "e.g. 1000000")
                    : t("例如 5000", "e.g. 5000")
              }
              value={draft.quotaLimit}
              onChange={(event) => onChange({ quotaLimit: event.target.value })}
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
                onClick={() => onChange({ quotaLimit: preset })}
              >
                {label}
              </button>
            ))}
          </div>
        </div>
      ) : null}

      {usageSummary ? (
        <small id={`${id}-usage`} className="nt-key-quota-usage">
          {usageSummary}
        </small>
      ) : null}
    </div>
  );
}
