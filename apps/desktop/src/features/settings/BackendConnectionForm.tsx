import { useEffect, useRef, useState } from "react";
import { Button, CopyButton, Notice, Select } from "@neuro/ui";
import { useUiLocale } from "../../i18n/UiLocaleProvider";
import { SettingRow } from "./SettingsControls";
import "./BackendConnectionForm.css";
import "./AppearanceSettings.css";

export type BackendConnectionFormProps = {
  current: string;
  localAddress: string;
  mode: "local" | "existing";
  remote: string;
  busy: "" | "test" | "apply";
  message: string;
  error: boolean;
  native?: boolean;
  onMode(mode: "local" | "existing"): void;
  onRemote(value: string): void;
  onLocalPort(value: number): void;
  onTest(): void;
  onApply(): void;
};

type RemoteDraft = { proto: "http" | "https"; host: string; port: string };

function parseRemoteDraft(raw: string): RemoteDraft {
  const trimmed = raw.trim();
  if (!trimmed) return { proto: "http", host: "", port: "" };
  try {
    const parsed = new URL(trimmed);
    const proto = parsed.protocol === "https:" ? "https" : "http";
    return { proto, host: parsed.hostname, port: parsed.port };
  } catch {
    const match = trimmed.match(/^(?:(https?):\/\/)?([^/:?#]+)(?::(\d{0,5}))?/i);
    if (match) {
      return {
        proto: match[1]?.toLowerCase() === "https" ? "https" : "http",
        host: match[2] ?? "",
        port: match[3] ?? "",
      };
    }
    return { proto: "http", host: trimmed, port: "" };
  }
}

function buildRemoteUrl(draft: RemoteDraft): string {
  const host = draft.host.trim();
  if (!host) return "";
  const port = draft.port.trim();
  return `${draft.proto}://${host}${port ? `:${port}` : ""}`;
}

function validPortString(port: string, allowEmpty: boolean): boolean {
  if (!port) return allowEmpty;
  if (!/^\d{1,5}$/.test(port)) return false;
  const num = Number(port);
  return num >= 1 && num <= 65535;
}

export function BackendConnectionForm(props: BackendConnectionFormProps) {
  const { t } = useUiLocale();
  const [remoteDraft, setRemoteDraft] = useState<RemoteDraft>(() => parseRemoteDraft(props.remote));
  const remotePortRef = useRef<HTMLInputElement>(null);

  useEffect(() => {
    setRemoteDraft((prev) => {
      if (buildRemoteUrl(prev) === props.remote.trim()) return prev;
      return parseRemoteDraft(props.remote);
    });
  }, [props.remote]);

  const originOf = (address: string) => {
    try {
      return new URL(address).origin;
    } catch {
      return "";
    }
  };

  const currentOrigin = originOf(props.current);
  const apiEndpoint = currentOrigin ? `${currentOrigin}/v1` : "";
  const target = props.mode === "local" ? props.localAddress : props.remote;
  const changed = !props.current || originOf(target) !== currentOrigin;
  const localPort = props.localAddress.match(/^http:\/\/127\.0\.0\.1:(\d+)\/?$/)?.[1] ?? "";
  const invalid =
    props.mode === "local"
      ? !validPortString(localPort, false)
      : !remoteDraft.host.trim() || !validPortString(remoteDraft.port, true) || !originOf(props.remote);

  const updateRemote = (patch: Partial<RemoteDraft>) => {
    const next = { ...remoteDraft, ...patch };
    setRemoteDraft(next);
    props.onRemote(buildRemoteUrl(next));
  };

  return (
    <>
      <SettingRow id="endpoint" label={t("API 接入地址", "API endpoint")}>
        <code className="nt-settings-code-badge nt-settings-address" title={apiEndpoint}>
          {apiEndpoint || "—"}
        </code>
        <CopyButton
          key={apiEndpoint}
          compact
          disabled={!apiEndpoint}
          label={t("复制", "Copy")}
          copiedLabel={t("已复制", "Copied")}
          errorLabel={t("复制失败", "Copy failed")}
          onCopy={() => navigator.clipboard.writeText(apiEndpoint)}
        />
      </SettingRow>

      <SettingRow id="connection-mode" label={t("连接方式", "Connection mode")}>
        <Select
          compact
          className="nt-setting-select"
          aria-label={t("连接方式", "Connection mode")}
          value={props.mode}
          disabled={!!props.busy}
          onChange={(event) => props.onMode(event.target.value as "local" | "existing")}
        >
          <option value="local">{t("本机", "Local")}</option>
          <option value="existing">{t("远程", "Remote")}</option>
        </Select>
      </SettingRow>

      {props.mode === "local" ? (
        <SettingRow id="local-port" label={t("服务端口", "Service port")}>
          {changed || props.busy ? (
            <div className="nt-ep-actions">
              <Button compact disabled={!!props.busy || invalid} loading={props.busy === "test"} onClick={props.onTest}>
                {t("测试", "Test")}
              </Button>
              <Button
                compact
                variant="primary"
                disabled={!!props.busy || !changed || invalid}
                loading={props.busy === "apply"}
                onClick={props.onApply}
              >
                {t("应用", "Apply")}
              </Button>
            </div>
          ) : null}
          <div className="nt-ep-capsule nt-ep-capsule--compact">
            <span className="nt-ep-prefix">127.0.0.1 :</span>
            <input
              className="nt-ep-host"
              aria-label={t("本机端口", "Local port")}
              value={localPort === "0" ? "" : localPort}
              placeholder="4200"
              inputMode="numeric"
              maxLength={5}
              disabled={!!props.busy}
              aria-invalid={invalid || undefined}
              onChange={(event) => {
                const digits = event.target.value.replace(/\D/g, "");
                props.onLocalPort(digits ? Number(digits) : 0);
              }}
              onKeyDown={(event) => {
                if (event.key === "Enter" && changed && !invalid && !props.busy) {
                  event.preventDefault();
                  props.onApply();
                }
              }}
            />
          </div>
        </SettingRow>
      ) : (
        <SettingRow id="remote-address" label={t("远程地址", "Remote address")}>
          <div className="nt-ep-capsule nt-ep-capsule--wide">
            <select
              className="nt-ep-proto"
              aria-label={t("远程协议", "Remote protocol")}
              value={remoteDraft.proto}
              disabled={!!props.busy}
              onChange={(event) => updateRemote({ proto: event.target.value as "http" | "https" })}
            >
              <option value="http">http://</option>
              <option value="https">https://</option>
            </select>
            <input
              className="nt-ep-host"
              aria-label={t("远程主机", "Remote host")}
              value={remoteDraft.host}
              placeholder={t("IP 或域名", "IP or domain")}
              maxLength={2000}
              autoComplete="off"
              spellCheck={false}
              disabled={!!props.busy}
              aria-invalid={props.error || undefined}
              onPaste={(event) => {
                const text = event.clipboardData.getData("text").trim();
                const pasted = text.match(/^(?:(https?):\/\/)?([^/:?#]+)(?::(\d{1,5}))?(?:\/.*)?$/i);
                if (pasted) {
                  event.preventDefault();
                  const next: RemoteDraft = {
                    proto: pasted[1]?.toLowerCase() === "https" ? "https" : remoteDraft.proto,
                    host: pasted[2],
                    port: pasted[3] ?? remoteDraft.port,
                  };
                  setRemoteDraft(next);
                  props.onRemote(buildRemoteUrl(next));
                }
              }}
              onChange={(event) => {
                const raw = event.target.value;
                const schemeOnly = raw.match(/^(https?):\/\/$/i);
                if (schemeOnly) {
                  updateRemote({ proto: schemeOnly[1].toLowerCase() === "https" ? "https" : "http", host: "" });
                  return;
                }
                const full = raw.trim().match(/^(https?):\/\/([^/:?#]+)(?::(\d{1,5}))?(?:\/.*)?$/i);
                if (full) {
                  updateRemote({
                    proto: full[1].toLowerCase() === "https" ? "https" : "http",
                    host: full[2],
                    port: full[3] ?? remoteDraft.port,
                  });
                  return;
                }
                if (raw.endsWith(":") && !/^https?:$/i.test(raw)) {
                  updateRemote({ host: raw.slice(0, -1) });
                  remotePortRef.current?.focus();
                  return;
                }
                updateRemote({ host: raw });
              }}
              onKeyDown={(event) => {
                if (event.key === "Enter" && changed && !invalid && !props.busy) {
                  event.preventDefault();
                  props.onApply();
                }
              }}
            />
            <span className="nt-ep-port-wrap">
              <span className="nt-ep-colon">:</span>
              <input
                ref={remotePortRef}
                className="nt-ep-port"
                aria-label={t("远程端口", "Remote port")}
                value={remoteDraft.port}
                placeholder={t("端口", "Port")}
                inputMode="numeric"
                maxLength={5}
                disabled={!!props.busy}
                onChange={(event) => updateRemote({ port: event.target.value.replace(/\D/g, "") })}
                onKeyDown={(event) => {
                  if (event.key === "Enter" && changed && !invalid && !props.busy) {
                    event.preventDefault();
                    props.onApply();
                  }
                }}
              />
            </span>
          </div>
          <div className="nt-ep-actions">
            <Button compact disabled={!!props.busy || invalid} loading={props.busy === "test"} onClick={props.onTest}>
              {t("测试", "Test")}
            </Button>
            <Button
              compact
              variant="primary"
              disabled={!!props.busy || !changed || invalid}
              loading={props.busy === "apply"}
              onClick={props.onApply}
            >
              {t("保存", "Save")}
            </Button>
          </div>
        </SettingRow>
      )}

      {props.mode === "local" && changed && props.current ? (
        <Notice>
          {t(
            "更换本机端口会重启本客户端管理的网关；不会停止外部实例。",
            "Changing the local port restarts only this client's managed Gateway, never external instances.",
          )}
        </Notice>
      ) : null}
      {props.message ? <Notice tone={props.error ? "danger" : "info"}>{props.message}</Notice> : null}
    </>
  );
}
