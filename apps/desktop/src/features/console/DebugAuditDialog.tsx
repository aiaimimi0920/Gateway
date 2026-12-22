import { Button, Dialog, Field, Input, Notice, Switch } from "@neuro/ui";
import { useEffect, useState } from "react";
import type { TranslateFn } from "./operations-contracts";
import { type Status, statusSchema, detailSchema, useDebugRequest } from "./debugAuditApi";
import "./DebugAuditDialog.css";

type Props = { t: TranslateFn; id?: string; locked?: boolean };
const stamp = (ms: number | null) => ms === null ? "—" : new Date(ms).toLocaleString();
function localDate(ms: number | null) {
  if (ms === null) return "";
  const date = new Date(ms);
  return new Date(ms - date.getTimezoneOffset() * 60_000).toISOString().slice(0, 19);
}

export function DebugAuditDialog({ t, id, locked }: Props) {
  const [open, setOpen] = useState(false);
  if (new URLSearchParams(window.location.search).get("operationsDemo") === "1") return null;
  const title = id ? t("上下文对比", "Compare context") : t("审计设置", "Audit settings");
  return <Dialog open={open} onOpenChange={setOpen} title={title} closeLabel={t("关闭", "Close")}
    className="nt-operations-drawer nt-debug-drawer"
    trigger={<button type="button" className="u-dot-btn u-dot-btn--bar">{title}</button>}>
    {open && (id ? <Detail key={id} t={t} id={id} /> : <Controls t={t} locked={locked} />)}
  </Dialog>;
}

function Controls({ t, locked }: Props) {
  const { result, send, busy, failed, authorized } = useDebugRequest(statusSchema);
  const [preview, setPreview] = useState(false);
  useEffect(() => { void send({ action: "status" }); setPreview(false); }, [send]);
  return <div className="nt-debug-audit">
    <div className="nt-debug-actions">
      <strong>{t("基础审计 · 始终开启", "Basic audit · always on")}</strong>
      <Button compact disabled={busy} onClick={() => { setPreview(false); void send({ action: "status" }); }}>
        {t("刷新", "Refresh")}
      </Button>
    </div>
    {busy && <span role="status">{t("正在确认服务端状态…", "Checking server state…")}</span>}
    {(failed || !authorized) && <Failure t={t} />}
    {result && <>
      <div className="nt-debug-summary">
        <strong>{result.active ? t("正在留存", "Recording") : result.settings.enabled ? t("开关已开，当前未捕获", "Enabled, inactive") : t("留存已关", "Recording off")}</strong>
        <span>{t("已留存", "Stored")} {result.count} · {result.bytes.toLocaleString()} B</span>
        <span>{t("在途", "Pending")} {result.pending} · {t("异常计数", "Failures")} {result.dropped}</span>
        <span>{t("最近清理", "Last clear")} {stamp(result.lastClearMs)}</span>
        <code>{result.directory}</code>
      </div>
      {result.warning && <Notice tone="danger">{t("诊断告警", "Capture warning")}: {result.warning}</Notice>}
      {preview ? <>
        <Notice tone="danger">{t("将清空此实例所有范围的 Debug 正文、附件、指纹和索引，并丢弃清理前的在途捕获。数量为上方快照，确认前可能增长。基础审计、统计、账号、路由和模型缓存不变。不能撤销，开关状态不变。",
          "Permanently clear all Debug bodies, attachments, fingerprints and indexes, including pending captures. Counts may grow before confirmation. Basic audits, statistics, credentials, routes, model caches and switch state are unaffected.")}</Notice>
        <div className="nt-debug-actions">
          <Button compact onClick={() => setPreview(false)}>{t("取消", "Cancel")}</Button>
          <Button compact variant="danger" disabled={busy || locked || !authorized} onClick={() => {
            setPreview(false);
            void send({ action: "clear", generation: result.generation, confirm: "CLEAR_DEBUG_CONTEXTS" });
          }}>{t("确认永久清空", "Permanently clear")}</Button>
        </div>
      </> : <>
        <SettingsForm t={t} status={result} locked={locked || !authorized || busy}
          save={(settings) => void send({ action: "configure", settings })} />
        <div className="nt-debug-actions">
          <Button compact variant="danger" disabled={busy || locked || !authorized} onClick={() => {
            setPreview(true); void send({ action: "status" });
          }}>{t("清空全部已留存的上下文…", "Clear all retained contexts…")}</Button>
        </div>
      </>}
    </>}
  </div>;
}

