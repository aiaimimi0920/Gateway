import { Button, Dialog, Field, Notice, Select } from "@neuro/ui";
import { useState } from "react";
import type { ConsoleRouteDocument, ConsoleCredentialProbeResult } from "../../api/contracts";
import type { FlowModelCatalog } from "../../api/contracts/credentials";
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

function ModelQuotes({ data, t }: { data: FlowModelCatalog; t: Props["t"] }) {
  const [familyIndex, setFamilyIndex] = useState(0);
  const [variantIndex, setVariantIndex] = useState(0);
  const family = data.families[familyIndex];
  const variant = family.variants[variantIndex];
  return <>
    <h3>{t("模型目录", "Model catalog")} · {data.families.length}</h3>
    <Field label={t("模型系列", "Model family")}>
      <Select compact value={String(familyIndex)} onChange={event => {
        setFamilyIndex(Number(event.target.value));
        setVariantIndex(0);
      }}>
        {data.families.map((row, i) => <option key={i} value={String(i)}>
          {row.kind === "image" ? t("图片", "Image") : t("视频", "Video")} · {row.title}
        </option>)}
      </Select>
    </Field>
    <Field label={t("规格", "Variant")}>
      <Select compact value={String(variantIndex)} disabled={family.variants.length === 1}
        onChange={event => setVariantIndex(Number(event.target.value))}>
        {family.variants.map((item, i) => <option key={item.id} value={String(i)}>{item.id}</option>)}
      </Select>
    </Field>
    <p>{t("目录报价", "Quoted credits")} · {variant.credits ?? t("未提供", "Not listed")}
      {" · "}{t("可用积分", "Available credits")} · {data.available}</p>
    {family.enabled !== true ? <Notice>{family.enabled === false
      ? t("官网目录标记为未启用。", "Disabled in the catalog.")
      : t("官网未标明是否启用。", "Availability not specified.")}</Notice> : null}
    <p>{t("仅供估算，不代表可调用，也不会添加路由。", "Estimates only. This does not enable generation or add routes.")}</p>
  </>;
}

function Readout({ result, t }: { result: ConsoleCredentialProbeResult; t: Props["t"] }) {
  const data = result.flowWeb;
  if (result.status !== "passed" || !data) return <Notice tone="danger">{result.message}</Notice>;
  return <section className="nt-test-results" aria-live="polite">
    {data.kind === "credits" ? <>
      <h3>{t("可用积分", "Available credits")} · {data.available}</h3>
      {data.resetAt ? <p>{t("重置时间", "Resets")} · {new Date(data.resetAt).toLocaleString()}</p> : null}
    </> : data.kind === "models" ? <ModelQuotes key={result.checkedAt} data={data} t={t} /> : <>
      <h3>{t("项目", "Projects")} · {data.projects.length}{data.truncated ? "+" : ""}</h3>
      {data.projects.length === 0 ? <p>{t("暂无项目", "No projects")}</p> : null}
      <ul>{data.projects.map(project => <li key={project.id}>{project.title ?? project.id}</li>)}</ul>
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
  const account = accounts.find(a => a.key === selected);
  const runs = useCredentialTestRuns(JSON.stringify([selected, draftReady, authorizationContext]), [], onProbe);
  const busy = locked || runs.busy;
  const canRead = !busy && draftReady && !!account;
  const response = runs.responses.at(-1)?.result;
  const result = account && response?.providerId === account.providerId && response.results.length === 1
    ? response.results.find(r => r.providerId === account.providerId && r.credentialId === account.id)
    : undefined;
  const read = (flowRead: "credits" | "projects" | "models") => {
    if (!canRead || !account) return;
    void runs.run([{ providerId: account.providerId, request: { flowRead, credentialIds: [account.id] } }]);
  };
  const close = () => { runs.cancel(); onClose(); };
  return <Dialog open title={t("Google Flow · 账号检查", "Google Flow · Account check")}
    closeLabel={t("关闭测试弹窗", "Close test dialog")} className="nt-media-probe-dialog u-modal--540"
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
        {result && draftReady ? <Readout result={result} t={t} /> : null}
      </div>
    </div>
    <div className="u-modal-footer">
      <div className="n-dialog-actions">
        <Button compact onClick={close}>{t("关闭", "Close")}</Button>
        <Button compact disabled={!canRead} onClick={() => read("models")}>{t("模型报价", "Model prices")}</Button>
        <Button compact disabled={!canRead} onClick={() => read("projects")}>{t("读取项目", "Read projects")}</Button>
        <Button compact disabled={!canRead} variant="primary" onClick={() => read("credits")}>
          {t("验证登录并查积分", "Verify session and credits")}
        </Button>
      </div>
    </div>
  </Dialog>;
}
