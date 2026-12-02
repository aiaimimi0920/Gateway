import { Button, Checkbox, Dialog, Field, IconButton, Input, MultiSelect, Notice, type DialogProps } from "@neuro/ui";
import { ArrowDown, ArrowUp } from "lucide-react";
import { type FormEvent, useEffect, useId, useMemo, useRef, useState } from "react";

import { useUiLocale } from "../../i18n/UiLocaleProvider";
import {
  buildFallbackModelOptions,
  normalizeFallbackModel,
  type FallbackGraphNodeLike,
} from "./modelFallbackChain";

export type ModelPoolModelDialogMode = "add" | "edit";

export type ModelPoolModelDialogProviderOption = {
  id: string;
  label: string;
};

export type ModelPoolModelDialogValue = {
  model: string;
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
 * Adds or edits one model of the pool, configuring its ordered direct provider
 * chain and an optional cycle-checked fallback model.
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
  const [sessionProviderIds, setSessionProviderIds] = useState(initialValue?.providerIds ?? []);
  const nameRef = useRef<HTMLInputElement>(null);
  const formId = useId();

  useEffect(() => {
    if (!open) {
      return;
    }
    setValue(initialValue ?? EMPTY_VALUE);
    setSessionProviderIds(initialValue?.providerIds ?? []);
    setValidationError(null);
  }, [initialValue, open]);

  const fallbackOptions = useMemo(() => {
    const nodes: FallbackGraphNodeLike[] = fallbackCandidates
      ? [...fallbackCandidates]
      : existingModels.map((model) => ({ model, enabled: true }));
    const sourceModel = value.model.trim() || initialValue?.model?.trim() || "";
    return buildFallbackModelOptions(nodes, sourceModel, aliases);
  }, [aliases, existingModels, fallbackCandidates, initialValue?.model, value.model]);

  const optionLabel = (providerId: string): string =>
    providerOptions.find((option) => option.id === providerId)?.label ?? providerId;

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

  const moveProvider = (providerId: string, direction: "up" | "down") => {
    setValue((current) => {
      const index = current.providerIds.indexOf(providerId);
      const target = direction === "up" ? index - 1 : index + 1;
      if (index < 0 || target < 0 || target >= current.providerIds.length) {
        return current;
      }
      const providerIds = [...current.providerIds];
      providerIds[index] = providerIds[target];
      providerIds[target] = providerId;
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
    if (model.includes("*")) {
      setValidationError(
        t(
          "模型名称不能包含 *，通配规则请在路由中配置。",
          "A model name cannot contain *; configure wildcard patterns as routes.",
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
    onSubmit(
      normalizedFallback
        ? { model, providerIds: value.providerIds, fallbackModel: normalizedFallback }
        : { model, providerIds: value.providerIds },
    );
    onOpenChange(false);
  };

  // Keep candidates mounted after selection, including temporarily missing providers.
  const choices = [
    ...providerOptions,
    ...sessionProviderIds
      .filter((id) => !providerOptions.some((option) => option.id === id))
      .map((id) => ({ id, label: id })),
  ];

  return (
    <Dialog
      open={open}
      onOpenChange={onOpenChange}
      className="nt-model-dialog"
      title={mode === "add" ? t("添加模型", "Add model") : t("编辑模型", "Edit model")}
      closeLabel={t("关闭", "Close")}
      initialFocusRef={nameRef}
      resolveReturnFocus={resolveReturnFocus}
    >
      <form id={formId} className="nt-model-dialog__body" onSubmit={submit}>
        <Field label={t("模型名称", "Model name")}>
          <Input
            ref={nameRef}
            value={value.model}
            disabled={locked}
            placeholder="gpt-6.1-sol"
            onChange={(event) => {
              const model = event.currentTarget.value;
              setValue((current) => ({ ...current, model }));
            }}
          />
        </Field>
        {choices.length > 6 ? (
          <MultiSelect
            label={t("服务商", "Providers")}
            disabled={locked}
            options={choices.map((option) => ({
              value: option.id,
              label: option.label,
              description: option.label !== option.id ? option.id : undefined,
            }))}
            values={value.providerIds}
            onValuesChange={(providerIds) => {
              setSessionProviderIds((current) => [...new Set([...current, ...providerIds])]);
              setValue((current) => ({ ...current, providerIds }));
            }}
            formatSummary={(count) => t(`已选 ${count} 项`, `${count} selected`)}
            search={{
              label: t("搜索服务商", "Search providers"),
              emptyMessage: t("无匹配服务商", "No matching providers"),
            }}
          />
        ) : (
          <fieldset className="nt-model-dialog__choices" disabled={locked}>
            <legend>{t("服务商", "Providers")}</legend>
            {choices.map((option) => (
              <Checkbox
                key={option.id}
                label={option.label}
                title={option.id}
                checked={value.providerIds.includes(option.id)}
                onChange={() => toggleProvider(option.id)}
              />
            ))}
          </fieldset>
        )}
        <section
          className="nt-model-dialog__chain-panel"
          aria-label={t("服务商优先级", "Provider priority")}
        >
          <header className="nt-model-dialog__chain-head">
            <strong>{t("服务商优先级", "Provider priority")}</strong>
            <span className="nt-model-dialog__chain-count">
              {value.providerIds.length}/{choices.length}
            </span>
          </header>
          {value.providerIds.length > 0 ? (
            <ol className="nt-model-dialog__chain">
              {value.providerIds.map((providerId, index) => (
                <li className="nt-model-dialog__chain-row" key={`selected:${providerId}`}>
                  <span className="nt-model-dialog__chain-order" aria-hidden="true">
                    {index + 1}
                  </span>
                  <strong className="nt-model-dialog__chain-label" title={providerId}>
                    {optionLabel(providerId)}
                  </strong>
                  <IconButton
                    variant="quiet"
                    compact
                    disabled={locked || index === 0}
                    label={t(
                      `将 ${optionLabel(providerId)} 上移一位`,
                      `Move ${optionLabel(providerId)} up one slot`,
                    )}
                    onClick={() => moveProvider(providerId, "up")}
                  >
                    <ArrowUp size={13} aria-hidden="true" />
                  </IconButton>
                  <IconButton
                    variant="quiet"
                    compact
                    disabled={locked || index === value.providerIds.length - 1}
                    label={t(
                      `将 ${optionLabel(providerId)} 下移一位`,
                      `Move ${optionLabel(providerId)} down one slot`,
                    )}
                    onClick={() => moveProvider(providerId, "down")}
                  >
                    <ArrowDown size={13} aria-hidden="true" />
                  </IconButton>
                </li>
              ))}
            </ol>
          ) : (
            <p className="nt-copy">{t("还没有选择服务商。", "No provider selected yet.")}</p>
          )}
        </section>
        <Field label={t("兜底模型（前置渠道全部失败时调用）", "Fallback model")}>
          <select
            className="nt-mp-dialog-select"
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
            <option value="">
              {t("无兜底（前置全败后直接报错）", "No fallback")}
            </option>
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
        </Field>
        {validationError ? (
          <Notice tone="warning" role="alert">
            {validationError}
          </Notice>
        ) : null}
      </form>
      <div className="n-dialog-actions">
        <Button onClick={() => onOpenChange(false)}>{t("取消", "Cancel")}</Button>
        <Button variant="primary" type="submit" form={formId} disabled={locked} wrap>
          {mode === "add" ? t("添加模型", "Add model") : t("保存模型", "Save model")}
        </Button>
      </div>
    </Dialog>
  );
}
