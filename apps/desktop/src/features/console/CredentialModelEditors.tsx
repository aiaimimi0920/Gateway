import { useRef, useState } from "react";
import { useUiLocale } from "../../i18n/UiLocaleProvider";
import type { CredentialDialogValue } from "./CredentialDialog";
import { CredentialProtocolList } from "./CredentialProtocolList";
import { editModelSources } from "./credentialModelSelection";

function splitTokens(text?: string): string[] {
  if (!text) return [];
  return [...new Set(text.split(/[\r\n,]+/).map((item) => item.trim()).filter(Boolean))];
}

export function CredentialModelEditors({
  value,
  disabled,
  canFetch,
  busy,
  onFetch,
  onChange,
  manualOnly = false,
  showProtocols = false,
  protocolBusy = false,
  onRefreshProtocols,
}: {
  value: CredentialDialogValue;
  disabled: boolean;
  canFetch: boolean;
  busy: boolean;
  manualOnly?: boolean;
  showProtocols?: boolean;
  protocolBusy?: boolean;
  onFetch(): void;
  onRefreshProtocols?(): void;
  onChange(value: CredentialDialogValue): void;
}) {
  const { t } = useUiLocale();
  const [inlineText, setInlineText] = useState("");
  const inlineRef = useRef<HTMLInputElement>(null);

  const fetchedTokens = manualOnly ? [] : splitTokens(value.fetchedModelsText);
  const manualTokens = splitTokens(value.manualModelsText);
  const totalCount = new Set([...fetchedTokens, ...manualTokens]).size;

  const commitInline = (raw: string) => {
    const items = splitTokens(raw);
    setInlineText("");
    if (items.length === 0) return;
    const nextManual = [...new Set([...manualTokens, ...items])].join("\n");
    onChange(editModelSources(value, value.fetchedModelsText ?? "", nextManual));
  };

  const removeFetched = (target: string) => {
    const next = fetchedTokens.filter((item) => item !== target).join("\n");
    onChange(editModelSources(value, next, value.manualModelsText ?? ""));
  };

  const removeManual = (target: string) => {
    const next = manualTokens.filter((item) => item !== target).join("\n");
    onChange(editModelSources(value, value.fetchedModelsText ?? "", next));
  };

  const protocols = value.discovery?.protocols?.length
    ? value.discovery.protocols
    : value.discovery
      ? [value.discovery]
      : [];
  const protocolSummary = protocols.length
    ? t(`已确认 ${protocols.length} 项`, `${protocols.length} verified`)
    : value.discoveryStatus === "pending"
      ? t("后台识别中", "Discovering…")
      : value.discoveryStatus === "unconfirmed"
        ? t("尚未确认可用协议", "Unconfirmed")
        : t("待识别", "Pending");

  return (
    <div className="nt-credential-models-track">
      <div className="nt-credential-models-head">
        <span className="nt-credential-models-title">
          {t("支持模型", "Supported models")}{" "}
          <span className="nt-mono">{totalCount > 0 ? totalCount : t("自动", "Auto")}</span>
        </span>
        <div className="nt-tag-editor-actions">
          {!manualOnly && (
            <button
              type="button"
              className="nt-credential-mini-btn"
              aria-label={t("拉取模型", "Fetch models")}
              aria-busy={busy ? "true" : undefined}
              disabled={disabled || !canFetch || busy}
              onClick={onFetch}
            >
              {t("拉取", "Fetch")}
            </button>
          )}
          {!manualOnly && (
            <span className="nt-credential-model-status" role="status" aria-atomic="true">
              {value.modelCatalog ? (
                <>
                  {t("目录已发现", "Catalog discovered")} {value.modelCatalog.models.length}
                </>
              ) : null}
            </span>
          )}
          {totalCount > 0 && (
            <button
              type="button"
              className="nt-credential-mini-btn nt-credential-mini-btn--muted"
              disabled={disabled}
              onClick={() => onChange(editModelSources(value, "", ""))}
            >
              {t("清空", "Clear")}
            </button>
          )}
        </div>
      </div>

      <div
        className="nt-credential-tag-flow"
        onClick={() => {
          if (!disabled) inlineRef.current?.focus();
        }}
      >
        {fetchedTokens.map((model) => (
          <span key={`f:${model}`} className="nt-m-tag" title={model}>
            <span>{model}</span>
            <button
              type="button"
              disabled={disabled}
              aria-label={t(`移除 ${model}`, `Remove ${model}`)}
              onClick={(event) => {
                event.stopPropagation();
                removeFetched(model);
              }}
            >
              ✕
            </button>
          </span>
        ))}
        {manualTokens.map((model) => (
          <span key={`m:${model}`} className="nt-m-tag nt-m-tag--manual" title={model}>
            <span>{model}</span>
            <button
              type="button"
              disabled={disabled}
              aria-label={t(`移除 ${model}`, `Remove ${model}`)}
              onClick={(event) => {
                event.stopPropagation();
                removeManual(model);
              }}
            >
              ✕
            </button>
          </span>
        ))}
        <input
          ref={inlineRef}
          className="nt-tag-inline-input"
          disabled={disabled}
          value={inlineText}
          placeholder={t("+ 输入模型回车…", "+ Type model & Enter…")}
          onChange={(event) => setInlineText(event.currentTarget.value)}
          onKeyDown={(event) => {
            if (event.key === "Enter" || event.key === ",") {
              event.preventDefault();
              commitInline(inlineText);
            } else if (
              event.key === "Backspace" &&
              inlineText.length === 0 &&
              manualTokens.length > 0
            ) {
              removeManual(manualTokens[manualTokens.length - 1]);
            }
          }}
          onPaste={(event) => {
            const pasted = event.clipboardData.getData("text");
            if (/[\r\n,]/.test(pasted)) {
              event.preventDefault();
              commitInline(`${inlineText},${pasted}`);
            }
          }}
          onBlur={() => {
            if (inlineText.trim()) commitInline(inlineText);
          }}
        />
      </div>

      {showProtocols && onRefreshProtocols && (
        <div className="nt-credential-protocols-footer">
          <div className="nt-credential-protocols-row">
            <span
              className="nt-credential-protocol-status"
              tabIndex={
                value.discoveryStatus === "pending" || value.discoveryStatus === "unconfirmed"
                  ? 0
                  : undefined
              }
              aria-label={t("协议识别状态", "Protocol discovery status")}
            >
              <span className="n-muted">{t("协议：", "Protocols: ")}</span>
              <span
                className="nt-mono"
                style={{
                  color:
                    value.discoveryStatus === "unconfirmed"
                      ? "var(--n-warning)"
                      : protocols.length > 0
                        ? "var(--n-text)"
                        : "var(--n-muted)",
                }}
              >
                {protocolSummary}
              </span>
            </span>
            <button
              type="button"
              className="nt-credential-mini-btn"
              aria-label={t("刷新协议", "Refresh protocols")}
              aria-busy={protocolBusy ? "true" : undefined}
              disabled={disabled || protocolBusy}
              onClick={onRefreshProtocols}
            >
              {t("刷新", "Refresh")}
            </button>
          </div>
          <CredentialProtocolList discovery={value.discovery} />
        </div>
      )}

      {!manualOnly && (
        <textarea
          className="nt-visually-hidden"
          tabIndex={-1}
          aria-label={t("拉取模型列表", "Fetched model list")}
          maxLength={526_336}
          disabled={disabled}
          value={value.fetchedModelsText ?? ""}
          onChange={(event) =>
            onChange(editModelSources(value, event.target.value, value.manualModelsText ?? ""))
          }
        />
      )}
      <textarea
        className="nt-visually-hidden"
        tabIndex={-1}
        aria-label={t("手动模型列表", "Manual model list")}
        maxLength={526_336}
        disabled={disabled}
        value={value.manualModelsText ?? ""}
        onChange={(event) =>
          onChange(editModelSources(value, value.fetchedModelsText ?? "", event.target.value))
        }
      />
    </div>
  );
}
