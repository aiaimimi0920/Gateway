import { Badge, Button, Dialog, Notice, Select } from "@neuro/ui";
import { useState } from "react";
import type { ConsoleRouteDocument } from "../../api/contracts";
import type { ConsoleProviderProbeRequest } from "../../api/contracts/credentials";
import { FlowWebModelQuotes } from "./FlowWebModelQuotes";
import { FlowWebTasksPanel, matchesTask, type TaskIntent } from "./FlowWebTasksPanel";
import { testProviderContext } from "./credentialTestPolicyDocument";
import { isRecord } from "./routeDocument";
import { useCredentialTestRuns, type TestProbeAction } from "./useCredentialTestRuns";

type Props = {
  document: ConsoleRouteDocument | null;
  providerIds: readonly string[];
  accountId?: string;
  authorizationContext?: string | null;
  t(zh: string, en: string): string;
  onProbe: TestProbeAction;
  onClose(): void;
  locked: boolean;
  draftReady: boolean;
  error: string | null;
};

export function isFlowWebPool(document: ConsoleRouteDocument | null | undefined, id: string) {
  const provider = document?.providers.find(p => isRecord(p) && p.id === id);
  return isRecord(provider) && (provider.preset === "flow-web" || provider.adapter === "flow_web_compatible"
    || (isRecord(provider.call_flow) && provider.call_flow.special_adapter === "flow_web"));
}

type Read = NonNullable<ConsoleProviderProbeRequest["flowRead"]>;

type Segment = "credits" | "models" | "tasks";

function flowAccounts({ document, providerIds, accountId }: Props) {
  return providerIds.flatMap(providerId => {
    const context = testProviderContext(document, providerId);
    if (!context || context.provider.enabled === false || !isFlowWebPool(document, providerId)) return [];
    return context.accounts.filter(a => a.enabled && (accountId === undefined || a.id === accountId))
      .map(a => ({ ...a, providerId, key: JSON.stringify([providerId, a.id]) }));
  });
}

export function FlowWebProbeDialog(props: Props) {
  const { t, draftReady, authorizationContext, onClose } = props;
  const accounts = flowAccounts(props);
  const [choice, setSelected] = useState("");
  const selected = accounts.length === 1 ? accounts[0].key : accounts.some(a => a.key === choice) ? choice : "";
  const scope = JSON.stringify([selected, draftReady, authorizationContext]);
  const [segment, setSegment] = useState<Segment>("credits");
  // The host owns transport errors; do not carry one into a new account or grant.
  const [owner, setOwner] = useState<{ scope: string; segment: Segment } | null>({ scope, segment });
  if (owner && owner.scope !== scope) setOwner(null);
  const tabs = { credits: t("积分", "Credits"), models: t("报价", "Prices"), tasks: t("任务", "Tasks") };
  return <Dialog open title={t("Google Flow · 账号检查", "Google Flow · Account check")}
    closeLabel={t("关闭测试弹窗", "Close test dialog")} className="nt-pool-test-dialog nt-flow-probe u-modal--540"
    onOpenChange={open => { if (!open) onClose(); }}>
    <div className="u-modal-head-right u-segments" role="tablist"
      aria-label={t("Google Flow 工作台分段", "Google Flow workbench tabs")}>
      {(["credits", "models", "tasks"] as const).map(id => (
        <button key={id} type="button" role="tab" aria-selected={segment === id}
          onClick={() => setSegment(id)}>{tabs[id]}</button>
      ))}
    </div>
    {/* A new scope must never render the previous account's responses, even before effects run. */}
    <AccountReadout key={scope} {...props} accounts={accounts} selected={selected}
      error={owner?.scope === scope && owner.segment === segment ? props.error : null}
      onRead={() => setOwner({ scope, segment })}
      setSelected={setSelected} segment={segment} />
  </Dialog>;
}

type ReadoutProps = Props & {
  accounts: ReturnType<typeof flowAccounts>;
  selected: string;
  setSelected(value: string): void;
  onRead(): void;
  segment: Segment;
};

