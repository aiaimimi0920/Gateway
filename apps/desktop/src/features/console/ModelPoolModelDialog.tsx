import { Button, Dialog, Notice, type DialogProps } from "@neuro/ui";
import { type FormEvent, useEffect, useId, useMemo, useRef, useState } from "react";

import { useUiLocale } from "../../i18n/UiLocaleProvider";
import {
  buildFallbackModelOptions,
  normalizeFallbackModel,
  type FallbackGraphNodeLike,
} from "./modelFallbackChain";
import { isValidPoolModelStructure } from "./modelPoolIdentity";
import { projectRenamedAliases } from "./modelPoolMutations";
import { ModelPoolProviderChainField } from "./ModelPoolProviderChainField";
import "./ModelPoolWorkspace.css";
import "./ModelPoolModelDialog.css";

export type ModelPoolModelDialogMode = "add" | "edit";

export type ModelPoolModelDialogProviderOption = {
  id: string;
  label: string;
  accountSummary?: string;
};

export type ModelPoolModelDialogValue = {
  model: string;
  members?: string[];
  /** Providers in dispatch order — index 0 is tried first. */
  providerIds: string[];
  /** Optional custom fallback model invoked when all direct channels fail. */
  fallbackModel?: string | null;
};

export type ModelPoolModelDialogProps = {
  open: boolean;
  mode: ModelPoolModelDialogMode;
  providerOptions: ModelPoolModelDialogProviderOption[];
  /** Every model the pool already holds, so a rename cannot collide with one. */
  existingModels: string[];
  /** Optional richer model graph nodes for cycle-aware fallback selection. */
  fallbackCandidates?: readonly FallbackGraphNodeLike[];
  aliases?: Readonly<Record<string, string>>;
  initialValue?: ModelPoolModelDialogValue | null;
  locked: boolean;
  onOpenChange(open: boolean): void;
  onSubmit(value: ModelPoolModelDialogValue): void;
  resolveReturnFocus?: DialogProps["resolveReturnFocus"];
};

const EMPTY_VALUE: ModelPoolModelDialogValue = { model: "", providerIds: [] };

/**
 * V2 460px modal for adding or editing a model in the pool: joined 30px prefix capsules
 * for model name and fallback, plus dual-bounded `--u-track` channel selection & priority chain.
 */
