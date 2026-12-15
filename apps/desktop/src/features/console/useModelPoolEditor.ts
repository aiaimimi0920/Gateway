import { useCallback, type Dispatch, type SetStateAction } from "react";
import type { ConsoleRouteDocument } from "../../api/contracts";
import { normalizeFallbackModel } from "./modelFallbackChain";
import type { ModelPoolModelDialogMode, ModelPoolModelDialogValue } from "./ModelPoolModelDialog";
import { isValidPoolModelStructure } from "./modelPoolIdentity";
import {
  computeDeselectedPoolProviders,
  extractDocumentAliases,
  projectRenamedAliases,
  upsertModelDialogToDocument,
  validateFallbackAssignment,
} from "./modelPoolMutations";
import { type buildModelPoolDirectory, moveChainProvider } from "./modelPoolViewModel";
import { editPoolRows, nativePoolIds, renamePool } from "./modelPoolPolicy";
import {
  rewriteModelReferences,
  type ModelRouteDraftRow,
} from "./modelRouteDraft";
import type { ProviderModelMappingEntry } from "./ProviderModelMappingDialog";
import { writeProviderModelMappings } from "./providerModelMappingDocument";
import { isRecord, parseRouteDocument } from "./routeDocument";

const MODEL_ROUTE_EDITOR_JSON_ERROR =
  "Fix Route document JSON before using the structured model route editor.";

type ModelPoolDialogState = {
  mode: ModelPoolModelDialogMode;
  initial: ModelPoolModelDialogValue | null;
};

type ModelPoolEditorOptions = {
  editorText: string;
  modelRouteDraftRows: ModelRouteDraftRow[];
  setModelRouteDraftRows: Dispatch<SetStateAction<ModelRouteDraftRow[]>>;
  setError: Dispatch<SetStateAction<string | null>>;
  replaceEditorDocument: (document: ConsoleRouteDocument, syncStructuredEditors?: boolean) => void;
  modelPoolDirectory: ReturnType<typeof buildModelPoolDirectory>;
  modelPoolDialog: ModelPoolDialogState | null;
  setModelPoolDialog: Dispatch<SetStateAction<ModelPoolDialogState | null>>;
  providerModelMappingProviderId: string | null;
  setProviderModelMappingProviderId: Dispatch<SetStateAction<string | null>>;
  t: (zh: string, en: string) => string;
};

