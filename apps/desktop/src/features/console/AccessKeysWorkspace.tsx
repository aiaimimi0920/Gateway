import { useState } from "react";
import { Disclosure } from "@neuro/ui";

import {
  type AccessKeyBatchPatch,
  type AccessSectionId,
  type AccessKeysWorkspaceProps,
} from "./accessKeysTypes";
import { AccessKeysSection } from "./AccessKeysSection";
import { AccessBundlesSection } from "./AccessBundlesSection";
import { AccessAffinitySection } from "./AccessAffinitySection";
import { AccessCredentialsSection } from "./AccessCredentialsSection";
import { AccessWorkspaceHeader } from "./AccessWorkspaceHeader";
import { useAccessKeysViewModel } from "./useAccessKeysViewModel";
import "./AccessKeysWorkspace.css";

export {
  ACCESS_DEFAULT_AFFINITY_DRAFT,
  ACCESS_DEFAULT_BUNDLE_DRAFT,
  ACCESS_DEFAULT_CREDENTIAL_DRAFT,
  ACCESS_DEFAULT_KEY_DRAFT,
  ACCESS_DEFAULT_ROTATION_DRAFT,
  ACCESS_DEFAULT_VERIFY_DRAFT,
  buildAccessBundleInput,
  buildAccessKeyInput,
  buildUserCredentialInput,
  parseScopeList,
} from "./accessKeysTypes";
export type {
  AccessAffinityDraft,
  AccessBundleDraft,
  AccessKeyBatchPatch,
  AccessKeyDraft,
  AccessPanelState,
  AccessRevealedSecret,
  AccessSectionId,
  AccessKeysWorkspaceProps,
  ApiAccessRotationDraft,
  TranslateFn,
  UserCredentialDraft,
  UserCredentialVerifyDraft,
} from "./accessKeysTypes";

export function AccessKeysWorkspace({
  t,
  notice,
  editorLocked,
  refreshing,
  onRefresh,
  catalog,
  revealedSecret,
  onDismissSecret,
  keyDraft,
  onKeyDraftChange,
  onCreateKey,
  creatingKey,
  keyBusyId,
  onRotateKey,
  onKeyLifecycle,
  onUpdateKey,
  onCopyKey,
  onBatchDeleteKeys,
  onBatchLifecycleKeys,
  onBatchUpdateKeys,
  bundleDraft,
  onBundleDraftChange,
  onCreateBundle,
  creatingBundle,
  onReplaceBundleItems,
  savingBundleItems,
  affinityDraft,
  onAffinityDraftChange,
  onInspectAffinity,
  onResetAffinity,
  affinity,
  affinityNotice,
  rotationDraft,
  onRotationDraftChange,
  onRotateApiAccess,
  rotatingApiAccess,
  lastRotation,
  credentialDraft,
  onCredentialDraftChange,
  onIssueCredential,
  issuingCredential,
  lastIssuedCredential,
  verifyDraft,
  onVerifyDraftChange,
  onVerifyCredential,
  onRevokeCredential,
  credentialBusy,
  verification,
  credentialNotice,
}: AccessKeysWorkspaceProps) {
  const [openSections, setOpenSections] = useState<AccessSectionId[]>([]);
  const toggleSection = (id: AccessSectionId) => {
    setOpenSections((current) =>
      current.includes(id)
        ? current.filter((entry) => entry !== id)
        : [...current, id],
    );
  };

  const {
    affinityFormIncomplete,
    bundleFormIncomplete,
    bundles,
    catalogEmpty,
    itemCountByBundle,
  } = useAccessKeysViewModel(catalog, keyDraft, bundleDraft, affinityDraft);

  return (
    <div className="nt-access-workspace">
      <AccessWorkspaceHeader
        notice={notice}
        onDismissSecret={onDismissSecret}
        revealedSecret={
          revealedSecret?.kind === "access-key" ? null : revealedSecret
        }
        t={t}
      />

      <AccessKeysSection
        catalog={catalog}
        refreshing={refreshing}
        onRefresh={onRefresh}
        revealedSecret={revealedSecret}
        onDismissSecret={onDismissSecret}
        creatingKey={creatingKey}
        editorLocked={editorLocked}
        keyBusyId={keyBusyId}
        keyDraft={keyDraft}
        onCreateKey={onCreateKey}
        onKeyDraftChange={onKeyDraftChange}
        onKeyLifecycle={onKeyLifecycle}
        onRotateKey={onRotateKey}
        onUpdateKey={onUpdateKey}
        onCopyKey={onCopyKey}
        onBatchDeleteKeys={onBatchDeleteKeys}
        onBatchLifecycleKeys={onBatchLifecycleKeys}
        onBatchUpdateKeys={onBatchUpdateKeys}
        t={t}
      />
      {catalog.data?.storageMode !== "local" ? (
        <Disclosure className="nt-access-advanced" title={t("高级管理", "Advanced management")}>
          <div className="nt-access-sections">
            <AccessBundlesSection
              bundleDraft={bundleDraft}
              bundleFormIncomplete={bundleFormIncomplete}
              bundles={bundles}
              catalog={catalog}
              catalogEmpty={catalogEmpty}
              creatingBundle={creatingBundle}
              editorLocked={editorLocked}
              itemCountByBundle={itemCountByBundle}
              onBundleDraftChange={onBundleDraftChange}
              onCreateBundle={onCreateBundle}
              onReplaceBundleItems={onReplaceBundleItems}
              savingBundleItems={savingBundleItems}
              onToggle={toggleSection}
              open={openSections.includes("bundles")}
              t={t}
            />

            <AccessAffinitySection
              affinity={affinity}
              affinityDraft={affinityDraft}
              affinityFormIncomplete={affinityFormIncomplete}
              affinityNotice={affinityNotice}
              editorLocked={editorLocked}
              lastRotation={lastRotation}
              onAffinityDraftChange={onAffinityDraftChange}
              onInspectAffinity={onInspectAffinity}
              onResetAffinity={onResetAffinity}
              onRotateApiAccess={onRotateApiAccess}
              onRotationDraftChange={onRotationDraftChange}
              onToggle={toggleSection}
              open={openSections.includes("affinity")}
              rotationDraft={rotationDraft}
              rotatingApiAccess={rotatingApiAccess}
              t={t}
            />

            <AccessCredentialsSection
              credentialBusy={credentialBusy}
              credentialDraft={credentialDraft}
              credentialNotice={credentialNotice}
              editorLocked={editorLocked}
              issuingCredential={issuingCredential}
              lastIssuedCredential={lastIssuedCredential}
              onCredentialDraftChange={onCredentialDraftChange}
              onIssueCredential={onIssueCredential}
              onRevokeCredential={onRevokeCredential}
              onToggle={() => toggleSection("credentials")}
              onVerifyCredential={onVerifyCredential}
              onVerifyDraftChange={onVerifyDraftChange}
              open={openSections.includes("credentials")}
              t={t}
              verification={verification}
              verifyDraft={verifyDraft}
            />
          </div>
        </Disclosure>
      ) : null}
    </div>
  );
}
