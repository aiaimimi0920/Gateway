import type { RefObject } from "react";
import type { ConsoleAccessKey } from "../../api/contracts";
import {
  AccessKeyBatchDeleteDialog,
  AccessKeyBatchEditDialog,
} from "./AccessKeyBatchDialogs";
import { AccessKeyCashDialog } from "./AccessKeyCashDialog";
import {
  AccessKeyConfirmDialog,
  AccessKeyDialog,
  type PendingKeyAction,
} from "./AccessKeyDialogs";
import { AccessKeyEditDialog } from "./AccessKeyEditDialog";
import type { AccessKeysSectionProps } from "./AccessKeysSection";
import type { AccessKeyBatchPatch } from "./accessKeysTypes";

export function AccessKeySectionModals({
  sectionProps,
  apiBaseUrl,
  busyOrLocked,
  creating,
  onCloseCreate,
  createButtonRef,
  pending,
  onClosePending,
  onConfirmPending,
  billingKey,
  onCloseBilling,
  editingKey,
  onCloseEditing,
  batchModal,
  onCloseBatchModal,
  selectedKeys,
  editableSelectedKeys,
  onKeepInvalidOnly,
  onConfirmBatchDelete,
  onSaveBatchEdit,
}: {
  sectionProps: AccessKeysSectionProps;
  apiBaseUrl: string;
  busyOrLocked: boolean;
  creating: boolean;
  onCloseCreate: () => void;
  createButtonRef: RefObject<HTMLElement | null>;
  pending: PendingKeyAction | null;
  onClosePending: () => void;
  onConfirmPending: () => void;
  billingKey: ConsoleAccessKey | null;
  onCloseBilling: () => void;
  editingKey: ConsoleAccessKey | null;
  onCloseEditing: () => void;
  batchModal: "edit" | "delete" | null;
  onCloseBatchModal: () => void;
  selectedKeys: ConsoleAccessKey[];
  editableSelectedKeys: ConsoleAccessKey[];
  onKeepInvalidOnly: () => void;
  onConfirmBatchDelete: () => void;
  onSaveBatchEdit: (patch: AccessKeyBatchPatch) => Promise<boolean>;
}) {
  const { t, catalog, revealedSecret } = sectionProps;

  return (
    <>
      {billingKey ? (
        <AccessKeyCashDialog
          accessKey={billingKey}
          balance={catalog.data?.balances.find(
            (item) => item.accessKeyId === billingKey.id,
          )}
          onClose={onCloseBilling}
          t={t}
        />
      ) : null}
      <AccessKeyDialog
        {...sectionProps}
        open={creating}
        onClose={onCloseCreate}
        returnFocusRef={createButtonRef}
        apiBaseUrl={apiBaseUrl}
        revealedSecret={pending ? null : revealedSecret}
      />
      <AccessKeyConfirmDialog
        pending={pending}
        busy={busyOrLocked}
        error={catalog.error}
        onClose={onClosePending}
        onConfirm={onConfirmPending}
        t={t}
      />
      <AccessKeyBatchDeleteDialog
        open={batchModal === "delete"}
        keys={selectedKeys}
        busy={busyOrLocked}
        error={catalog.error}
        onKeepInvalidOnly={onKeepInvalidOnly}
        onClose={onCloseBatchModal}
        onConfirm={onConfirmBatchDelete}
        t={t}
      />
      {batchModal === "edit" && catalog.data ? (
        <AccessKeyBatchEditDialog
          open
          keys={editableSelectedKeys}
          skippedRevokedCount={selectedKeys.length - editableSelectedKeys.length}
          catalog={catalog.data}
          busy={busyOrLocked}
          error={catalog.error}
          onClose={onCloseBatchModal}
          onSave={onSaveBatchEdit}
          t={t}
        />
      ) : null}
      {editingKey && catalog.data ? (
        <AccessKeyEditDialog
          key={editingKey.id}
          accessKey={editingKey}
          catalog={catalog.data}
          busy={busyOrLocked}
          error={catalog.error}
          onClose={onCloseEditing}
          onSave={sectionProps.onUpdateKey}
          t={t}
        />
      ) : null}
    </>
  );
}
