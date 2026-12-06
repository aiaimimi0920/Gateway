import { useEffect, useMemo, useRef, useState } from "react";
import { Button, Notice, SegmentedControl } from "@neuro/ui";
import { useUiLocale } from "../../i18n/UiLocaleProvider";
import { useGatewayHost } from "../../platform/HostProvider";
import { useManagementSession } from "../../session/useManagementSession";
import { gatewayProxyApi, type ProxyPolicy, type ProxySnapshot } from "./gatewayProxyApi";
import { SettingRow } from "./SettingsControls";

type ProxyEndpointDraft = { proto: "http" | "https"; host: string; port: string };
const PROXY_ADDRESS = /^(?:(https?):\/\/)?(\[[^\]\s]+\]|[^/:?#@\s[\]]+)(?::(\d{1,5}))?\/?$/i;

function parseProxyDraft(url: string): ProxyEndpointDraft {
  const trimmed = url.trim();
  if (!trimmed) return { proto: "http", host: "", port: "" };
  const match = trimmed.match(PROXY_ADDRESS);
  if (match) {
    const scheme = match[1]?.toLowerCase();
    const proto = scheme === "https" ? "https" : "http";
    return { proto, host: match[2] ?? "", port: match[3] ?? "" };
  }
  return { proto: "http", host: trimmed, port: "" };
}

function buildProxyUrl(draft: ProxyEndpointDraft): string {
  const host = draft.host.trim();
  const port = draft.port.trim();
  if (!host) return "";
  return `${draft.proto}://${host}${port ? `:${port}` : ""}`;
}

function validProxyDraft(draft: ProxyEndpointDraft): boolean {
  const port = draft.port.trim();
  if (port && (!/^\d{1,5}$/.test(port) || Number(port) < 1 || Number(port) > 65535)) return false;
  const raw = buildProxyUrl(draft);
  const match = raw.match(PROXY_ADDRESS);
  if (!match || match[2] !== draft.host.trim()) return false;
  try {
    const url = new URL(raw);
    return Boolean(url.hostname) && url.pathname === "/" && !url.search && !url.hash;
  } catch {
    return false;
  }
}

/** Controls the selected backend's egress using Loom's dropdown + seamless endpoint capsule. */
export function GatewayProxySettings({ onInteractionChange }: { onInteractionChange?: (locked: boolean) => void }) {
  const { t } = useUiLocale();
  const host = useGatewayHost();
  const session = useManagementSession();
  const api = useMemo(() => gatewayProxyApi(host), [host]);
  const token = session.phase === "authenticated" ? session.managementToken : null;
  const [saved, setSaved] = useState<ProxySnapshot | null>(null);
  const [mode, setMode] = useState<ProxyPolicy["mode"]>("auto");
  const [endpoint, setEndpoint] = useState<ProxyEndpointDraft>({ proto: "http", host: "", port: "" });
  const [busy, setBusy] = useState("");
  const [error, setError] = useState(false);
  const [latency, setLatency] = useState<number | null>(null);
  const request = useRef<AbortController | null>(null);
  const generation = useRef(0);
  const proxyPortRef = useRef<HTMLInputElement>(null);

  useEffect(() => {
    const version = ++generation.current;
    const controller = new AbortController();
    const timer = setTimeout(() => controller.abort(), 15_000);
    request.current = controller;
    setSaved(null);
    setError(false);
    setLatency(null);
    setBusy(token ? "load" : "");
    if (token) {
      void api
        .load(token, controller.signal)
        .then((value) => {
          if (version === generation.current) {
            setSaved(value);
            setMode(value.mode);
            setEndpoint(parseProxyDraft(value.url));
          }
        })
        .catch(() => {
          if (version === generation.current) setError(true);
        })
        .finally(() => {
          clearTimeout(timer);
          if (version === generation.current) {
            request.current = null;
            setBusy("");
          }
        });
    } else {
      clearTimeout(timer);
      request.current = null;
    }
    return () => {
      generation.current++;
      clearTimeout(timer);
      controller.abort();
      request.current?.abort();
    };
  }, [api, token]);

  useEffect(() => {
    onInteractionChange?.(busy === "save" || busy === "test");
  }, [busy, onInteractionChange]);
  useEffect(() => () => onInteractionChange?.(false), [onInteractionChange]);

  const customUrl = buildProxyUrl(endpoint);
  const policy: ProxyPolicy = { mode, url: mode === "custom" ? customUrl : "" };
  const normalizeUrl = (raw: string) => raw.trim().replace(/\/+$/, "");
  const changed =
    !!saved && (policy.mode !== saved.mode || normalizeUrl(policy.url) !== normalizeUrl(saved.url));

  const run = async (operation: "test" | "save", overridePolicy?: ProxyPolicy) => {
    if (!token || !saved || request.current) return;
    const targetPolicy = overridePolicy ?? policy;
    const version = generation.current;
    const controller = new AbortController();
    request.current = controller;
    const timer = setTimeout(() => controller.abort(), 15_000);
    setBusy(operation);
    setError(false);
    setLatency(null);
    try {
      if (operation === "save") {
        const value = await api.save(token, targetPolicy, controller.signal);
        if (version === generation.current) {
          setSaved(value);
          setMode(value.mode);
          if (value.url) setEndpoint(parseProxyDraft(value.url));
        }
      } else {
        const value = await api.test(token, targetPolicy, controller.signal);
        if (version === generation.current) setLatency(value.latencyMs);
      }
    } catch {
      if (version === generation.current) setError(true);
    } finally {
      clearTimeout(timer);
      if (version === generation.current) {
        request.current = null;
        setBusy("");
      }
    }
  };

  const disabled = !saved || !!busy;
  const customValid = validProxyDraft(endpoint);

  const latencyBadge =
    latency !== null ? (
      <span className="nt-setting-pill" data-tone="ok">
        <span className="nt-setting-pill__dot" aria-hidden="true" />
        {t(`HTTPS 测试通过 · ${latency} ms`, `HTTPS test passed · ${latency} ms`)}
      </span>
    ) : null;

  return (
    <>
      <SettingRow id="proxy" label={t("代理模式", "Proxy mode")}>
        <SegmentedControl
          hideLabel
          name="gateway-proxy-mode"
          label={t("代理模式", "Proxy mode")}
          value={saved ? mode : "auto"}
          disabled={disabled}
          options={[
            { value: "auto", label: t("跟随系统", "Follow system") },
            { value: "custom", label: t("自定义", "Custom") },
            { value: "off", label: t("不使用代理", "No proxy") },
          ]}
          onValueChange={( value ) => {
            const nextMode = value as ProxyPolicy["mode"];
            setMode(nextMode);
            setError(false);
            setLatency(null);
            if (nextMode !== "custom" && saved && nextMode !== saved.mode) {
              void run("save", { mode: nextMode, url: "" });
            }
          }}
        />
      </SettingRow>

      {mode === "custom" ? (
        <SettingRow id="proxy-address" label={t("代理地址", "Proxy address")} badge={latencyBadge}>
          <div className="nt-ep-capsule nt-ep-capsule--wide">
            <select
              className="nt-ep-proto"
              aria-label={t("代理协议", "Proxy protocol")}
              value={endpoint.proto}
              disabled={disabled}
              onChange={(event) => {
                setEndpoint({ ...endpoint, proto: event.target.value as ProxyEndpointDraft["proto"] });
                setError(false);
                setLatency(null);
              }}
            >
              <option value="http">http://</option>
              <option value="https">https://</option>
            </select>
            <input
              className="nt-ep-host"
              aria-label={t("代理主机", "Proxy host")}
              placeholder="127.0.0.1"
              value={endpoint.host}
              maxLength={2000}
              autoComplete="off"
              spellCheck={false}
              disabled={disabled}
              onPaste={(event) => {
                const text = event.clipboardData.getData("text").trim();
                const pasted = text.match(PROXY_ADDRESS);
                if (pasted) {
                  event.preventDefault();
                  const scheme = pasted[1]?.toLowerCase();
                  setError(false);
                  setLatency(null);
                  setEndpoint({
                    proto: scheme === "https" ? "https" : scheme === "http" ? "http" : endpoint.proto,
                    host: pasted[2],
                    port: pasted[3] ?? endpoint.port,
                  });
                }
              }}
              onChange={(event) => {
                const raw = event.target.value;
                setError(false);
                setLatency(null);
                const schemeOnly = raw.match(/^(https?):\/\/$/i);
                if (schemeOnly) {
                  const scheme = schemeOnly[1].toLowerCase();
                  setEndpoint({ ...endpoint, proto: scheme === "https" ? "https" : "http", host: "" });
                  return;
                }
                const full = raw.trim().match(PROXY_ADDRESS);
                if (full?.[1]) {
                  const scheme = full[1].toLowerCase();
                  setEndpoint({
                    proto: scheme === "https" ? "https" : "http",
                    host: full[2],
                    port: full[3] ?? endpoint.port,
                  });
                  return;
                }
                if (raw.endsWith(":") && !/^https?:$/i.test(raw) && (!raw.startsWith("[") || raw.endsWith("]:"))) {
                  setEndpoint({ ...endpoint, host: raw.slice(0, -1) });
                  proxyPortRef.current?.focus();
                  return;
                }
                setEndpoint({ ...endpoint, host: raw });
              }}
            />
            <span className="nt-ep-port-wrap">
              <span className="nt-ep-colon">:</span>
              <input
                ref={proxyPortRef}
                className="nt-ep-port"
                aria-label={t("代理端口", "Proxy port")}
                placeholder="7890"
                inputMode="numeric"
                maxLength={5}
                value={endpoint.port}
                disabled={disabled}
                onChange={(event) => {
                  setEndpoint({ ...endpoint, port: event.target.value.replace(/\D/g, "") });
                  setError(false);
                  setLatency(null);
                }}
              />
            </span>
          </div>
          <div className="nt-ep-actions">
            <Button
              compact
              className="u-btn-52"
              disabled={disabled || !customValid}
              loading={busy === "test"}
              onClick={() => void run("test")}
            >
              {t("测试", "Test")}
            </Button>
            <Button
              compact
              variant="primary"
              className="u-btn-52"
              disabled={disabled || !changed || !customValid}
              loading={busy === "save"}
              onClick={() => void run("save")}
            >
              {t("保存", "Save")}
            </Button>
          </div>
        </SettingRow>
      ) : null}

      {saved?.restartRequired ? (
        <Notice>{t("代理设置已保存，重启当前网关后生效。", "Proxy settings saved. Restart this Gateway to apply.")}</Notice>
      ) : null}
      {mode !== "custom" && latency !== null ? (
        <Notice>{t(`HTTPS 测试通过 · ${latency} ms`, `HTTPS test passed · ${latency} ms`)}</Notice>
      ) : null}
      {error ? (
        <Notice tone="danger">
          {t(
            saved ? "代理操作失败，请检查地址、代理服务和网络后重试。" : "无法读取代理设置，请确认后端已更新且管理权限有效。",
            saved ? "Proxy operation failed. Check the URL, proxy and network, then retry." : "Cannot load proxy settings. Check backend version and management access.",
          )}
        </Notice>
      ) : null}
    </>
  );
}
