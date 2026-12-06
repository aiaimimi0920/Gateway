import { Checkbox, CheckboxGroup, MultiSelect, Switch } from "@neuro/ui";
import { useRef, useState } from "react";
import type { TranslateFn } from "./accountsLedgerTypes";
import { modelIdLimit, validModelId, type ModelIdPolicy } from "./providerModelId";
import type { useCredentialTestDraft } from "./useCredentialTestDraft";

type Props = {
  state: ReturnType<typeof useCredentialTestDraft>;
  modelPolicy: ModelIdPolicy;
  locked: boolean;
  policyLocked: boolean;
  t: TranslateFn;
  onChange(): void;
};

/** Single-row 3-capsule control bar ([范围] [模型] [15m + Switch]) with inline pickers. */
export function CredentialTestV2Controls({
  state,
  modelPolicy,
  locked,
  policyLocked,
  t,
  onChange,
}: Props) {
  const { draft, models, configuredModels } = state;
  const { policy } = draft;
  const [modelOpen, setModelOpen] = useState(false);
  const [modelSearch, setModelSearch] = useState("");
  const [modelInput, setModelInput] = useState("");
  const [sessionModels, setSessionModels] = useState(models);
  const modelTriggerRef = useRef<HTMLButtonElement | null>(null);

  const candidates = [...new Set([...sessionModels, ...models])];
  const selectedModels = policy.modelSelection === "all" ? configuredModels : policy.models;
  const rememberModels = () => setSessionModels(candidates);
  const changeModels = (values: string[]) => {
    rememberModels();
    state.updatePolicy({ ...policy, modelSelection: "selected", models: values });
    onChange();
  };
  const toggleModel = (id: string, checked: boolean) => {
    rememberModels();
    const base = policy.modelSelection === "all" ? configuredModels : policy.models;
    const next = checked ? [...new Set([...base, id])] : base.filter((entry) => entry !== id);
    state.updatePolicy({ ...policy, modelSelection: "selected", models: next });
    onChange();
  };
  const addCustomModel = () => {
    const trimmed = modelInput.trim();
    if (!validModelId(trimmed, modelPolicy)) return;
    setSessionModels([...new Set([...candidates, trimmed])]);
    const base = policy.modelSelection === "all" ? [] : policy.models;
    state.updatePolicy({
      ...policy,
      modelSelection: "selected",
      models: [...new Set([...base, trimmed])],
    });
    setModelInput("");
    onChange();
  };

  const poolTotal = state.options.filter((opt) => opt.scope.kind === "account").length;
  const secondary = state.options.filter((opt) => opt.scope.kind === state.selection.kind);
  const subpoolChoices = secondary.map((opt) => ({
    value: opt.key,
    label: opt.label.replace(/^子池 · /, ""),
  }));
  const intervalInvalid =
    !Number.isInteger(policy.intervalMinutes) ||
    policy.intervalMinutes < 1 ||
    policy.intervalMinutes > 10_080;

  const modelSummary =
    policy.modelSelection === "all"
      ? configuredModels.length === 1
        ? configuredModels[0]
        : configuredModels.length > 1
          ? t(`全部模型 (${configuredModels.length})`, `All (${configuredModels.length})`)
          : t("全部模型", "All models")
      : policy.models.length === 0
        ? t("未选模型", "No models")
        : policy.models.length === 1
          ? policy.models[0]
          : `${policy.models[0]} +${policy.models.length - 1}`;

  const normalizedFilter = modelSearch.trim().toLowerCase();
  const visibleCandidates = normalizedFilter
    ? candidates.filter((id) => id.toLowerCase().includes(normalizedFilter))
    : candidates;

  const showInherit = state.selection.kind !== "pool" && state.available;
  const showSubRow =
    draft.mixed ||
    showInherit ||
    (!state.scopeLocked && (state.selection.kind === "subpool" || state.selection.kind === "account"));

  return (
    <>
      <div className="nt-v2-test-topgrid">
        <div className="nt-v2-test-cap nt-v2-test-cap--span4">
          <span className="nt-v2-test-cap__prefix">{t("范围", "Scope")}</span>
          {state.scopeLocked ? (
            <span
              className="nt-v2-test-cap__static"
              aria-label={t("固定账户", "Fixed account")}
              title={state.allAccounts[0]?.name ?? state.targets[0]?.providerId}
            >
              {t("账户", "Account")} · {state.allAccounts[0]?.name ?? state.targets[0]?.providerId}
            </span>
          ) : (
            <select
              className="nt-v2-test-cap__select"
              aria-label={t("策略配置对象", "Policy scope")}
              disabled={locked}
              value={state.selection.kind}
              onChange={(event) => {
                state.changeKind(event.target.value as "pool" | "subpool" | "account");
                onChange();
              }}
            >
              <option value="pool">
                {poolTotal > 0
                  ? t(`全池 ${poolTotal} 号`, `Pool (${poolTotal})`)
                  : t("全池", "Pool")}
              </option>
              <option value="subpool">{t("子池", "Subpools")}</option>
              <option value="account">{t("账户", "Account")}</option>
            </select>
          )}
        </div>

        <div className="nt-v2-test-cap nt-v2-test-cap--span5">
          <span className="nt-v2-test-cap__prefix">{t("模型", "Models")}</span>
          <button
            ref={modelTriggerRef}
            type="button"
            className="nt-v2-test-cap__trigger"
            aria-label={t("测试模型选择", "Test model selection")}
            aria-expanded={modelOpen}
            disabled={policyLocked}
            onClick={() => setModelOpen((prev) => !prev)}
          >
            <span className="nt-v2-test-cap__val">{modelSummary}</span>
            <span className="nt-v2-test-cap__caret" aria-hidden="true">
              {modelOpen ? "▴" : "▾"}
            </span>
          </button>
        </div>

        <div
          className="nt-v2-test-cap nt-v2-test-cap--span3 nt-v2-test-cap--sched"
          data-invalid={intervalInvalid ? "true" : undefined}
        >
          <label className="nt-v2-test-sched-wrap">
            <input
              type="number"
              className="nt-v2-test-sched-input"
              aria-label={t("执行间隔（分钟）", "Interval (minutes)")}
              min={1}
              max={10_080}
              step={1}
              disabled={policyLocked}
              value={policy.intervalMinutes || ""}
              aria-invalid={intervalInvalid ? "true" : undefined}
              onChange={(event) => {
                state.updatePolicy({ ...policy, intervalMinutes: Number(event.target.value) });
                onChange();
              }}
            />
            <span className="nt-v2-test-sched-unit" aria-hidden="true">
              m
            </span>
          </label>
          <Switch
            aria-label={t("启用自动测试", "Enable automatic tests")}
            checked={policy.automaticEnabled}
            disabled={policyLocked}
            onChange={(event) => {
              state.updatePolicy({ ...policy, automaticEnabled: event.target.checked });
              onChange();
            }}
          />
        </div>
      </div>

      {showSubRow ? (
        <div className={`nt-v2-subrow ${state.scopeLocked ? "nt-v2-subrow--end" : ""}`.trim()}>
          {!state.scopeLocked && state.selection.kind === "subpool" ? (
            <div style={{ minWidth: 0, flex: "1 1 auto" }}>
              {secondary.length > 6 ? (
                <MultiSelect
                  compact
                  label={t("选择子池", "Select subpools")}
                  options={subpoolChoices}
                  values={state.selection.keys}
                  onValuesChange={(values) => {
                    state.changeKeys(values);
                    onChange();
                  }}
                  disabled={locked}
                  formatSummary={(count) => t(`已选 ${count} 项`, `${count} selected`)}
                  search={{
                    label: t("搜索子池", "Search subpools"),
                    emptyMessage: t("无匹配项", "No matches"),
                  }}
                />
              ) : subpoolChoices.length > 0 ? (
                <CheckboxGroup
                  label={t("选择子池", "Select subpools")}
                  options={subpoolChoices}
                  values={state.selection.keys}
                  onValuesChange={(values) => {
                    state.changeKeys(values);
                    onChange();
                  }}
                  disabled={locked}
                />
              ) : (
                <span className="n-muted">{t("暂无子池", "No subpools")}</span>
              )}
            </div>
          ) : null}

          {!state.scopeLocked && state.selection.kind === "account" ? (
            <div className="nt-v2-test-cap" style={{ flex: "1 1 220px", maxWidth: 320 }}>
              <span className="nt-v2-test-cap__prefix">{t("账户", "Account")}</span>
              <select
                className="nt-v2-test-cap__select"
                aria-label={t("选择账户", "Select account")}
                disabled={locked}
                value={state.selection.keys[0] ?? ""}
                onChange={(event) => {
                  state.changeKeys(event.target.value ? [event.target.value] : []);
                  onChange();
                }}
              >
                <option value="">{t("选择账户", "Select account")}</option>
                {secondary.map((opt) => (
                  <option key={opt.key} value={opt.key}>
                    {opt.label.replace(/^账户 · /, "")}
                  </option>
                ))}
              </select>
            </div>
          ) : null}

          <div style={{ display: "inline-flex", alignItems: "center", gap: 8, marginLeft: "auto" }}>
            {draft.mixed ? <span className="n-muted">{t("配置不同", "Mixed settings")}</span> : null}
            {showInherit ? (
              <Checkbox
                label={t("继承", "Inherit")}
                checked={draft.inherit}
                disabled={locked}
                onChange={(event) => {
                  state.setInheritance(event.target.checked);
                  onChange();
                }}
              />
            ) : null}
          </div>
        </div>
      ) : null}

      {modelOpen && !policyLocked ? (
        <div
          className="nt-v2-model-drawer"
          role="region"
          aria-label={t("模型列表面板", "Model picker")}
          onKeyDown={(event) => {
            if (event.key === "Escape") {
              event.stopPropagation();
              setModelOpen(false);
              modelTriggerRef.current?.focus();
            }
          }}
        >
          <div className="nt-v2-model-drawer__head">
            <Checkbox
              label={t("全部模型", "All models")}
              checked={policy.modelSelection === "all"}
              onChange={(event) => {
                rememberModels();
                state.updatePolicy({
                  ...policy,
                  modelSelection: event.target.checked ? "all" : "selected",
                  models: policy.models.length ? policy.models : configuredModels,
                });
                onChange();
              }}
            />
            <button type="button" className="nt-v2-mini-btn" onClick={() => changeModels([])}>
              {t("清空选择", "Clear selection")}
            </button>
          </div>

          {candidates.length > 8 ? (
            <input
              type="search"
              className="nt-v2-case-input"
              aria-label={t("搜索模型", "Search models")}
              placeholder={t("筛选模型…", "Filter models…")}
              value={modelSearch}
              onChange={(event) => setModelSearch(event.target.value)}
            />
          ) : null}

          <div className="nt-v2-model-grid" role="group" aria-label={t("选择模型", "Select models")}>
            {visibleCandidates.map((id) => (
              <Checkbox
                key={id}
                label={id}
                checked={selectedModels.includes(id)}
                onChange={(event) => toggleModel(id, event.target.checked)}
              />
            ))}
            {candidates.length === 0 ? (
              <span className="n-muted">{t("暂无模型", "No models")}</span>
            ) : visibleCandidates.length === 0 ? (
              <span className="n-muted">{t("无匹配项", "No matches")}</span>
            ) : null}
          </div>

          <div className="nt-v2-model-add">
            <input
              className="nt-v2-case-input"
              aria-label={t("添加测试模型", "Add test model")}
              maxLength={modelIdLimit(modelPolicy)}
              placeholder={t("精确模型名", "Exact model name")}
              value={modelInput}
              onChange={(event) => setModelInput(event.target.value)}
              onKeyDown={(event) => {
                if (event.key === "Enter" && validModelId(modelInput.trim(), modelPolicy)) {
                  event.preventDefault();
                  addCustomModel();
                }
              }}
            />
            <button
              type="button"
              className="nt-v2-mini-btn"
              disabled={!validModelId(modelInput.trim(), modelPolicy)}
              onClick={addCustomModel}
            >
              {t("添加模型", "Add model")}
            </button>
          </div>
        </div>
      ) : null}
    </>
  );
}
