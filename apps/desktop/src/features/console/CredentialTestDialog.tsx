import { Button, Checkbox, Dialog, Field, Input, Notice, Switch } from "@neuro/ui";
import { useState, type ComponentProps } from "react";
import type { ConsoleRouteDocument, CredentialTestPolicy, CredentialTestScope } from "../../api/contracts";
import type { PilotProviderProbePanel } from "./PilotProviderProbePanel";
import type { PilotProviderSchedulePanel } from "./PilotProviderSchedulePanel";
import { useCredentialTestDraft } from "./useCredentialTestDraft";
import { testPolicyError, testScopeKey, testScopeModelPolicy } from "./credentialTestPolicyDocument";
import { CredentialTestPlanFields } from "./CredentialTestPlanFields";
import { CredentialTestScopeFields } from "./CredentialTestScopeFields";
import { CredentialTestPlanHeader } from "./CredentialTestPlanHeader";
import { CredentialTestResults } from "./CredentialTestResults";
import { CredentialTestModelSummary } from "./CredentialTestModelSummary";
import { CredentialTestV2Controls } from "./CredentialTestV2Controls";
import { CredentialTestV2Cases } from "./CredentialTestV2Cases";
import { useCredentialTestRuns, type TestProbeAction, type TestResultLoader } from "./useCredentialTestRuns";
import { useTestPlanResults } from "./useTestPlanResults";
import type { TestPlanChange } from "./credentialTestPlansDocument";
import "./CredentialTestV2.css";

type Props = {
  probe: Omit<ComponentProps<typeof PilotProviderProbePanel>, "startProviderProbe">;
  schedule: ComponentProps<typeof PilotProviderSchedulePanel>;
  initialTab: "auto" | "manual";
  document: ConsoleRouteDocument | null;
  initialScope?: CredentialTestScope;
  scopeLocked?: boolean;
  onProbe: TestProbeAction;
  onSave?(scope: CredentialTestScope | CredentialTestScope[], policy: CredentialTestPolicy | null): boolean;
  onLoadResults?: TestResultLoader;
  onPlanChange?(changes: TestPlanChange[]): boolean;
  embedded?: boolean;
  plan?: { id: string; name: string; scopes: CredentialTestScope[]; policy: CredentialTestPolicy; persisted: boolean };
  onSavePlan?(name: string, scopes: CredentialTestScope[], policy: CredentialTestPolicy): boolean;
};