export function useModelPoolEditor({
  editorText,
  modelRouteDraftRows,
  setModelRouteDraftRows,
  setError,
  replaceEditorDocument,
  modelPoolDirectory,
  modelPoolDialog,
  setModelPoolDialog,
  providerModelMappingProviderId,
  t,
}: ModelPoolEditorOptions) {
  const applyModelRouteDraftRows = useCallback(
    (nextRows: ModelRouteDraftRow[]) => {
      let document: ConsoleRouteDocument;
      try {
        document = parseRouteDocument(editorText);
      } catch {
        setError(MODEL_ROUTE_EDITOR_JSON_ERROR);
        return;
      }
      setError((current) => (current === MODEL_ROUTE_EDITOR_JSON_ERROR ? null : current));
      document.model_routes = nextRows
        .filter((row) => row.pattern.trim().length > 0)
        .map((row) => ({
          ...row.route,
          pattern: row.pattern.trim(),
        }));
      setModelRouteDraftRows(nextRows);
      replaceEditorDocument(document);
    },
    [editorText, replaceEditorDocument, setError, setModelRouteDraftRows],
  );

  const reorderModelPoolChain = useCallback(
    (model: string, providerId: string, direction: "up" | "down" | number) => {
      const card = modelPoolDirectory.find((entry) => entry.model === model);
      if (!card) {
        return;
      }
      const currentOrder = card.chain.map((link) => link.providerId);
      let nextOrder: string[];
      if (typeof direction === "number") {
        const from = currentOrder.indexOf(providerId);
        if (from < 0 || !Number.isInteger(direction) || direction < 0 || direction >= currentOrder.length) {
          return;
        }
        nextOrder = [...currentOrder];
        nextOrder.splice(from, 1);
        nextOrder.splice(direction, 0, providerId);
      } else {
        nextOrder = moveChainProvider(currentOrder, providerId, direction);
      }
      if (nextOrder.every((id, index) => id === currentOrder[index])) {
        return;
      }
      applyModelRouteDraftRows(editPoolRows(modelRouteDraftRows, card, { order: nextOrder }));
    },
    [applyModelRouteDraftRows, modelPoolDirectory, modelRouteDraftRows],
  );

  const resetModelPoolChain = useCallback(
    (model: string) => {
      const current = modelPoolDirectory.find((entry) => entry.model === model);
      const ids = new Set(current?.sourceRowIds);
      const sourceRows = modelRouteDraftRows.filter(
        (row) => ids.has(row.id) || row.pattern.trim() === model,
      );
      if (sourceRows.length === 0) {
        return;
      }
      const hasConstraints = Boolean(
        current?.fallbackModel ||
          current?.enabled === false ||
          current?.members?.length ||
          current?.disabledProviderIds?.length ||
          sourceRows.some(
            (row) =>
              normalizeFallbackModel(row.route.fallback_model) !== null ||
              row.route.enabled === false,
          ),
      );
      if (!hasConstraints) {
        applyModelRouteDraftRows(
          modelRouteDraftRows.filter((row) => !sourceRows.includes(row)),
        );
        return;
      }
      const inherited = current?.defaultProviderIds ?? [];
      if (current && (inherited.length > 0 || current.fallbackModel)) {
        applyModelRouteDraftRows(
          editPoolRows(modelRouteDraftRows, current, { order: [...inherited] }),
        );
      }
    },
    [applyModelRouteDraftRows, modelPoolDirectory, modelRouteDraftRows],
  );

  const toggleModelPoolEnabled = useCallback(
    (model: string, enabled: boolean) => {
      const current = modelPoolDirectory.find((entry) => entry.model === model);
      if (
        current &&
        (current.chain.length ||
          current.fallbackModel ||
          (enabled && current.sourceRowIds?.length))
      ) {
        applyModelRouteDraftRows(editPoolRows(modelRouteDraftRows, current, { enabled }));
        return;
      }
      if (!enabled) {
        setError(
          t(
            `模型 ${model} 没有可用服务商，无需停用。`,
            `Model ${model} has no provider to stand down.`,
          ),
        );
      }
    },
    [applyModelRouteDraftRows, modelPoolDirectory, modelRouteDraftRows, setError, t],
  );

  const updateModelPoolFallback = useCallback(
    (model: string, fallbackModel: string | null) => {
      let aliases: Record<string, string> = {};
      try {
        aliases = extractDocumentAliases(parseRouteDocument(editorText));
      } catch {
        setError(MODEL_ROUTE_EDITOR_JSON_ERROR);
        return;
      }
      const cycleError = validateFallbackAssignment(
        modelPoolDirectory,
        model,
        fallbackModel,
        aliases,
        t,
      );
      if (cycleError) {
        setError(cycleError);
        return;
      }
      const card = modelPoolDirectory.find((entry) => entry.model === model);
      if (card && (card.chain.length || fallbackModel)) {
        applyModelRouteDraftRows(editPoolRows(modelRouteDraftRows, card, { fallback: fallbackModel }));
        return;
      }
      if (card) {
        setError(
          t(
            "该模型暂无直连渠道，请先添加前置渠道再清除兜底模型。",
            "Add at least one provider before clearing the fallback model.",
          ),
        );
      }
    },
    [applyModelRouteDraftRows, editorText, modelPoolDirectory, modelRouteDraftRows, setError, t],
  );

  const toggleModelPoolProvider = useCallback(
    (model: string, providerId: string, enabled: boolean) => {
      const card = modelPoolDirectory.find((entry) => entry.model === model);
      if (!card?.chain.some((link) => link.providerId === providerId)) return;
      const disabled = new Set(card.disabledProviderIds);
      if (enabled) disabled.delete(providerId);
      else disabled.add(providerId);
      applyModelRouteDraftRows(editPoolRows(modelRouteDraftRows, card, { disabled: [...disabled] }));
    },
    [applyModelRouteDraftRows, modelPoolDirectory, modelRouteDraftRows],
  );

  const removeModelPoolProvider = useCallback(
    (model: string, providerId: string) => {
      const card = modelPoolDirectory.find((entry) => entry.model === model);
      if (!card) {
        return;
      }
      const nextOrder = card.chain
        .map((link) => link.providerId)
        .filter((candidate) => candidate !== providerId);
      if (nextOrder.length === 0 && !card.fallbackModel) {
        return;
      }
      applyModelRouteDraftRows(editPoolRows(modelRouteDraftRows, card, {
        order: nextOrder, disabled: [...new Set([...(card.disabledProviderIds ?? []), providerId])],
      }));
    },
    [applyModelRouteDraftRows, modelPoolDirectory, modelRouteDraftRows],
  );

  const mutateDraftDocument = useCallback(
    (mutate: (document: ConsoleRouteDocument) => boolean | void) => {
      let document: ConsoleRouteDocument;
      try {
        document = parseRouteDocument(editorText);
      } catch {
        setError(MODEL_ROUTE_EDITOR_JSON_ERROR);
        return;
      }
      setError((current) => (current === MODEL_ROUTE_EDITOR_JSON_ERROR ? null : current));
      const shouldCommit = mutate(document);
      if (shouldCommit === false) {
        return;
      }
      replaceEditorDocument(document, true);
    },
    [editorText, replaceEditorDocument, setError],
  );

  const renameModelPoolModel = useCallback(
    (oldModel: string, rawNextModel: string) => {
      const nextModel = rawNextModel.trim();
      if (!nextModel || nextModel === oldModel) {
        return;
      }
      if (!isValidPoolModelStructure(nextModel)) {
        setError(
          t(
            "模型名称无效（不能包含 *、? 或控制字符，且不超过 2048 字节）。",
            "Invalid model name (no *, ?, or control characters, max 2048 bytes).",
          ),
        );
        return;
      }
      if (modelPoolDirectory.some((entry) => entry.model === nextModel)) {
        setError(t(`模型 ${nextModel} 已存在。`, `Model ${nextModel} already exists.`));
        return;
      }
      const card = modelPoolDirectory.find((entry) => entry.model === oldModel);
      if (card?.fallbackModel === nextModel) {
        setError(
          t(
            `不能重命名为自身的兜底模型 ${nextModel}（会造成循环）。`,
            `Cannot rename onto its own fallback model ${nextModel} (creates a cycle).`,
          ),
        );
        return;
      }
      mutateDraftDocument((document) => {
        if (!card) return false;
        const aliases = extractDocumentAliases(document);
        if (Object.hasOwn(aliases, nextModel)) {
          setError(t(`模型名称不能与已有别名 ${nextModel} 冲突。`, `Model name cannot collide with alias ${nextModel}.`));
          return false;
        }
        const projectedAliases = projectRenamedAliases(aliases, oldModel, nextModel);
        const virtualDirectory = modelPoolDirectory.map((entry) => ({
          ...entry,
          model: entry.model === oldModel ? nextModel : entry.model,
          fallbackModel: entry.fallbackModel === oldModel ? nextModel : entry.fallbackModel,
        }));
        const cycleError = validateFallbackAssignment(
          virtualDirectory,
          nextModel,
          card.fallbackModel === oldModel ? nextModel : card.fallbackModel,
          projectedAliases,
          t,
        );
        if (cycleError) {
          setError(cycleError);
          return false;
        }
        renamePool(document, modelRouteDraftRows, card, nextModel);
      });
    },
    [modelPoolDirectory, modelRouteDraftRows, mutateDraftDocument, setError, t],
  );

  const openAddModelDialog = useCallback(() => {
    setModelPoolDialog({ mode: "add", initial: null });
  }, [setModelPoolDialog]);

  const openEditModelDialog = useCallback(
    (model: string) => {
      const card = modelPoolDirectory.find((entry) => entry.model === model);
      setModelPoolDialog({
        mode: "edit",
        initial: {
          model,
          providerIds: card?.chain.filter((link) => !link.disabled).map((link) => link.providerId) ?? [],
          members: card?.members,
          ...(card?.fallbackModel ? { fallbackModel: card.fallbackModel } : {}),
        },
      });
    },
    [modelPoolDirectory, setModelPoolDialog],
  );

  const submitModelPoolDialog = useCallback(
    (value: ModelPoolModelDialogValue) => {
      const previousModel = modelPoolDialog?.initial?.model ?? null;
      const current = modelPoolDirectory.find((card) => card.model === previousModel);
      if (current) {
        let parsedDoc: ConsoleRouteDocument;
        try {
          parsedDoc = parseRouteDocument(editorText);
        } catch {
          setError(MODEL_ROUTE_EDITOR_JSON_ERROR);
          return;
        }
        const aliases = extractDocumentAliases(parsedDoc);
        if (
          !isValidPoolModelStructure(value.model) ||
          Object.hasOwn(aliases, value.model) ||
          (current.model !== value.model &&
            modelPoolDirectory.some((entry) => entry.model === value.model))
        ) {
          setError(
            t(
              `模型名称 ${value.model} 无效或与现有模型/别名冲突。`,
              `Model name ${value.model} is invalid or collides with an existing model or alias.`,
            ),
          );
          return;
        }
        const projectedAliases = projectRenamedAliases(aliases, current.model, value.model);
        const virtualDirectory =
          current.model === value.model
            ? modelPoolDirectory
            : modelPoolDirectory.map((card) => ({
                ...card,
                model: card.model === current.model ? value.model : card.model,
                fallbackModel:
                  card.fallbackModel === current.model ? value.model : card.fallbackModel,
              }));
        const cycleError = validateFallbackAssignment(
          virtualDirectory,
          value.model,
          value.fallbackModel,
          projectedAliases,
          t,
        );
        if (cycleError) {
          setError(cycleError);
          return;
        }
        const baseDisabled = [
          ...(current.disabledProviderIds ?? []),
          ...current.chain.map((link) => link.providerId),
        ];
        const disabled = computeDeselectedPoolProviders(
          parsedDoc,
          value.model,
          value.members,
          value.providerIds,
          baseDisabled,
        );
        const edit = {
          order: value.providerIds,
          disabled,
          members: value.members ?? [],
          fallback: value.fallbackModel ?? null,
        };
        if (current.model !== value.model) {
          mutateDraftDocument((doc) => renamePool(doc, modelRouteDraftRows, current, value.model, edit));
        } else {
          applyModelRouteDraftRows(editPoolRows(modelRouteDraftRows, current, edit));
        }
        setModelPoolDialog(null);
        return;
      }
      mutateDraftDocument((document) => {
        const aliases = extractDocumentAliases(document);
        const cycleError = validateFallbackAssignment(
          modelPoolDirectory,
          value.model,
          value.fallbackModel,
          aliases,
          t,
        );
        if (cycleError) {
          setError(cycleError);
          return false;
        }
        upsertModelDialogToDocument(
          document,
          previousModel,
          value.model,
          value.providerIds,
          value.fallbackModel,
          value.members,
        );
      });
      setModelPoolDialog(null);
    },
    [applyModelRouteDraftRows, editorText, modelRouteDraftRows, modelPoolDialog, modelPoolDirectory, mutateDraftDocument, setError, setModelPoolDialog, t],
  );

  const deleteModelPoolModel = useCallback(
    (model: string) => {
      const card = modelPoolDirectory.find((entry) => entry.model === model);
      const names = new Set([model, ...(card ? nativePoolIds(card) : [])]);
      mutateDraftDocument((document) => {
        document.model_routes = document.model_routes.filter(
          (route) =>
            !isRecord(route) ||
            typeof route.pattern !== "string" ||
            !names.has(route.pattern.trim()),
        );
        for (const name of names) rewriteModelReferences(document, name, null);
      });
    },
    [modelPoolDirectory, mutateDraftDocument],
  );

  const submitProviderModelMapping = useCallback(
    (entries: ProviderModelMappingEntry[]) => {
      const providerId = providerModelMappingProviderId;
      if (providerId === null) {
        return;
      }
      mutateDraftDocument((document) => {
        const provider = document.providers.find(
          (candidate) =>
            isRecord(candidate) &&
            typeof candidate.id === "string" &&
            candidate.id.trim() === providerId,
        );
        if (!isRecord(provider)) {
          return;
        }
        writeProviderModelMappings(provider, entries);
      });
    },
    [mutateDraftDocument, providerModelMappingProviderId],
  );

  return {
    reorderModelPoolChain,
    resetModelPoolChain,
    toggleModelPoolEnabled,
    updateModelPoolFallback,
    removeModelPoolProvider,
    toggleModelPoolProvider,
    renameModelPoolModel,
    openAddModelDialog,
    openEditModelDialog,
    submitModelPoolDialog,
    deleteModelPoolModel,
    submitProviderModelMapping,
  };
}
