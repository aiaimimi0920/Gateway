import { Button, Dialog, Field, Notice, Select } from "@neuro/ui";
import { useState } from "react";
import type { ConsoleRouteDocument, ConsoleCredentialProbeResult } from "../../api/contracts";
import type { ConsoleProviderProbeRequest } from "../../api/contracts/credentials";
import { FlowWebModelQuotes } from "./FlowWebModelQuotes";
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

function Readout({ result, t, canRead, read, intent }: {
  result: ConsoleCredentialProbeResult;
  t: Props["t"];
  canRead: boolean;
  read(operation: Read): void;
  intent: Read;
}) {
  const data = result.flowWeb;
  if (result.status !== "passed" || !data) return <Notice tone="danger">{result.message}</Notice>;
  const single = typeof intent === "object" && "video" in intent ? intent.video : undefined;
  const projectId = typeof intent === "object" && "videos" in intent ? intent.videos : single?.projectId;
  const matches = data.kind === "videos"
    ? data.projectId === projectId && (!single || (!data.truncated && data.videos.length <= 1
      && data.videos.every(video => video.mediaId === single.mediaId)))
    : data.kind === intent;
  if (!matches) {
    return <Notice tone="danger">{t("查询结果与请求不符，请重新读取。", "Mismatched result. Please read again.")}</Notice>;
  }
  const labels = {
    running: t("处理中", "In progress"), completed: t("已完成", "Completed"),
    failed: t("失败", "Failed"), unknown: t("状态未知", "Unknown status"),
  };
  return <section className="nt-test-results" aria-live="polite">
    {data.kind === "credits" ? <>
      <h3>{t("可用积分", "Available credits")} · {data.available}</h3>
      {data.resetAt ? <p>{t("重置时间", "Resets")} · {new Date(data.resetAt).toLocaleString()}</p> : null}
    </> : data.kind === "models" ? <FlowWebModelQuotes key={result.checkedAt} data={data} t={t} /> :
    data.kind === "videos" ? <>
      <div className="nt-test-case-heading">
        <h3>{single ? t("任务详情", "Task details") : <>{t("视频任务", "Video tasks")} · {data.videos.length}{data.truncated ? "+" : ""}</>}</h3>
        {single ? <Button compact disabled={!canRead} onClick={() => read({ videos: data.projectId })}>
          {t("返回列表", "Back to list")}
        </Button> : null}
        <Button compact disabled={!canRead} onClick={() => read(intent)}>
          {t("刷新状态", "Refresh status")}
        </Button>
      </div>
      <small>{t("项目 ID", "Project ID")} · {data.projectId}</small>
      {!data.videos.length ? single ? <>
        <p>{t("媒体 ID", "Media ID")} · {single.mediaId}</p>
        <Notice>{t("本次未查到此任务，无法判断是否完成或失败。", "Task not found in this snapshot. Its outcome is unknown.")}</Notice>
      </> : <p>{t("本次未查到可识别的视频任务。", "No identifiable video tasks returned.")}</p> : null}
      <div className="nt-test-cases">{data.videos.map(video => <article key={video.mediaId}>
        <div className="nt-test-case-heading">
          <strong>{labels[video.status]}</strong>
          {video.createdAt ? <small>{new Date(video.createdAt).toLocaleString()}</small> : null}
          {!single ? <Button compact disabled={!canRead}
            onClick={() => read({ video: { projectId: data.projectId, mediaId: video.mediaId } })}>
            {t("单独查看", "View task")}
          </Button> : null}
        </div>
        <p>{t("媒体 ID", "Media ID")} · {video.mediaId}</p>
      </article>)}</div>
      {data.truncated ? <p>{t("只显示前 50 个视频任务。", "Showing the first 50 video tasks.")}</p> : null}
    </> : <>
      <h3>{t("项目", "Projects")} · {data.projects.length}{data.truncated ? "+" : ""}</h3>
      {data.projects.length === 0 ? <p>{t("暂无项目", "No projects")}</p> : null}
      <div className="nt-test-cases">{data.projects.map(project => <article key={project.id}>
        <div className="nt-test-case-heading">
          <p>{project.title ?? project.id}</p>
          <Button compact disabled={!canRead} onClick={() => read({ videos: project.id })}>
            {t("查询视频任务", "Check video tasks")}
          </Button>
        </div>
        {project.title ? <small>{project.id}</small> : null}
      </article>)}</div>
      {data.truncated ? <p>{t("只显示前 50 个项目。", "Showing the first 50 projects.")}</p> : null}
    </>}
    <small>{t("读取时间", "Checked")} · {new Date(result.checkedAt).toLocaleString()}</small>
  </section>;
}