export function ModelPoolModelDialog({
  open,
  mode,
  providerOptions,
  existingModels,
  fallbackCandidates,
  aliases,
  initialValue,
  locked,
  onOpenChange,
  onSubmit,
  resolveReturnFocus,
}: ModelPoolModelDialogProps) {
  const { t } = useUiLocale();
  const [value, setValue] = useState<ModelPoolModelDialogValue>(() => initialValue ?? EMPTY_VALUE);
  const [validationError, setValidationError] = useState<string | null>(null);
  const [memberText, setMemberText] = useState("");
  const [sessionProviderIds, setSessionProviderIds] = useState(initialValue?.providerIds ?? []);
  const nameRef = useRef<HTMLInputElement>(null);
  const formId = useId();
  const modelInputId = `${formId}-model`;
  const fallbackSelectId = `${formId}-fallback`;

  useEffect(() => {
    if (!open) {
      return;
    }
    setValue(initialValue ?? EMPTY_VALUE);
    setMemberText(initialValue?.members?.join(", ") ?? "");
    setSessionProviderIds(initialValue?.providerIds ?? []);
    setValidationError(null);
  }, [initialValue, open]);

  const fallbackOptions = useMemo(() => {
    const initialModel = initialValue?.model?.trim() ?? "";
    const sourceModel = value.model.trim() || initialModel;
    const baseNodes: FallbackGraphNodeLike[] = fallbackCandidates
      ? [...fallbackCandidates]
      : existingModels.map((model) => ({ model, enabled: true }));
    const nodes =
      mode === "edit" && initialModel && sourceModel && initialModel !== sourceModel
        ? baseNodes.map((node) => ({
            ...node,
            model: node.model === initialModel ? sourceModel : node.model,
            fallbackModel:
              node.fallbackModel === initialModel ? sourceModel : node.fallbackModel,
          }))
        : baseNodes;
    const effectiveAliases =
      mode === "edit" && initialModel && sourceModel && initialModel !== sourceModel && aliases
        ? projectRenamedAliases(aliases, initialModel, sourceModel)
        : aliases;
    return buildFallbackModelOptions(nodes, sourceModel, effectiveAliases);
  }, [aliases, existingModels, fallbackCandidates, initialValue?.model, mode, value.model]);

  const toggleProvider = (providerId: string) => {
    setSessionProviderIds((current) =>
      current.includes(providerId) ? current : [...current, providerId],
    );
    setValue((current) => ({
      ...current,
      providerIds: current.providerIds.includes(providerId)
        ? current.providerIds.filter((candidate) => candidate !== providerId)
        : [...current.providerIds, providerId],
    }));
  };

  const moveProvider = (providerId: string, direction: "up" | "down" | number) => {
    setValue((current) => {
      const index = current.providerIds.indexOf(providerId);
      const target =
        typeof direction === "number"
          ? direction
          : direction === "up"
            ? index - 1
            : index + 1;
      if (index < 0 || target < 0 || target >= current.providerIds.length || target === index) {
        return current;
      }
      const providerIds = [...current.providerIds];
      const [moved] = providerIds.splice(index, 1);
      providerIds.splice(target, 0, moved);
      return { ...current, providerIds };
    });
  };

  const submit = (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    const model = value.model.trim();
    if (model.length === 0) {
      setValidationError(t("模型名称不能为空。", "Model name is required."));
      return;
    }
    if (model.includes("*") || model.includes("?") || !isValidPoolModelStructure(model)) {
      setValidationError(
        t(
          "模型名称不能包含 *、? 或控制字符，通配规则请在路由中配置。",
          "A model name cannot contain *, ?, or control characters; configure wildcard patterns as routes.",
        ),
      );
      return;
    }
    if (Object.hasOwn(aliases ?? {}, model)) {
      setValidationError(
        t(
          `模型名称不能与已有别名 ${model} 冲突。`,
          `Model name cannot collide with existing alias ${model}.`,
        ),
      );
      return;
    }
    const renamed = mode === "add" || model !== (initialValue?.model ?? "");
    if (renamed && existingModels.some((existing) => existing.trim() === model)) {
      setValidationError(t(`模型 ${model} 已存在。`, `Model ${model} already exists.`));
      return;
    }
    const normalizedFallback = normalizeFallbackModel(value.fallbackModel);
    if (value.providerIds.length === 0 && !normalizedFallback) {
      setValidationError(
        t(
          "至少选择一个服务商，或指定一个兜底模型。",
          "Select at least one provider or a fallback model.",
        ),
      );
      return;
    }
    if (normalizedFallback) {
      if (normalizedFallback === model) {
        setValidationError(
          t("兜底模型不能指向模型自身。", "Fallback model cannot reference itself."),
        );
        return;
      }
      const matched = fallbackOptions.find((option) => option.model === normalizedFallback);
      if (matched?.cyclePath) {
        const joined = matched.cyclePath.join(" ↪ ");
        setValidationError(
          t(
            `无法保存：会形成循环兜底（${joined}）。`,
            `Cannot save: creates a fallback cycle (${joined}).`,
          ),
        );
        return;
      }
    }
    const members = [...new Set(memberText.split(/[,，\n]/).map((id) => id.trim()).filter(Boolean))];
    if (members.length > 256 || members.some((id) => !isValidPoolModelStructure(id) || Object.hasOwn(aliases ?? {}, id))) {
      setValidationError(t("请填写有效的上游模型 ID，不要使用通配符或别名。", "Use exact upstream IDs, not aliases or wildcards."));
      return;
    }
    onSubmit({
      model, providerIds: value.providerIds,
      ...(normalizedFallback ? { fallbackModel: normalizedFallback } : {}),
      ...(members.length ? { members } : {}),
    });
    onOpenChange(false);
  };

  // Keep candidates mounted after selection, including temporarily missing providers.
  const choices = useMemo(
    () => [
      ...providerOptions,
      ...sessionProviderIds
        .filter((id) => !providerOptions.some((option) => option.id === id))
        .map((id) => ({ id, label: id })),
    ],
    [providerOptions, sessionProviderIds],
  );

  return (
    <Dialog
      open={open}
      onOpenChange={onOpenChange}
      className="nt-model-dialog u-modal--460"
      title={mode === "add" ? t("添加模型", "Add model") : t("编辑模型", "Edit model")}
      closeLabel={t("关闭", "Close")}
      initialFocusRef={nameRef}
      resolveReturnFocus={resolveReturnFocus}
    >
      <form id={formId} className="nt-model-dialog__body" onSubmit={submit}>
        <div className="nt-mp-dlg-field">
          <label htmlFor={modelInputId} className="nt-mp-dlg-label">
            {t("模型名称", "Model name")}
          </label>
          <input
            id={modelInputId}
            ref={nameRef}
            className="nt-mp-dlg-input"
            aria-label={t("模型名称", "Model name")}
            value={value.model}
            disabled={locked}
            placeholder={t("例如：claude-sonnet-4-6", "e.g. claude-sonnet-4-6")}
            onChange={(event) => {
              const model = event.currentTarget.value;
              setValue((current) => ({ ...current, model }));
            }}
          />
        </div>

        <details>
          <summary>{t("手动归组", "Manual grouping")}</summary>
          <label className="nt-mp-dlg-field">
            {t("填入要合并的上游 ID，用逗号分隔。要拆分，请添加同名模型并填入它自己的 ID。", "Enter native IDs to merge, separated by commas. To split, add that ID as a model and list itself here.")}
            <input className="nt-mp-dlg-input" disabled={locked} value={memberText}
              aria-label={t("归组的上游模型 ID", "Grouped upstream IDs")}
              onChange={(event) => setMemberText(event.currentTarget.value)} />
          </label>
        </details>
        <ModelPoolProviderChainField
          open={open}
          mode={mode}
          locked={locked}
          choices={choices}
          selectedIds={value.providerIds}
          t={t}
          onToggleProvider={toggleProvider}
          onMoveProvider={moveProvider}
          onClearProviders={() => setValue((current) => ({ ...current, providerIds: [] }))}
        />

        <div className="nt-mp-dlg-field">
          <label htmlFor={fallbackSelectId} className="nt-mp-dlg-label">
            {t("兜底模型", "Fallback model")}
          </label>
          <select
            id={fallbackSelectId}
            className="nt-mp-dlg-select"
            aria-label={t("兜底模型", "Fallback model")}
            disabled={locked}
            value={value.fallbackModel ?? ""}
            onChange={(event) => {
              const next = event.currentTarget.value.trim();
              setValue((current) => ({
                ...current,
                fallbackModel: next.length > 0 ? next : null,
              }));
            }}
          >
            <option value="">{t("无兜底", "No fallback")}</option>
            {fallbackOptions.map((option) =>
              option.cyclePath ? (
                <option key={option.model} value={option.model} disabled>
                  {t(
                    `${option.model}（禁止：会形成循环 ${option.cyclePath.join(" ↪ ")}）`,
                    `${option.model} (blocked: cycle ${option.cyclePath.join(" ↪ ")})`,
                  )}
                </option>
              ) : (
                <option key={option.model} value={option.model}>
                  {option.enabled
                    ? option.model
                    : t(`${option.model}（已停用）`, `${option.model} (disabled)`)}
                </option>
              ),
            )}
          </select>
        </div>

        {validationError ? (
          <Notice tone="warning" role="alert">
            {validationError}
          </Notice>
        ) : null}
      </form>

      <div className="u-modal-footer u-modal-footer--end">
        <Button compact className="u-btn-56" onClick={() => onOpenChange(false)}>
          {t("取消", "Cancel")}
        </Button>
        <Button
          compact
          variant="primary"
          className="u-btn-56"
          type="submit"
          form={formId}
          disabled={locked}
        >
          {mode === "add" ? t("添加", "Add") : t("保存", "Save")}
        </Button>
      </div>
    </Dialog>
  );
}
