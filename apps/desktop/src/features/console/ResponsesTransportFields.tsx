import type { TranslateFn } from "./accountsLedgerTypes";
import { RESPONSE_FEATURES, type TransportEdit, type TransportPolicy } from "./responsesTransportPolicy";

type Props = {
  policy: TransportPolicy;
  disabled: boolean;
  onChange: (edit: TransportEdit) => void;
  t: TranslateFn;
};

/** Reuse the provider draft, revision conflict and protected secret workflow. */
export function ResponsesTransportFields({ policy, disabled, onChange, t }: Props) {
  return (
    <details className="nt-responses-transport">
      <summary>{t("Responses 传输", "Responses transport")}</summary>
      <p>{t("仅在确认上游和账号支持后启用。继承会移除该字段并遵循进程配置，默认关闭。",
        "Enable only after verifying endpoint and account support. Inherit removes the field and follows the process setting, which defaults to off.")}</p>
      {RESPONSE_FEATURES.map(feature => {
        const label = feature === "responses_zstd" ? t("上游 Zstd", "Upstream Zstd") : t("WS 自动续接", "WS auto continuation");
        const value = policy[feature];
        const stale = value !== "off" && value !== "inherit" && value !== policy.target;
        return <label key={feature} className="u-prefix-field nt-pool-capsule--28">
          <span className="u-prefix-field__label">{label}</span>
          <select aria-label={label} value={value} disabled={disabled}
            onChange={event => {
              const next = event.currentTarget.value;
              if (next === "off" || next === "inherit" || next === policy.target) {
                onChange({ feature, value: next });
              }
            }}>
            <option value="inherit">{t("继承", "Inherit")}</option>
            <option value="off">{t("关闭", "Off")}</option>
            {stale && <option value={value} disabled>{value} · {t("不匹配", "Mismatch")}</option>}
            {policy.target && <option value={policy.target}>{policy.target === "openai" ? "OpenAI API" : "Codex"}</option>}
          </select>
        </label>;
      })}
    </details>
  );
}