function SettingsForm({ t, status, save, locked }: Props & { status: Status; save: (s: Status["settings"]) => void }) {
  const [draft, set] = useState(status.settings);
  const toggle = t("完整上下文留存（Debug）", "Full context retention (Debug)");
  return <form autoComplete="off" onSubmit={(e) => { e.preventDefault(); if (!locked) save(draft); }}>
    <fieldset disabled={locked}>
      <div className="nt-debug-actions"><strong>{toggle}</strong>
        <Switch aria-label={toggle} checked={draft.enabled} disabled={locked} onChange={(e) => set({ ...draft, enabled: e.target.checked })} />
      </div>
      <p>{t("保存后生效。包含私密正文、代码、工具和多模态数据。空筛选匹配全部，条件同时满足；建议短时观察。重启后关闭。", "Apply to save. Captures private text, code, tools and media. Empty filters match all; conditions combine. Prefer short windows. Off on restart.")}</p>
      <div className="nt-debug-fields">
        {([["model", t("入口模型", "Requested model")], ["provider", t("服务商 ID / 适配器", "Provider ID / adapter")],
          ["keyId", t("密钥 ID（非密钥）", "Key ID, not the key")], ["session", t("会话标识", "Session ID")]] as const).map(([key, label]) =>
          <Field key={key} label={label}><Input compact value={draft[key]} maxLength={512} onChange={(e) => set({ ...draft, [key]: e.target.value })} /></Field>)}
        <Field label={t("入口协议", "Protocol")}><select className="n-input n-input--compact" value={draft.protocol} onChange={(e) => set({ ...draft, protocol: e.target.value })}>
          <option value="">{t("全部", "All")}</option>
          {["responses", "chat_completions", "messages", "gemini", "other"].map((p) => <option key={p}>{p}</option>)}
        </select></Field>
        {([["retentionHours", t("保留小时", "Retention hours"), 1, 8760], ["maxMib", t("容量上限 MiB", "Limit MiB"), 1, 1048576],
          ["reserveMib", t("磁盘预留 MiB", "Disk reserve MiB"), 16, 1048576]] as const).map(([key, label, min, max]) =>
          <Field label={label} key={key}><Input compact required type="number" min={min} max={max} value={draft[key] || ""} onChange={(e) => set({ ...draft, [key]: Number(e.target.value) })} /></Field>)}
        {([["startMs", t("开始（本地时间）", "Start (local)")], ["endMs", t("结束（不含）", "End (exclusive)")]] as const).map(([key, label]) =>
          <Field label={label} key={key}><Input compact type="datetime-local" step="1" value={localDate(draft[key])}
            onChange={(e) => set({ ...draft, [key]: e.target.value ? Date.parse(e.target.value) : null })} /></Field>)}
      </div>
      <div className="nt-debug-actions">
        <Button compact type="button" onClick={() => set({ ...draft, enabled: true, startMs: null, endMs: Date.now() + 3600000 })}>{t("预填观察 1 小时", "Set 1-hour window")}</Button>
        <Button compact variant="primary" type="submit">{t("保存设置", "Apply settings")}</Button>
      </div>
    </fieldset>
  </form>;
}

function Failure({ t }: Props) {
  return <Notice tone="danger">{t("未能确认操作。请检查管理登录、敏感访问授权、设置和磁盘后刷新。", "Not confirmed. Check administrator login, secret access, settings and storage; refresh.")}</Notice>;
}

