import { ConfirmDialog } from "@neuro/ui";
import { useRef, type ComponentProps, type Dispatch, type ReactNode, type SetStateAction } from "react";
import {
  ModelPoolModelDialog,
  type ModelPoolModelDialogMode,
  type ModelPoolModelDialogValue,
} from "./ModelPoolModelDialog";
import { ModelPoolWorkspace } from "./ModelPoolWorkspace";

type ModelWorkspaceProps = ComponentProps<typeof ModelPoolWorkspace>;
type ModelDialogProps = ComponentProps<typeof ModelPoolModelDialog>;
type ConsoleModelWorkspaceProps = {
  t: ModelWorkspaceProps["t"];
  draftStructureNotice: ModelWorkspaceProps["notice"];
  editorLocked: boolean;
  modelPoolDirectory: ModelWorkspaceProps["models"];
  aliases?: ModelWorkspaceProps["aliases"];
  poolView?: ModelWorkspaceProps["poolView"];
  onPoolViewChange?: ModelWorkspaceProps["onPoolViewChange"];
  autosaveStatus?: ReactNode;
  addModelDisabled?: boolean;
  openAddModelDialog?: () => void;
  entitlementAccountCardBridge: ModelWorkspaceProps["accountCards"];
  reorderModelPoolChain: ModelWorkspaceProps["onMoveProvider"];
  removeModelPoolProvider?: ModelWorkspaceProps["onRemoveProvider"];
  toggleModelPoolProvider?: ModelWorkspaceProps["onToggleProvider"];
  updateModelPoolFallback?: ModelWorkspaceProps["onUpdateFallback"];
  renameModelPoolModel?: ModelWorkspaceProps["onRenameModel"];
  resetModelPoolChain: ModelWorkspaceProps["onResetChain"];
  toggleModelPoolEnabled: ModelWorkspaceProps["onToggleEnabled"];
  openEditModelDialog: ModelWorkspaceProps["onEditModel"];
  setPendingModelPoolRemoval: Dispatch<SetStateAction<string | null>>;
  modelPoolDialog: { mode: ModelPoolModelDialogMode; initial: ModelPoolModelDialogValue | null } | null;
  modelPoolDialogProviderOptions: ModelDialogProps["providerOptions"];
  modelPoolModelNames: ModelDialogProps["existingModels"];
  setModelPoolDialog: Dispatch<
    SetStateAction<{ mode: ModelPoolModelDialogMode; initial: ModelPoolModelDialogValue | null } | null>
  >;
  submitModelPoolDialog: ModelDialogProps["onSubmit"];
  pendingModelPoolRemoval: string | null;
  deleteModelPoolModel: (model: string) => void;
  groupAccountRemovalDialog: ReactNode;
};

export function ConsoleModelWorkspace({
  t,
  draftStructureNotice,
  editorLocked,
  modelPoolDirectory,
  aliases,
  poolView,
  onPoolViewChange,
  autosaveStatus,
  addModelDisabled,
  openAddModelDialog,
  entitlementAccountCardBridge,
  reorderModelPoolChain,
  removeModelPoolProvider,
  toggleModelPoolProvider,
  updateModelPoolFallback,
  renameModelPoolModel,
  resetModelPoolChain,
  toggleModelPoolEnabled,
  openEditModelDialog,
  setPendingModelPoolRemoval,
  modelPoolDialog,
  modelPoolDialogProviderOptions,
  modelPoolModelNames,
  setModelPoolDialog,
  submitModelPoolDialog,
  pendingModelPoolRemoval,
  deleteModelPoolModel,
  groupAccountRemovalDialog,
}: ConsoleModelWorkspaceProps) {
  const workspaceRef = useRef<HTMLDivElement>(null);
  const resolveReturnFocus = (target: HTMLElement | null) =>
    target?.isConnected &&
    target !== document.body &&
    !target.matches(":disabled") &&
    !target.closest("[inert]")
      ? target
      : workspaceRef.current;
  const pendingCard = pendingModelPoolRemoval
    ? modelPoolDirectory.find((item) => item.model === pendingModelPoolRemoval) ?? null
    : null;

  return (
    <>
      <div ref={workspaceRef} tabIndex={-1} className="nt-model-workspace-frame">
        <ModelPoolWorkspace
          t={t}
          notice={draftStructureNotice}
          editorLocked={editorLocked}
          models={modelPoolDirectory}
          aliases={aliases}
          poolView={poolView}
          onPoolViewChange={onPoolViewChange}
          autosaveStatus={autosaveStatus}
          addModelDisabled={addModelDisabled}
          onAddModel={openAddModelDialog}
          accountCards={entitlementAccountCardBridge}
          onMoveProvider={reorderModelPoolChain}
          onRemoveProvider={removeModelPoolProvider}
          onToggleProvider={toggleModelPoolProvider}
          onUpdateFallback={updateModelPoolFallback}
          onRenameModel={renameModelPoolModel}
          onResetChain={resetModelPoolChain}
          onToggleEnabled={toggleModelPoolEnabled}
          onEditModel={openEditModelDialog}
          onDeleteModel={setPendingModelPoolRemoval}
        />
      </div>
      <ModelPoolModelDialog
        open={modelPoolDialog !== null}
        mode={modelPoolDialog?.mode ?? "add"}
        providerOptions={modelPoolDialogProviderOptions}
        existingModels={modelPoolModelNames}
        fallbackCandidates={modelPoolDirectory}
        aliases={aliases}
        initialValue={modelPoolDialog?.initial ?? null}
        locked={editorLocked}
        onOpenChange={(open) => {
          if (!open) {
            setModelPoolDialog(null);
          }
        }}
        onSubmit={submitModelPoolDialog}
        resolveReturnFocus={resolveReturnFocus}
      />
      <ConfirmDialog
        open={pendingModelPoolRemoval !== null}
        danger
        onOpenChange={(open) => {
          if (!open) {
            setPendingModelPoolRemoval(null);
          }
        }}
        title={t("删除模型", "Delete model")}
        description={t(
          "删除会同时移除该模型的服务商顺序、账号模型声明、别名、模型映射及兜底引用。",
          "Deletion also removes this model’s provider order, account declarations, aliases, model maps, and fallback references.",
        )}
        confirmLabel={t("删除", "Delete")}
        cancelLabel={t("取消", "Cancel")}
        confirmDisabled={editorLocked}
        resolveReturnFocus={resolveReturnFocus}
        onConfirm={() => {
          if (pendingModelPoolRemoval) {
            deleteModelPoolModel(pendingModelPoolRemoval);
          }
          setPendingModelPoolRemoval(null);
        }}
      >
        {pendingModelPoolRemoval ? (
          <div className="u-confirm-strip">
            <strong>{pendingModelPoolRemoval}</strong>
            <span>
              {t(
                `${pendingCard?.chain.length ?? 0} 渠道 · ${pendingCard?.accountCount ?? 0} 账号`,
                `${pendingCard?.chain.length ?? 0} channels · ${pendingCard?.accountCount ?? 0} accounts`,
              )}
            </span>
          </div>
        ) : null}
      </ConfirmDialog>
      {groupAccountRemovalDialog}
    </>
  );
}
