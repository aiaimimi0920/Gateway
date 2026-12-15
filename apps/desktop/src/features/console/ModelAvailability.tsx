import { createContext, useContext, useEffect, useRef, useState, type ReactNode } from "react";
import { z } from "zod";
import type { GatewayApiClient } from "../../api/client";
import { CONSOLE_ROOT } from "../../api/console/roots";
import { GatewayApiError } from "../../api/errors";
import { pushAppToast } from "../../components/AppToast";

const path = `${CONSOLE_ROOT}/model-availability`;
const timestamp = z.number().int().nullable();
const schema = z.object({
  models: z.record(z.string(), z.object({
    lastAt: timestamp, failedSince: timestamp, nextAt: timestamp,
    viaFallback: z.boolean(), hidden: z.boolean(), testing: z.boolean(), queued: z.boolean(),
  })),
});
type Models = z.infer<typeof schema>["models"];
type Translate = (zh: string, en: string) => string;
type Action = "probe" | "reset";
type Props = {
  client: GatewayApiClient;
  managementToken: string | null;
  secretGrant?: string | null;
  requestAccess: () => void;
  locked: boolean;
  t: Translate;
  children: ReactNode;
};
type Availability = {
  models: Models;
  locked: boolean;
  submit: (model: string, action: Action) => void;
};
const Context = createContext<Availability | null>(null);
export const useModelAvailability = () => useContext(Context);

export function ModelAvailabilityProvider({
  client, managementToken, secretGrant, requestAccess, locked, t, children,
}: Props) {
  const [snapshot, setSnapshot] = useState<{ client: GatewayApiClient; token: string; models: Models }>();
  const [refresh, setRefresh] = useState(0);
  const [saving, setSaving] = useState(false);
  const scope = useRef<AbortController | null>(null);

  useEffect(() => {
    const controller = new AbortController();
    scope.current = controller;
    setSaving(false);
    return () => controller.abort();
  }, [client, managementToken, secretGrant]);

  useEffect(() => {
    if (!client || !managementToken) return;
    const controller = new AbortController();
    const { signal } = controller;
    let timer: ReturnType<typeof setTimeout>;
    async function read(token: string) {
      let delay = 5000;
      try {
        const { models } = await client.request(path, schema, { managementToken: token, signal });
        if (!signal.aborted) setSnapshot({ client, token, models });
      } catch (error) {
        if (signal.aborted) return;
        setSnapshot(undefined);
        // Older gateways do not expose availability. Keep the route editor usable.
        if (error instanceof GatewayApiError && error.status === 404) return;
        delay = 30000;
      }
      if (!signal.aborted) timer = setTimeout(() => void read(token), delay);
    }
    void read(managementToken);
    return () => {
      controller.abort();
      clearTimeout(timer);
    };
  }, [client, managementToken, refresh]);

  async function submit(model: string, action: Action) {
    const signal = scope.current?.signal;
    if (locked || saving || !managementToken || !signal || signal.aborted) return;
    if (!secretGrant) {
      requestAccess();
      return;
    }
    setSaving(true);
    try {
      await client.request(path, z.object({ ok: z.literal(true) }), {
        method: "POST", managementToken, secretGrant, signal, body: { model, action },
      });
      if (signal.aborted) return;
      setRefresh((n) => n + 1);
      pushAppToast("info", action === "reset"
        ? t("已解除不公布限制，重新观察 24 小时。", "Listing restored. A new 24-hour observation period has started.")
        : t("已加入测试队列。", "Test queued."));
    } catch (error) {
      if (signal.aborted) return;
      if (error instanceof GatewayApiError && error.status === 403) requestAccess();
      else pushAppToast("error", t("模型操作失败，请刷新后重试。", "Model action failed. Refresh and retry."));
    } finally {
      if (!signal.aborted) setSaving(false);
    }
  }

  const value = snapshot && snapshot.client === client && snapshot.token === managementToken
    ? { models: snapshot.models, submit, locked: locked || saving }
    : null;
  return <Context.Provider value={value}>{children}</Context.Provider>;
}

export function ModelAvailabilityRow({ model, t }: { model: string; t: Translate }) {
  const monitor = useModelAvailability();
  if (!monitor || !Object.hasOwn(monitor.models, model)) return null;
  const entry = monitor.models[model];
  if (!entry) return null;
  const { lastAt, failedSince, nextAt, hidden, viaFallback, testing, queued } = entry;
  const state = failedSince !== null ? "red" : lastAt === null ? "gray" : "green";
  const label = state === "red" ? t("不可用", "Unavailable")
    : state === "gray" ? t("待测试", "Untested")
    : viaFallback ? t("可用 · 兜底", "Available via fallback") : t("可用", "Available");
  const date = (seconds: number) => new Date(seconds * 1000).toLocaleString();
  const details = [
    lastAt !== null && t(`最近调用：${date(lastAt)}`, `Last call: ${date(lastAt)}`),
    failedSince !== null && t(`观察开始：${date(failedSince)}`, `Observing since: ${date(failedSince)}`),
    nextAt !== null && t(`下次测试：${date(nextAt)}`, `Next test: ${date(nextAt)}`),
  ].filter(Boolean).join("\n");
  return (
    <div className="nt-mp-availability" title={details || undefined}>
      <span data-state={state}>{label}</span>
      {hidden && <strong>{t("不公布", "Unlisted")}</strong>}
      <button type="button" className="nt-mp-quiet-btn"
        disabled={monitor.locked || testing || queued}
        title={t("走正常路由，可能产生上游费用", "Uses normal routes and may incur upstream costs")}
        aria-label={t(`立即测试 ${model}`, `Test ${model} now`)}
        onClick={() => monitor.submit(model, "probe")}>
        {testing ? t("测试中", "Testing") : queued ? t("排队中", "Queued") : t("立即测试", "Test now")}
      </button>
      {hidden && <button type="button" className="nt-mp-quiet-btn"
        disabled={monitor.locked}
        title={t("恢复原公布规则并重新观察 24 小时，不改变路由或冷却", "Restore normal listing and restart observation without changing cooldowns")}
        aria-label={t(`解除 ${model} 不公布限制`, `Restore listing for ${model}`)}
        onClick={() => monitor.submit(model, "reset")}>
        {t("解除限制", "Restore listing")}
      </button>}
    </div>
  );
}
