import { useCallback, type Dispatch, type SetStateAction } from "react";
import type { ConsoleRouteDocument } from "../../api/contracts";
import { normalizeFallbackModel } from "./modelFallbackChain";
import type { ModelPoolModelDialogMode, ModelPoolModelDialogValue } from "./ModelPoolModelDialog";
import {
  buildNextPriority,
  extractDocumentAliases,
  updateExactRouteFallbackRows,
  upsertModelDialogToDocument,
  validateFallbackAssignment,
} from "./modelPoolMutations";
import { type buildModelPoolDirectory, moveChainProvider } from "./modelPoolViewModel";
import {
  createModelRouteDraftRow,
  findModelRoute,
  highestModelRoutePriority,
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
      const pinnedRow = modelRouteDraftRows.find((row) => row.pattern.trim() === model);
      if (pinnedRow) {
        applyModelRouteDraftRows(
          modelRouteDraftRows.map((row) =>
            row.id === pinnedRow.id
              ? { ...row, route: { ...row.route, provider_ids: nextOrder } }
              : row,
          ),
        );
        return;
      }
      applyModelRouteDraftRows([
        ...modelRouteDraftRows,
        createModelRouteDraftRow(model, {
          pattern: model,
          provider_ids: nextOrder,
          priority: buildNextPriority(modelRouteDraftRows),
        }),
      ]);
    },
    [applyModelRouteDraftRows, modelPoolDirectory, modelRouteDraftRows],
  );

  const resetModelPoolChain = useCallback(
    (model: string) => {
      const pinnedRow = modelRouteDraftRows.find((row) => row.pattern.trim() === model);
      if (!pinnedRow) {
        return;
      }
      const card = modelPoolDirectory.find((entry) => entry.model === model);
      const hasFallback = normalizeFallbackModel(pinnedRow.route.fallback_model) !== null;
      const isDisabled = pinnedRow.route.enabled === false;
      if (!hasFallback && !isDisabled) {
        applyModelRouteDraftRows(modelRouteDraftRows.filter((row) => row.id !== pinnedRow.id));
        return;
      }
      const inherited = card?.defaultProviderIds ?? [];
      if (inherited.length === 0 && !hasFallback) {
        return;
      }
      applyModelRouteDraftRows(
        modelRouteDraftRows.map((row) =>
          row.id === pinnedRow.id
            ? { ...row, route: { ...row.route, provider_ids: [...inherited] } }
            : row,
        ),
      );
    },
    [applyModelRouteDraftRows, modelPoolDirectory, modelRouteDraftRows],
  );

  const toggleModelPoolEnabled = useCallback(
    (model: string, enabled: boolean) => {
      const pinnedRow = modelRouteDraftRows.find((row) => row.pattern.trim() === model);
      if (pinnedRow) {
        applyModelRouteDraftRows(
          modelRouteDraftRows.map((row) => {
            if (row.id !== pinnedRow.id) {
              return row;
            }
            const route = { ...row.route };
            if (enabled) {
              delete route.enabled;
            } else {
              route.enabled = false;
            }
            return { ...row, route };
          }),
        );
        return;
      }
      if (enabled) {
        return;
      }
      const card = modelPoolDirectory.find((entry) => entry.model === model);
      const providerIds = card?.chain.map((link) => link.providerId) ?? [];
      if (providerIds.length === 0 && !card?.fallbackModel) {
        setError(
          t(
            `模型 ${model} 没有可用服务商，无需停用。`,
            `Model ${model} has no provider to stand down.`,
          ),
        );
        return;
      }
      applyModelRouteDraftRows([
        ...modelRouteDraftRows,
        createModelRouteDraftRow(model, {
          pattern: model,
          provider_ids: providerIds,
          priority: buildNextPriority(modelRouteDraftRows),
          enabled: false,
        }),
      ]);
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
      const outcome = updateExactRouteFallbackRows(modelRouteDraftRows, card, model, fallbackModel);
      if (outcome.errorKind === "empty_without_fallback") {
        setError(
          t(
            "该模型暂无直连渠道，请先添加前置渠道再清除兜底模型。",
            "Add at least one provider before clearing the fallback model.",
          ),
        );
        return;
      }
      applyModelRouteDraftRows(outcome.rows);
    },
    [applyModelRouteDraftRows, editorText, modelPoolDirectory, modelRouteDraftRows, setError, t],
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
      const pinnedRow = modelRouteDraftRows.find((row) => row.pattern.trim() === model);
      if (pinnedRow) {
        applyModelRouteDraftRows(
          modelRouteDraftRows.map((row) =>
            row.id === pinnedRow.id
              ? { ...row, route: { ...row.route, provider_ids: nextOrder } }
              : row,
          ),
        );
        return;
      }
      applyModelRouteDraftRows([
        ...modelRouteDraftRows,
        createModelRouteDraftRow(model, {
          pattern: model,
          provider_ids: nextOrder,
          priority: buildNextPriority(modelRouteDraftRows),
        }),
      ]);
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
      if (nextModel.includes("*")) {
        setError(t("模型名称不能包含 *。", "A model name cannot contain *."));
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
        const carried = findModelRoute(document, oldModel);
        rewriteModelReferences(document, oldModel, nextModel);
        if (carried) {
          document.model_routes = document.model_routes.map((route) =>
            isRecord(route) && typeof route.pattern === "string" && route.pattern.trim() === oldModel
              ? { ...route, pattern: nextModel }
              : route,
          );
        } else if (card && card.chain.length > 0) {
          document.model_routes = [
            ...document.model_routes,
            {
              pattern: nextModel,
              provider_ids: card.chain.map((link) => link.providerId),
              priority: highestModelRoutePriority(document) + 1,
            },
          ];
        }
      });
    },
    [modelPoolDirectory, mutateDraftDocument, setError, t],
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
          providerIds: card?.chain.map((link) => link.providerId) ?? [],
          ...(card?.fallbackModel ? { fallbackModel: card.fallbackModel } : {}),
        },
      });
    },
    [modelPoolDirectory, setModelPoolDialog],
  );

  const submitModelPoolDialog = useCallback(
    (value: ModelPoolModelDialogValue) => {
      const previousModel = modelPoolDialog?.initial?.model ?? null;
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
        );
      });
      setModelPoolDialog(null);
    },
    [modelPoolDialog, modelPoolDirectory, mutateDraftDocument, setError, setModelPoolDialog, t],
  );

  const deleteModelPoolModel = useCallback(
    (model: string) => {
      mutateDraftDocument((document) => {
        document.model_routes = document.model_routes.filter(
          (route) =>
            !isRecord(route) ||
            typeof route.pattern !== "string" ||
            route.pattern.trim() !== model,
        );
        rewriteModelReferences(document, model, null);
      });
    },
    [mutateDraftDocument],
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
    renameModelPoolModel,
    openAddModelDialog,
    openEditModelDialog,
    submitModelPoolDialog,
    deleteModelPoolModel,
    submitProviderModelMapping,
  };
}
