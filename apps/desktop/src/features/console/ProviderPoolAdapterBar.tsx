import type { ReactNode } from "react";
import type { AccountsLedgerPilotSection, TranslateFn } from "./accountsLedgerTypes";
import { SPECIAL_ADAPTERS, specialAdapterForPreset } from "./providerSpecialAdapters";
import { REQUEST_CLIENT_PROFILES, type RequestClientProfile } from "./requestClientProfile";
import type { TransportEdit } from "./responsesTransportPolicy";
import { ResponsesTransportFields } from "./ResponsesTransportFields";

type Props = {
  section: AccountsLedgerPilotSection;
  showReadonlyUrl: boolean;
  disabled: boolean;
  onUpdateClientProfile?: (providerId: string, value: RequestClientProfile) => void;
  onUpdateResponsesTransport?: (providerId: string, edit: TransportEdit) => void;
  settings?: ReactNode;
  t: TranslateFn;
};

function resolveCallAdapterLabel(section: AccountsLedgerPilotSection, hasSpecial: boolean, t: TranslateFn): string {
  if (hasSpecial) return t("专用通道", "Specialized");
  if (
    section.providerPreset === "chatgpt-codex-oauth-official-api" ||
    section.protocolProfile?.includes("responses")
  ) {
    return "Responses";
  }
  if (section.adapter === "anthropic_compatible" || section.protocolProfile === "anthropic") {
    return "Anthropic";
  }
  if (section.adapter === "gemini_api_compatible" || section.protocolProfile === "gemini_api") {
    return "Gemini API";
  }
  if (section.adapter === "cohere_compatible" || section.protocolProfile === "cohere") {
    return "Cohere";
  }
  return "OpenAI API";
}

/** V2 compact 3-layer adapter bar ([调用 | 指纹 | 专用]) inside Provider Settings. */
export function ProviderPoolAdapterBar({
  section,
  showReadonlyUrl,
  disabled,
  onUpdateClientProfile,
  onUpdateResponsesTransport,
  settings,
  t,
}: Props) {
  const specialKey = specialAdapterForPreset(section.providerPreset);
  const callLabel = resolveCallAdapterLabel(section, specialKey !== null, t);
  const specialLabel = specialKey
    ? t(SPECIAL_ADAPTERS[specialKey][0], SPECIAL_ADAPTERS[specialKey][1])
    : t("无", "None");
  const profile = section.requestClientProfile ?? "auto";
  const managedClient = profile === "session" || profile === "antigravity" || specialKey !== null;
  const lockedClientValue =
    profile === "antigravity"
      ? "antigravity"
      : profile === "session" || specialKey !== null
        ? "session"
        : profile;
  const lockedClientLabel =
    lockedClientValue === "antigravity"
      ? "Antigravity"
      : lockedClientValue === "session"
        ? t("站点会话", "Site session")
        : t("自动", "Auto");

  return (
    <section
      className="nt-provider-lifecycle__group nt-pool-card nt-pool-card--adapters"
      aria-label={t("连接与适配器", "Connection & adapters")}
    >
      {showReadonlyUrl && section.baseUrl ? (
        <div className="u-prefix-field nt-pool-capsule--28">
          <span className="u-prefix-field__label">URL</span>
          <span className="nt-pool-capsule-val" title={section.baseUrl}>
            {section.baseUrl}
          </span>
        </div>
      ) : null}

      <div className="nt-pool-grid-3">
        <div className="u-prefix-field nt-pool-capsule--26">
          <span className="u-prefix-field__label">{t("调用", "Call")}</span>
          <span className="nt-pool-capsule-val" title={callLabel}>
            {callLabel}
          </span>
        </div>

        <label className="u-prefix-field nt-pool-capsule--26">
          <span className="u-prefix-field__label">{t("指纹", "Client")}</span>
          {onUpdateClientProfile && !managedClient ? (
            <select
              aria-label={t("客户端", "Client")}
              value={profile}
              disabled={disabled}
              onChange={(event) => {
                const next = event.currentTarget.value as RequestClientProfile;
                if (REQUEST_CLIENT_PROFILES.includes(next)) {
                  onUpdateClientProfile(section.providerId, next);
                }
              }}
            >
              {REQUEST_CLIENT_PROFILES.map((item) => (
                <option key={item} value={item}>
                  {item === "auto"
                    ? t("自动", "Auto")
                    : item === "codex_cli"
                      ? "codex"
                      : item === "claude_cli"
                        ? "claude"
                        : item === "cpa_claude_code"
                          ? "cpa-claude"
                          : item}
                </option>
              ))}
            </select>
          ) : (
            <select aria-label={t("客户端", "Client")} value={lockedClientValue} disabled>
              <option value={lockedClientValue}>{lockedClientLabel}</option>
            </select>
          )}
        </label>

        <div className="u-prefix-field nt-pool-capsule--26">
          <span className="u-prefix-field__label">{t("专用", "Special")}</span>
          <span className="nt-pool-capsule-val" title={specialLabel}>
            {specialLabel}
          </span>
        </div>
      </div>

      {section.responsesTransport && section.providerIds.length === 1 && onUpdateResponsesTransport && (
        <ResponsesTransportFields policy={section.responsesTransport} disabled={disabled}
          onChange={edit => onUpdateResponsesTransport(section.providerId, edit)} t={t} />
      )}
      {settings ? <div className="nt-provider-lifecycle__site-health">{settings}</div> : null}
    </section>
  );
}
