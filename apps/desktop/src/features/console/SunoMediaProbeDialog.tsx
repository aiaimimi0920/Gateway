import { Button, ConfirmDialog, Dialog, Field, Notice, Select, Textarea } from "@neuro/ui";
import { useEffect, useState } from "react";
import type { ConsoleProviderProbeRequest, ConsoleRouteDocument } from "../../api/contracts";
import { sessionMaterialTarget } from "./providerSessionTarget";
import { isRecord } from "./routeDocument";
import { testProviderContext } from "./credentialTestPolicyDocument";
import { useCredentialTestRuns, type TestProbeAction } from "./useCredentialTestRuns";
import { sunoProbeModels } from "./sunoProbeModels";

type Props = { document: ConsoleRouteDocument | null; providerId: string; credentialId: string;
  activeRevision: string | null;
  authorizationContext?: string | null;
  t(zh: string, en: string): string; onProbe: TestProbeAction; onClose(): void;
  locked: boolean; draftReady: boolean; error: string | null };

/** Every one-account music generation needs fresh, non-persistent cost consent. */
export function SunoMediaProbeDialog({ document, providerId, credentialId, activeRevision, authorizationContext, t, onProbe, onClose, locked, draftReady, error }: Props) {
  const context = testProviderContext(document, providerId), account = context?.accounts.find(row => row.id === credentialId);
  const credential = context?.credentials.find(row => row.id === credentialId);
  const { credentials: _credentials, ...provider } = context?.provider ?? {};
  const identity = JSON.stringify([providerId, credentialId, activeRevision, authorizationContext, provider, credential]);
  const [selected, setSelected] = useState(""), [prompt, setPrompt] = useState("");
  const [pending, setPending] = useState<{ identity: string; request: ConsoleProviderProbeRequest } | null>(null);
  const runs = useCredentialTestRuns(identity, [], onProbe);
  useEffect(() => { setSelected(""); }, [identity]);
  const models = context && credential ? sunoProbeModels(context.provider, credential) : [];
  const model = models.includes(selected) ? selected : models[0] ?? "";
  let targetError: string | null = null;
  try {
    if (!document) throw new Error(t("配置不可用。", "Configuration unavailable."));
    const target = sessionMaterialTarget(document, providerId, credentialId, { product: "suno-web" });
    const flow = target.provider.call_flow ?? target.provider.callFlow;
    if (!isRecord(flow) || flow.special_adapter !== "suno_web") throw new Error(t("此账号尚未启用 Suno Web 执行器。", "This account has not enabled the Suno Web executor."));
    const modes = target.credential.endpoint_execution_modes ?? target.provider.endpoint_execution_modes;
    const mode = (isRecord(modes) ? modes.music_generations : undefined) ?? target.credential.execution_mode ?? target.provider.execution_mode ?? "direct_http";
    if (mode !== "direct_http" && mode !== "browser_backed") throw new Error(t("此音乐测试的执行模式无效。", "The execution mode for this music test is invalid."));
  } catch (cause) { targetError = cause instanceof Error ? cause.message : String(cause); }
  const request: ConsoleProviderProbeRequest = { prompt, model, credentialIds: [credentialId], media: { operation: "music", confirmCharge: true, parameters: {} } };
  const requestKey = JSON.stringify(request);
  useEffect(() => { setPending(null); }, [identity, requestKey, draftReady]);
  const busy = locked || runs.busy, targetReady = !targetError && context?.provider.enabled !== false && account?.enabled === true;
  const canRun = !busy && draftReady && !!activeRevision && targetReady && !!model && !!prompt.trim() && new TextEncoder().encode(prompt).length <= 8192;
  const close = () => { runs.cancel(); setPending(null); onClose(); };
  const confirm = async () => {
    const saved = pending; setPending(null);
    if (!canRun || !saved || saved.identity !== identity || JSON.stringify(saved.request) !== requestKey) return;
    await runs.run([{ providerId, request: saved.request }]);
  };
  const result = runs.responses.at(-1)?.result.results.find(row => row.credentialId === credentialId);
  return (
    <Dialog
      open
      title={t(`音乐测试 · ${account?.name ?? credentialId}`, `Music test · ${account?.name ?? credentialId}`)}
      closeLabel={t("关闭测试弹窗", "Close test dialog")}
      className="nt-media-probe-dialog u-modal--400"
      onOpenChange={(open) => {
        if (!open) close();
      }}
    >
      <div className="nt-test-dialog-body">
        <div className="nt-test-dialog-form">
          <div className="nt-dlg-sheet">
            <div className="nt-catalog-sheet-row">
              <Field label={t("模型", "Model")}>
                <Select
                  compact
                  value={model}
                  disabled={busy || !models.length}
                  onChange={(event) => setSelected(event.target.value)}
                >
                  {models.length ? (
                    models.map((value) => <option key={value}>{value}</option>)
                  ) : (
                    <option value="">{t("没有匹配的已配置模型", "No matching configured model")}</option>
                  )}
                </Select>
              </Field>
            </div>
          </div>
          <Field label={t("提示词", "Prompt")}>
            <Textarea
              compact
              rows={3}
              value={prompt}
              maxLength={6000}
              disabled={busy}
              onChange={(event) => setPrompt(event.target.value)}
            />
          </Field>
          {!draftReady || !activeRevision ? (
            <Notice tone="warning">{t("请先保存当前路由草稿，再运行测试。", "Save the route draft before running tests.")}</Notice>
          ) : null}
          {!targetReady ? (
            <Notice tone="danger">{targetError ?? t("账号已停用或不存在。", "The account is disabled or missing.")}</Notice>
          ) : null}
          {error ?? runs.error ? <Notice tone="danger">{error ?? runs.error}</Notice> : null}
          {result ? (
            <Notice tone={result.status === "passed" ? "success" : result.status === "failed" ? "danger" : "warning"}>
              {result.message}
            </Notice>
          ) : null}
        </div>
      </div>
      <div className="u-modal-footer n-dialog-actions">
        <Button compact onClick={close}>
          {t("关闭", "Close")}
        </Button>
        <Button
          compact
          variant="primary"
          aria-label={t("运行测试", "Run tests")}
          disabled={!canRun}
          loading={runs.busy}
          onClick={() => {
            if (canRun) setPending({ identity, request });
          }}
        >
          {t("运行", "Run")}
        </Button>
      </div>
      <ConfirmDialog
        open={!!pending}
        onOpenChange={(open) => {
          if (!open) setPending(null);
        }}
        title={t("确认音乐生成", "Confirm music generation")}
        description=""
        confirmLabel={t("确认生成", "Confirm generation")}
        cancelLabel={t("取消", "Cancel")}
        confirmDisabled={!canRun || pending?.identity !== identity}
        onConfirm={confirm}
      >
        <div className="u-confirm-strip u-confirm-strip--warn">
          <strong>{account?.name ?? credentialId}</strong>
          <span>{model}</span>
        </div>
        <small className="n-muted">
          {t(
            "可能消耗生成额度，扣额未知。不执行另收费的下载或转换。关闭本地等待无法撤回已受理的任务，也不保证退费。",
            "May consume generation quota; charge unknown. No separately billed download or conversion. Closing local wait does not revoke an accepted task or guarantee a refund.",
          )}
        </small>
      </ConfirmDialog>
    </Dialog>
  );
}