function AccountReadout({ t, accounts, selected, setSelected, segment, locked, draftReady, onProbe, onRead, onClose, error }: ReadoutProps) {
  // Each runner owns its last snapshot. A shared busy guard serializes all three.
  const credits = useCredentialTestRuns(selected, [], onProbe);
  const models = useCredentialTestRuns(selected, [], onProbe);
  const tasks = useCredentialTestRuns(selected, [], onProbe);
  const runs = { credits, models, tasks }[segment];
  const [task, setTask] = useState<{ intent: TaskIntent; projectTitle?: string }>({ intent: "projects" });
  const account = accounts.find(a => a.key === selected);
  const reading = credits.busy || models.busy || tasks.busy;
  const busy = locked || reading;
  const canRead = !busy && draftReady && !!account;
  const read = (flowRead: Read, projectTitle?: string) => {
    if (!canRead || !account) return;
    if (flowRead !== "credits" && flowRead !== "models") setTask({ intent: flowRead, projectTitle });
    onRead();
    void runs.run([{ providerId: account.providerId, request: { flowRead, credentialIds: [account.id] } }]);
  };
  const close = () => {
    credits.cancel();
    models.cancel();
    tasks.cancel();
    onClose();
  };
  const response = runs.responses[0]?.result;
  const result = account && response?.providerId === account.providerId && response.results.length === 1
    ? response.results.find(r => r.providerId === account.providerId && r.credentialId === account.id)
    : undefined;
  const failure = error || runs.error;
  const action = segment === "credits" ? t("验证登录并查积分", "Verify session and credits")
    : segment === "models" ? (result ? t("刷新模型报价", "Refresh model prices") : t("读取模型报价", "Read model prices"))
    : typeof task.intent === "object" ? t("刷新状态", "Refresh status") : t("读取项目", "Read projects");

  function content() {
    if (!response) {
      if (runs.busy || failure) return null;
      return <small className="nt-flow-empty">{segment === "credits"
        ? t("点击下方「验证登录并查积分」执行只读检测。", "Click Verify session and credits below to run a read-only check.")
        : segment === "models"
          ? t("点击下方「读取模型报价」拉取当前账号目录。", "Click Read model prices below to load this account's catalog.")
          : t("点击下方「读取项目」按需查询视频任务状态。", "Click Read projects below to inspect video tasks on demand.")}</small>;
    }
    const mismatch = <Notice tone="danger">{t("查询结果与请求不符，请重新读取。", "Mismatched result. Please read again.")}</Notice>;
    if (!result) return mismatch;
    const data = result.flowWeb;
    if (result.status !== "passed" || !data) return <Notice tone="danger">{result.message}</Notice>;
    if (segment === "tasks") {
      if ((data.kind !== "projects" && data.kind !== "videos") || !matchesTask(data, task.intent)) return mismatch;
      return <FlowWebTasksPanel data={data} {...task} canRead={canRead} readTasks={read} t={t} />;
    }
    if (data.kind !== segment) return mismatch;
    if (data.kind === "models") return <FlowWebModelQuotes key={result.checkedAt} data={data} t={t} />;
    return <div className="nt-flow-stats">
      <div>
        <small>{t("会话状态", "Session")}</small>
        <strong><span aria-hidden style={{ color: "var(--n-success)" }}>● </span>{t("登录有效", "Active")}</strong>
      </div>
      <div>
        <small>{t("可用积分", "Available credits")}</small>
        <strong style={{ fontFamily: "var(--nt-font-mono)", fontVariantNumeric: "tabular-nums" }}>{data.available}</strong>
      </div>
      {data.resetAt ? <div>
        <small>{t("重置时间", "Resets")}</small>
        <time dateTime={data.resetAt}>{new Date(data.resetAt).toLocaleString()}</time>
      </div> : null}
    </div>;
  }

  return <>
    <div className="nt-test-dialog-body">
      <div className="nt-test-dialog-form">
        <div className="nt-flow-account nt-test-case-heading">
          <Select compact aria-label={t("账号", "Account")} value={selected} disabled={busy || accounts.length <= 1}
            onChange={event => setSelected(event.target.value)}>
            <option value="">{t("选择账号", "Select account")}</option>
            {accounts.map(a => <option key={a.key} value={a.key}>{a.name} · {a.providerId}</option>)}
          </Select>
          <Badge>{t("HTTP 只读 · 不扣积分", "HTTP read-only · 0 credits")}</Badge>
        </div>
        {!accounts.length ? <Notice>{t("请先导入并启用 Google Flow 账号。", "Import and enable a Google Flow account first.")}</Notice> : null}
        {!draftReady ? <Notice>{t("请先保存路由草稿。", "Save the route draft first.")}</Notice> : null}
        {reading ? <Notice>{t("正在读取…", "Reading…")}</Notice> : null}
        {failure ? <Notice tone="danger">{failure}</Notice> : null}
        <section className="nt-test-results" role="tabpanel" aria-live="polite">{content()}</section>
      </div>
    </div>
    <div className="u-modal-footer">
      <small className="nt-flow-checked-at">{result
        ? `${t("读取时间", "Checked")} · ${new Date(result.checkedAt).toLocaleString()}`
        : t("尚未读取", "Not checked yet")}</small>
      <div className="n-dialog-actions">
        <Button compact onClick={close}>{t("关闭", "Close")}</Button>
        <Button compact variant="primary" disabled={!canRead}
          onClick={() => segment === "tasks" ? read(task.intent, task.projectTitle) : read(segment)}>
          {action}
        </Button>
      </div>
    </div>
  </>;
}