/** V2 Connectivity & Anti-Downgrade Test modal ([测试计划 | IQ 看板] + 3-capsule bar + L1–L3 track). */
export function CredentialTestDialog({
  probe,
  schedule,
  document,
  initialScope,
  scopeLocked = false,
  onProbe,
  onSave,
  onLoadResults,
  embedded = false,
  plan,
  onSavePlan,
}: Props) {
  const { t, section, closePilotActionDialog, providerProbeBusy, providerProbeError } = probe;
  const [tab, setTab] = useState<"plans" | "iq">("plans");
  const [saved, setSaved] = useState(false);
  const [name, setName] = useState(plan?.name ?? "");
  const state = useCredentialTestDraft(document, section, initialScope, scopeLocked, plan);
  const { targets, draft, accounts, models } = state;
  const runs = useCredentialTestRuns(state.selectionKey, targets, onProbe);
  const busy = providerProbeBusy || runs.busy;
  const locked = busy || schedule.editorLocked;
  const lockedAccount = scopeLocked && initialScope?.kind === "account" ? initialScope : null;
  const iqResults = useTestPlanResults(
    lockedAccount ? [lockedAccount.providerId] : section.providerIds,
    onLoadResults,
    !embedded && tab === "iq" && !busy,
    lockedAccount?.id,
  );
  const modelPolicy = testScopeModelPolicy(document, targets);
  const policyError =
    plan && (!name.trim() || new TextEncoder().encode(name).length > 256 || /\p{Cc}/u.test(name))
      ? t("请填写 1–256 字节的计划名称", "Enter a plan name of 1–256 bytes")
      : testPolicyError(draft.policy, modelPolicy);
  const runError =
    policyError ??
    (draft.selected.length === 0 || draft.selected.length > 128
      ? t("请选择 1–128 个账户", "Select 1–128 accounts")
      : state.calls > 128
        ? t("本轮超过 128 次调用", "Round exceeds 128 calls")
        : null);
  const selectedAvailable = draft.selected.every((key) => accounts.some((account) => account.key === key));
  const inherited = state.selection.kind !== "pool" && draft.inherit;
  const unchanged =
    !plan ||
    (plan.persisted &&
      name === plan.name &&
      JSON.stringify(draft.policy) === JSON.stringify(plan.policy) &&
      JSON.stringify(targets.map(testScopeKey).sort()) === JSON.stringify(plan.scopes.map(testScopeKey).sort()));
  const canRun =
    !locked &&
    state.available &&
    !runError &&
    unchanged &&
    selectedAvailable &&
    !probe.draftDirty &&
    probe.draftMatchesActiveRevision;
  const canSave =
    !locked &&
    state.available &&
    targets.length <= 128 &&
    (!policyError || inherited) &&
    (!draft.mixed || inherited) &&
    (plan ? !!onSavePlan : !!onSave);
  const save = () => {
    if (!canSave) return;
    if (
      plan
        ? onSavePlan?.(name.trim(), targets, draft.policy)
        : onSave?.(targets.length === 1 ? targets[0] : targets, inherited ? null : draft.policy)
    ) {
      setSaved(true);
    }
  };
  const run = () => {
    if (canRun) {
      void runs.run(
        plan
          ? [...new Set(targets.map((scope) => scope.providerId))]
              .map((providerId) => ({
                providerId,
                request: {
                  planId: plan.id,
                  credentialIds: accounts
                    .filter((account) => account.providerId === providerId && draft.selected.includes(account.key))
                    .map((account) => account.id),
                },
              }))
              .filter((invocation) => invocation.request.credentialIds.length > 0)
          : state.invocations,
      );
    }
  };
  const close = () => {
    runs.cancel();
    closePilotActionDialog();
  };
  const feedbackError = embedded ? policyError : (runs.error ?? providerProbeError ?? runError);
  const feedback = feedbackError ?? (saved ? t("已更新", "Updated") : "");

  if (embedded) {
    return (
      <>
        <div className="nt-test-dialog-body" role="group" aria-label={t("测试计划配置", "Test plan configuration")}>
          <div className="nt-test-dialog-form">
            {plan ? (
              <CredentialTestPlanHeader
                name={name}
                onNameChange={setName}
                state={state}
                locked={locked}
                t={t}
                onChange={() => setSaved(false)}
              />
            ) : (
              <CredentialTestScopeFields state={state} locked={locked} t={t} onChange={() => setSaved(false)} />
            )}

            <fieldset
              className="nt-dlg-sheet nt-pool-test-schedule"
              disabled={locked || inherited || !state.available}
              style={{ border: 0, margin: 0, padding: 0 }}
            >
              <div className="nt-catalog-sheet-row" style={{ display: "flex", alignItems: "center", gap: 8 }}>
                <Field label={t("执行间隔（分钟）", "Interval (minutes)")}>
                  <Input
                    compact
                    type="number"
                    min={1}
                    max={10_080}
                    step={1}
                    value={draft.policy.intervalMinutes || ""}
                    aria-invalid={
                      !Number.isInteger(draft.policy.intervalMinutes) ||
                      draft.policy.intervalMinutes < 1 ||
                      draft.policy.intervalMinutes > 10_080
                    }
                    onChange={(event) => {
                      state.updatePolicy({ ...draft.policy, intervalMinutes: Number(event.target.value) });
                      setSaved(false);
                    }}
                  />
                </Field>
                <Switch
                  aria-label={t("启用自动测试", "Enable automatic tests")}
                  checked={draft.policy.automaticEnabled}
                  disabled={locked || inherited || !state.available}
                  onChange={(event) => {
                    state.updatePolicy({ ...draft.policy, automaticEnabled: event.target.checked });
                    setSaved(false);
                  }}
                />
              </div>
            </fieldset>

            {!plan && state.selection.kind !== "pool" && state.available ? (
              <Checkbox
                label={t("继承", "Inherit")}
                checked={draft.inherit}
                disabled={locked}
                onChange={(event) => {
                  state.setInheritance(event.target.checked);
                  setSaved(false);
                }}
              />
            ) : null}

            <CredentialTestPlanFields
              modelPolicy={modelPolicy}
              policy={draft.policy}
              models={models}
              configuredModels={state.configuredModels}
              locked={locked || inherited || !state.available}
              t={t}
              onChange={(policy) => {
                state.updatePolicy(policy);
                setSaved(false);
              }}
            />
          </div>
        </div>

        <div className="u-modal-footer nt-test-dialog-footer">
          <div
            className="nt-test-footer-status"
            tabIndex={feedback ? 0 : undefined}
            aria-label={feedback ? t("测试状态", "Test status") : undefined}
          >
            {feedback ? <Notice tone={feedbackError ? "danger" : "success"}>{feedback}</Notice> : null}
          </div>
          <div className="n-dialog-actions">
            <Button compact onClick={close}>
              {t("关闭", "Close")}
            </Button>
            <Button compact variant="primary" disabled={!canSave} onClick={save}>
              {plan ? t("保存计划", "Save plan") : t("保存", "Save")}
            </Button>
          </div>
        </div>
      </>
    );
  }

  const mergedIqResults = [
    ...iqResults.summaryResults,
    ...runs.responses.flatMap((entry) => entry.result.results),
  ];

  return (
    <Dialog
      open
      title={t("连通与防降智测试", "Connectivity & IQ test")}
      closeLabel={t("关闭测试弹窗", "Close test dialog")}
      className="nt-pool-test-dialog u-modal--540"
      onOpenChange={(open) => {
        if (!open) close();
      }}
    >
      <div
        className="u-modal-head-right u-segments"
        role="tablist"
        aria-label={t("测试页面", "Test pages")}
      >
        <button
          type="button"
          role="tab"
          aria-selected={tab === "plans"}
          disabled={busy}
          onClick={() => setTab("plans")}
        >
          {t("测试计划", "Test plans")}
        </button>
        <button
          type="button"
          role="tab"
          aria-selected={tab === "iq"}
          disabled={busy}
          onClick={() => setTab("iq")}
        >
          {t("IQ 看板", "IQ board")}
        </button>
      </div>

      {tab === "iq" ? (
        <>
          <div className="nt-test-dialog-body">
            <CredentialTestModelSummary results={mergedIqResults} t={t} />
          </div>
          <div className="u-modal-footer nt-test-dialog-footer">
            <div className="nt-test-footer-status">
              {iqResults.error ? <Notice tone="danger">{iqResults.error}</Notice> : null}
            </div>
            <div className="n-dialog-actions">
              <Button compact onClick={close}>
                {t("取消", "Cancel")}
              </Button>
            </div>
          </div>
        </>
      ) : (
        <>
          <div
            className="nt-test-dialog-body"
            role="group"
            aria-label={t("测试计划配置", "Test plan configuration")}
          >
            <div className="nt-test-dialog-form">
              <CredentialTestV2Controls
                state={state}
                modelPolicy={modelPolicy}
                locked={locked}
                policyLocked={locked || inherited || !state.available}
                t={t}
                onChange={() => setSaved(false)}
              />

              <CredentialTestV2Cases
                policy={draft.policy}
                locked={locked || inherited || !state.available}
                t={t}
                onChange={(policy) => {
                  state.updatePolicy(policy);
                  setSaved(false);
                }}
              />

              {busy || runs.responses.length > 0 ? (
                <CredentialTestResults
                  response={null}
                  responses={runs.responses}
                  accounts={accounts}
                  busy={busy}
                  error={null}
                  t={t}
                  planId={null}
                />
              ) : null}
            </div>
          </div>

          <div className="u-modal-footer nt-test-dialog-footer">
            <div className="nt-test-footer-left">
              <button
                type="button"
                className="nt-v2-run-btn"
                disabled={!canRun}
                onClick={run}
              >
                {busy ? t("运行中…", "Running…") : t("运行", "Run")}
              </button>
              <div
                className="nt-test-footer-status"
                tabIndex={feedback ? 0 : undefined}
                aria-label={feedback ? t("测试状态", "Test status") : undefined}
              >
                {feedback ? (
                  <Notice tone={feedbackError ? "danger" : "success"}>{feedback}</Notice>
                ) : null}
              </div>
            </div>
            <div className="n-dialog-actions">
              <Button compact onClick={close}>
                {t("取消", "Cancel")}
              </Button>
              <Button compact variant="primary" disabled={!canSave} onClick={save}>
                {t("保存", "Save")}
              </Button>
            </div>
          </div>
        </>
      )}
    </Dialog>
  );
}