function Detail({ t, id }: Required<Pick<Props, "t" | "id">>) {
  const { result, send, busy, failed, authorized } = useDebugRequest(detailSchema);
  const [base, setBase] = useState("");
  const [index, setIndex] = useState(0);
  useEffect(() => { void send({ action: "detail", id, raw: false }); }, [id, send]);
  const compare = (baseline: string, raw = false) => {
    setBase(baseline);
    if (!raw) setIndex(0);
    void send({ action: "detail", id, baseline: baseline || null, raw });
  };
  const attachment = result?.attachments?.[index];
  return <div className="nt-debug-audit">
    <code>{id}</code>
    {busy && <span role="status">{t("正在读取…", "Loading…")}</span>}
    {(failed || !authorized) && <Failure t={t} />}
    {result && authorized && <>
      <strong>{{ retained: t("已留存", "Retained"), partial: t("记录不完整", "Partial"), cleared: t("上下文已清除", "Context cleared"),
        expired: t("留存已过期", "Expired"), not_retained: t("未留存或仍在写入", "Not retained or pending") }[result.state]}</strong>
      {result.issues?.length ? <Notice tone="danger">{result.issues.join(" · ")}</Notice> : null}
      {result.comparison && <>
        <code>Trace · {result.traceId}</code>
        <div className="nt-debug-actions">
          <Button compact disabled={!result.previous} onClick={() => compare(result.previous!)}>{t("对比上一条", "Compare previous")}</Button>
          <Button compact disabled={!result.next} onClick={() => compare(result.next!)}>{t("对比下一条", "Compare next")}</Button>
        </div>
        <Field label={t("基准审计 ID（留空自动选上一条）", "Baseline audit ID (default: previous)")}>
          <Input compact value={base} placeholder={result.baseline ?? "—"} onChange={(e) => setBase(e.target.value)} />
        </Field>
        <Button compact onClick={() => compare(base.trim())}>{t("对比指定请求", "Compare with ID")}</Button>
        <code>{t("当前基准", "Baseline")} · {result.baseline ?? "—"}</code>
        <strong>{t("首个变化阶段", "First change")} · {result.comparison.firstChangedStage ?? "—"}</strong>
        <span>{t("候选证据，不代表因果", "Evidence, not causation")} · {result.comparison.candidates.join(" / ") || t("未知", "Unknown")}</span>
        <pre>{JSON.stringify(result.comparison, null, 2)}</pre>
        <details><summary>{t("阶段、前缀、用量和事件", "Stages, prefixes, usage and events")}</summary>
          <pre>{JSON.stringify({ ...result, attachments: undefined, comparison: undefined }, null, 2)}</pre>
        </details>
        {attachment && <>
          <Field label={t("附件序号", "Attachment")}><Input compact type="number" min={1} max={result.attachments!.length} value={index + 1}
            onChange={(e) => {
              const n = Number(e.target.value);
              if (Number.isInteger(n)) setIndex(Math.min(result.attachments!.length - 1, Math.max(0, n - 1)));
            }} /></Field>
          <code>{index + 1}/{result.attachments!.length} · {attachment.stage} #{attachment.attempt} · {stamp(attachment.at)} · {attachment.bytes} B · {attachment.state}<br />SHA-256 {attachment.sha256}</code>
          {attachment.text !== undefined || attachment.base64 !== undefined ? <pre>{attachment.text ?? `base64: ${attachment.base64}`}</pre>
            : <Button compact onClick={() => compare(result.baseline ?? "", true)}>{t("读取并核验本条全部私密原文", "Load and verify all private data for this request")}</Button>}
        </>}
      </>}
    </>}
    <Button compact disabled={busy} onClick={() => compare("")}>{t("刷新并收起原文", "Refresh and hide bodies")}</Button>
  </div>;
}