export function FlowWebProbeDialog({ document, providerIds, accountId, authorizationContext, t, onProbe, onClose, locked, draftReady, error }: Props) {
  const accounts = providerIds.flatMap(providerId => {
    const context = testProviderContext(document, providerId);
    if (!context || context.provider.enabled === false || !isFlowWebPool(document, providerId)) return [];
    return context.accounts.filter(a => a.enabled && (accountId === undefined || a.id === accountId))
      .map(a => ({ ...a, providerId, key: JSON.stringify([providerId, a.id]) }));
  });
  const [selected, setSelected] = useState(accounts.length === 1 ? accounts[0].key : "");
  const [intent, setIntent] = useState<Read>();
  const account = accounts.find(a => a.key === selected);
  const runs = useCredentialTestRuns(JSON.stringify([selected, draftReady, authorizationContext]), [], onProbe);
  const busy = locked || runs.busy;
  const canRead = !busy && draftReady && !!account;
  const response = runs.responses.at(-1)?.result;
  const result = account && response?.providerId === account.providerId && response.results.length === 1
    ? response.results.find(r => r.providerId === account.providerId && r.credentialId === account.id)
    : undefined;
  const read = (flowRead: Read) => {
    if (!canRead || !account) return;
    setIntent(flowRead);
    void runs.run([{ providerId: account.providerId, request: { flowRead, credentialIds: [account.id] } }]);
  };
  const close = () => { runs.cancel(); onClose(); };
  return <Dialog open title={t("Google Flow · 账号检查", "Google Flow · Account check")}
    closeLabel={t("关闭测试弹窗", "Close test dialog")} className="nt-pool-test-dialog nt-flow-probe u-modal--540"
    onOpenChange={open => { if (!open) close(); }}>
    <div className="nt-test-dialog-body">
      <div className="nt-test-dialog-form">
        <Field label={t("账号", "Account")}>
          <Select compact value={selected} disabled={busy || accounts.length <= 1} onChange={event => setSelected(event.target.value)}>
            <option value="">{t("选择账号", "Select account")}</option>
            {accounts.map(a => <option key={a.key} value={a.key}>{a.name} · {a.providerId}</option>)}
          </Select>
        </Field>
        <p>{t("通过 HTTP 只读查询，不会启动浏览器或消耗生成积分。图片和视频生成需要官网验证，暂不可用。",
          "Read-only HTTP checks use no browser or generation credits. Image and video generation require website verification and are unavailable.")}</p>
        {!accounts.length ? <Notice>{t("请先导入并启用 Google Flow 账号。", "Import and enable a Google Flow account first.")}</Notice> : null}
        {!draftReady ? <Notice>{t("请先保存路由草稿。", "Save the route draft first.")}</Notice> : null}
        {runs.busy ? <Notice>{t("正在读取…", "Reading…")}</Notice> : null}
        {error || runs.error ? <Notice tone="danger">{error || runs.error}</Notice> : null}
        {result && intent && draftReady
          ? <Readout result={result} t={t} read={read} intent={intent} canRead={canRead} /> : null}
      </div>
    </div>
    <div className="u-modal-footer">
      <div className="n-dialog-actions">
        <Button compact onClick={close}>{t("关闭", "Close")}</Button>
        <Button compact disabled={!canRead} onClick={() => read("models")}>{t("模型报价", "Model prices")}</Button>
        <Button compact disabled={!canRead} onClick={() => read("projects")}>
          {result?.flowWeb?.kind === "videos" ? t("返回项目", "Back to projects") : t("读取项目", "Read projects")}
        </Button>
        <Button compact disabled={!canRead} variant="primary" onClick={() => read("credits")}>
          {t("验证登录并查积分", "Verify session and credits")}
        </Button>
      </div>
    </div>
  </Dialog>;
}
