import { useEffect, useMemo } from "react";
import { Button, Dialog, Notice } from "@neuro/ui";
import { LumaAccountTools } from "./LumaAccountTools";
import { isLumaMcpProvider } from "./lumaMcp";
import { isCodexProvider } from "./siteHealth";
import { supportsAccountDiscovery } from "./accountDiscovery";
import { catalogProviderKind } from "./officialModelCatalog";
import { AccountGroupDialog } from "./AccountGroupDialog";
import { AccountBillingInlineRow } from "./AccountBillingInlineRow";
import { CredentialDialog } from "./CredentialDialog";
import { sessionProductForPreset } from "./providerSessionProducts";
import { isBedrockProvider } from "./bedrockMaterial";
import { isQwenProvider } from "./qwenEndpoint";
import { modelIdPolicy } from "./providerModelId";
import { useCredentialKeyReveal } from "./useCredentialKeyReveal";
import { useChatgptWebBrowserCapture } from "./useChatgptWebBrowserCapture";
import { DimCatalogPanel } from "./DimCatalogPanel";
import { savedDimBinding, stageDimCatalog } from "./dimModelCatalog";
import { dimSite } from "./dimCatalog";
import { NousCatalogPanel } from "./NousCatalogPanel";
import { savedNousBinding, stageNousCatalog } from "./nousModelCatalog";
import { isNousProvider } from "./nousCatalog";
import { isLobsterAiProvider } from "./lobsteraiCatalog";
import { LobsterAiCatalogPanel } from "./LobsterAiCatalogPanel";
import { savedLobsterAiBinding, stageLobsterAiCatalog } from "./lobsteraiModelCatalog";
import { FreebuffCatalogPanel } from "./FreebuffCatalogPanel";
import { savedFreebuffBusiness, savedFreebuffModelKeys, stageFreebuffCatalog } from "./freebuffBusiness";
import { isVertexOAuthProvider } from "./vertexOAuth";
import { googleWebAuthFamily } from "./GoogleWebAccountImport";
import { GeminiManualAddDialog } from "./GeminiManualAddDialog";
import { PilotActionDialog } from "./PilotActionDialog";
import { ProviderCatalogDialog } from "./ProviderCatalogDialog";
import { sapDeploymentLookup } from "../../api/sapAiCoreDeployments";
import { ProviderModelMappingDialog } from "./ProviderModelMappingDialog";
import { CredentialPruneDialog } from "./CredentialPruneDialog";
import { isWorkBuddy } from "./workbuddyCatalog";
import { useConsoleOAuthAuthentication } from "./ConsoleOAuthAuthentication";
import type { useConsoleController } from "./useConsoleController";

type ConsoleGlobalDialogsProps = {
  controller: Pick<
    ReturnType<typeof useConsoleController>,
    | "activePilotManagedAccount"
    | "credentialPruneReview"
    | "closeCredentialPruneReview"
    | "applyCredentialPruneReview"
    | "discoverAccount"
    | "discoverAccountModels"
    | "discoverChatgptModels"
    | "discoverProviderModels"
    | "accountGroupDialogOpen"
    | "displayedAccountCatalog"
    | "groupDirectory"
    | "setAccountGroupDialogOpen"
    | "submitAccountGroup"
    | "activePilotProbeResult"
    | "activePilotStatsView"
    | "accountPilotSections"
    | "testPolicyDocument"
    | "applyTestPolicy"
    | "applyTestPlanChanges"
    | "loadProviderProbeResults"
    | "applyCredentialDialogValue"
    | "applyPilotProbeSchedule"
    | "applyProviderCatalogDraft"
    | "applyProviderProbeSchedule"
    | "closeGeminiManualAddDialog"
    | "openGeminiManualAddDialog"
    | "closePilotActionDialog"
    | "credentialDialogState"
    | "client"
    | "refresh"
    | "routeConfig"
    | "credentialProbeBusy"
    | "credentialProviderOptions"
    | "draftDirty"
    | "draftDocumentState"
    | "draftMatchesActiveRevision"
    | "editorLocked"
    | "error"
    | "autosavePending"
    | "retrySave"
    | "explicitCredentialIds"
    | "geminiManualAddDialogState"
    | "hasSecretAccess"
    | "pilotActionDialog"
    | "pilotScheduleEnabled"
    | "pilotScheduleIntervalMinutes"
    | "providerCatalogDialogOpen"
    | "providerCatalogDrivers"
    | "providerModelMappingTarget"
    | "providerProbeBusy"
    | "providerProbeError"
    | "providerProbeResponse"
    | "requestGeminiManualAddCompletion"
    | "secretDialogOpen"
    | "session"
    | "setCredentialDialogState"
    | "setPilotScheduleEnabled"
    | "setPilotScheduleIntervalMinutes"
    | "setProviderCatalogDialogOpen"
    | "setProviderModelMappingProviderId"
    | "setSecretDialogOpen"
    | "startPilotProbe"
    | "startProviderProbe"
    | "submitProviderModelMapping"
    | "t"
    | "telemetryError"
  > & {
    accountLedgerGroupOptions?: ReturnType<typeof useConsoleController>["accountLedgerGroupOptions"];
  };
};

// Keep cross-workspace dialogs mounted independently of the route-config gate.
export function ConsoleGlobalDialogs({ controller }: ConsoleGlobalDialogsProps) {
  const {
    activePilotManagedAccount,
    activePilotProbeResult,
    activePilotStatsView,
    applyCredentialDialogValue,
    applyPilotProbeSchedule,
    applyProviderCatalogDraft,
    applyProviderProbeSchedule,
    closeGeminiManualAddDialog,
    closePilotActionDialog,
    credentialDialogState,
    credentialProbeBusy,
    credentialProviderOptions,
    draftDirty,
    draftMatchesActiveRevision,
    editorLocked,
    explicitCredentialIds,
    geminiManualAddDialogState,
    hasSecretAccess,
    pilotActionDialog,
    pilotScheduleEnabled,
    pilotScheduleIntervalMinutes,
    providerCatalogDialogOpen,
    providerModelMappingTarget,
    providerProbeBusy,
    providerProbeError,
    providerProbeResponse,
    requestGeminiManualAddCompletion,
    secretDialogOpen,
    session,
    setCredentialDialogState,
    setPilotScheduleEnabled,
    setPilotScheduleIntervalMinutes,
    setProviderCatalogDialogOpen,
    setProviderModelMappingProviderId,
    setSecretDialogOpen,
    startPilotProbe,
    startProviderProbe,
    submitProviderModelMapping,
    t,
    telemetryError,
  } = controller;

  const discoverSapDeployments = useMemo(() => sapDeploymentLookup(controller.client, session.managementToken, session.secretGrant?.grant ?? null),
    [controller.client, session.managementToken, session.secretGrant?.grant]);
  const revealCredentialKey = useCredentialKeyReveal(controller.client, session.managementToken,
    session.secretGrant?.grant ?? null, controller.routeConfig?.routeConfig.revision.id,
    credentialDialogState?.initialValue?.providerId, credentialDialogState?.initialValue?.credentialId);
  const captureWebBrowser = useChatgptWebBrowserCapture(controller.client, session.managementToken,
    session.secretGrant?.grant ?? null, controller.routeConfig?.routeConfig.revision.id, editorLocked || draftDirty);
  const credentialProvider = (id: string) => controller.draftDocumentState.document?.providers.find((p) =>
    !!p && typeof p === "object" && (p as Record<string, unknown>).id === id) as Record<string, unknown> | undefined;

  const oauth = useConsoleOAuthAuthentication({
    client: controller.client,
    managementToken: session.managementToken,
    secretGrant: session.secretGrant?.grant ?? null,
    expectedRevision: controller.routeConfig?.routeConfig.revision.id ?? "",
    disabled: editorLocked || draftDirty || !draftMatchesActiveRevision,
    webDisabled: editorLocked || draftDirty,
    hasSecretAccess,
    credentialProvider,
    onCursorSaved: () => { void controller.refresh(); },
    credentialSecretConfigured: (providerId, credentialId, field) => {
      const active = controller.routeConfig?.routeConfig;
      const pi = active?.document.providers.findIndex(p => !!p && typeof p === "object" && (p as Record<string, unknown>).id === providerId) ?? -1;
      const provider = active?.document.providers[pi] as Record<string, unknown> | undefined;
      const ci = (Array.isArray(provider?.credentials) ? provider.credentials : []).findIndex(c => c?.id === credentialId);
      return Boolean(pi >= 0 && ci >= 0 && active?.secrets.some(s => s.configured && s.path === `/providers/${pi}/credentials/${ci}/${field}`));
    },
    confirmSecretAccess: async () => {
      if (!session.managementToken) throw new Error(t("管理会话不可用，请重新连接。", "Management session unavailable; reconnect."));
      await session.confirmSecretAccess(session.managementToken);
    },
    onRequestSecretDialog: () => setSecretDialogOpen(true),
    onSaved: () => {
      setCredentialDialogState(null);
      void controller.refresh();
    },
    onOpenGeminiManualAdd: (family, id, label, source) => {
      setCredentialDialogState(null);
      void controller.openGeminiManualAddDialog(family, id, label, source);
    },
  });

  useEffect(() => { if (secretDialogOpen && session.secretGrant) setSecretDialogOpen(false); }, [secretDialogOpen, session.secretGrant, setSecretDialogOpen]);

  return (
    <>
      <CredentialPruneDialog review={controller.credentialPruneReview} locked={editorLocked || draftDirty}
        onClose={controller.closeCredentialPruneReview} onApply={controller.applyCredentialPruneReview} />
      <AccountGroupDialog
        open={controller.accountGroupDialogOpen}
        locked={editorLocked}
        accounts={controller.displayedAccountCatalog.accounts}
        existingGroupIds={controller.groupDirectory.map((group) => group.groupId)}
        onOpenChange={controller.setAccountGroupDialogOpen}
        onSubmit={(value) => !editorLocked && controller.submitAccountGroup(value)}
      />
      <ProviderCatalogDialog
        open={providerCatalogDialogOpen}
        existingProviderIds={credentialProviderOptions.map((provider) => provider.id)}
        existingCredentialIds={explicitCredentialIds}
        drivers={controller.providerCatalogDrivers}
        locked={editorLocked}
        hasSecretAccess={hasSecretAccess}
        onOpenChange={setProviderCatalogDialogOpen}
        onRequestSecretAccess={() => setSecretDialogOpen(true)}
        onSubmit={applyProviderCatalogDraft}
        onDiscover={controller.discoverAccount}
        onDiscoverSapDeployments={discoverSapDeployments}
      />
      {providerModelMappingTarget ? (
        <ProviderModelMappingDialog
          open
          providerId={providerModelMappingTarget.providerId}
          modelPolicy={modelIdPolicy(credentialProvider(providerModelMappingTarget.providerId))}
          providerLabel={providerModelMappingTarget.providerLabel}
          modelOptions={providerModelMappingTarget.modelOptions}
          upstreamModelOptions={providerModelMappingTarget.upstreamModelOptions}
          initialEntries={providerModelMappingTarget.entries}
          locked={editorLocked}
          onOpenChange={(open) => {
            if (!open) {
              setProviderModelMappingProviderId(null);
            }
          }}
          saveError={controller.error}
          savePending={controller.autosavePending || (controller.draftDirty && controller.editorLocked)}
          onSubmit={submitProviderModelMapping}
        />
      ) : null}
      {credentialDialogState && isLumaMcpProvider(credentialProvider(credentialDialogState.initialValue?.providerId ?? "")) ? (
        <Dialog open className="nt-credential-dialog u-modal--420" title={credentialDialogState.mode === "edit" ? t("Luma MCP · 重新授权", "Luma MCP · Reauthorize") : t("Luma MCP · 新增账号", "Luma MCP · Add account")}
          onOpenChange={(open) => { if (!open) setCredentialDialogState(null); }} closeLabel={t("关闭", "Close")}>
          <div className="nt-credential-scroll nt-credential-editor">
            {oauth.renderLuma(credentialDialogState.initialValue!.providerId, undefined,
              credentialDialogState.mode === "edit" ? credentialDialogState.initialValue!.credentialId : undefined)}
          </div>
          <div className="n-dialog-actions u-modal-footer"><Button compact className="u-btn-52" onClick={() => setCredentialDialogState(null)}>{t("关闭", "Close")}</Button></div>
        </Dialog>
      ) : credentialDialogState ? (
        <CredentialDialog
          open
          mode={credentialDialogState.mode}
          initialPanel={credentialDialogState.initialPanel}
          accountTraffic={
            credentialDialogState.mode === "edit" && credentialDialogState.initialValue
              ? (() => {
                  const targetPid = credentialDialogState.initialValue.providerId;
                  const targetAid = credentialDialogState.initialValue.credentialId;
                  const matched = controller.accountPilotSections
                    .flatMap((section) => [
                      ...section.directAccounts,
                      ...section.identityCategories.flatMap((cat) => cat.accounts),
                    ])
                    .find((acc) => acc.providerId === targetPid && acc.accountId === targetAid);
                  return matched
                    ? {
                        models: matched.supportedModels ?? [],
                        traffic: matched.modelTraffic,
                        displayName: matched.displayName,
                      }
                    : null;
                })()
              : null
          }
          renderBillingRow={(providerId, credentialId, disabled) => (
            <AccountBillingInlineRow
              providerId={providerId}
              accountId={credentialId}
              disabled={disabled}
              t={t}
            />
          )}
          routingGroupOptions={controller.accountLedgerGroupOptions}
          providerOptions={credentialProviderOptions}
          supportsBasispoints={(id) => isCodexProvider(controller.draftDocumentState.document?.providers.find((p) => !!p && typeof p === "object" && (p as Record<string, unknown>).id === id))}
          supportsWebSession={(id) => controller.draftDocumentState.document?.providers.some((p) => !!p && typeof p === "object" && (p as Record<string, unknown>).id === id && (p as Record<string, unknown>).preset === "chatgpt-web-reverse") ?? false}
          sessionProduct={(id) => sessionProductForPreset(credentialProvider(id)?.preset)}
          bedrockProvider={(id) => isBedrockProvider(credentialProvider(id)) ? credentialProvider(id) : undefined}
          qwenProvider={(id) => isQwenProvider(credentialProvider(id)) ? credentialProvider(id) : undefined}
          vertexExpressProvider={(id) => credentialProvider(id)?.preset === "vertex-express-api" ? credentialProvider(id) : undefined}
          vertexOAuthProvider={(id) => isVertexOAuthProvider(credentialProvider(id)) ? credentialProvider(id) : undefined}
          sapProvider={(id) => credentialProvider(id)?.preset === "sap-aicore-chat" ? credentialProvider(id) : undefined}
          lumaAgentsProvider={(id) => credentialProvider(id)?.preset === "lumalabs-api" ? credentialProvider(id) : undefined}
          lumaInferenceProvider={(id) => credentialProvider(id)?.preset === "lumalabs-inference-api" ? credentialProvider(id) : undefined}
          managedWebProvider={(id) => googleWebAuthFamily(credentialProvider(id)?.preset) !== null || credentialProvider(id)?.preset === "producer"}
          existingCredentialIds={explicitCredentialIds}
          initialValue={credentialDialogState.initialValue}
          locked={editorLocked}
          hasSecretAccess={hasSecretAccess}
          onOpenChange={(open) => {
            if (!open) {
              setCredentialDialogState(null);
            }
          }}
          onRequestSecretAccess={() => setSecretDialogOpen(true)}
          onSubmit={applyCredentialDialogValue}
          onDiscover={controller.discoverAccount}
          onDiscoverAccountModels={controller.discoverAccountModels}
          onDiscoverChatgptModels={controller.discoverChatgptModels}
          onDiscoverProviderModels={controller.discoverProviderModels}
          catalogProviderKind={(id) => {
            const provider = controller.draftDocumentState.document?.providers.find((p) => !!p && typeof p === "object" && (p as Record<string, unknown>).id === id);
            return provider && typeof provider === "object" ? catalogProviderKind(provider as Record<string, unknown>) : undefined;
          }}
          discoveryProvider={(id) => {
            const provider = controller.draftDocumentState.document?.providers.find((p) =>
              !!p && typeof p === "object" && (p as Record<string, unknown>).id === id) as Record<string, unknown> | undefined;
            return provider && !catalogProviderKind(provider) && supportsAccountDiscovery(provider) ? { baseUrl: String(provider.base_url ?? "") } : null;
          }}
          onRevealKey={revealCredentialKey}
          modelPolicy={(id) => isNousProvider(credentialProvider(id)) ? modelIdPolicy(credentialProvider(id)) : undefined}
          onCaptureWebBrowser={captureWebBrowser}
          reauthenticationOnly={oauth.reauthenticationOnly}
          manualAuthentication={(id) => isWorkBuddy(credentialProvider(id)?.preset) ? {
            oauthLabel: t("网页登录", "Browser sign-in"), manualLabel: t("手动导入 JSON", "Import JSON"), secretLabel: "WorkBuddy JSON", note: "",
          } : credentialProvider(id)?.preset === "sap-aicore-chat" ? {
            oauthLabel: "", manualLabel: "", secretLabel: "Service Key JSON", note: "",
          } : credentialProvider(id)?.preset === "dots" ? {
            oauthLabel: t("用 ChatGPT 登录", "Sign in with ChatGPT"), manualLabel: t("备用：导入凭据", "Fallback: import credentials"), secretLabel: "Access Token", note: "",
          } : credentialProvider(id)?.preset === "freebuff" ? {
            oauthLabel: t("浏览器批准登录", "Browser approval"), manualLabel: t("现有会话材料", "Existing session material"), secretLabel: "authToken", note: "",
          } : credentialProvider(id)?.preset === "accio" ? {
            oauthLabel: t("Accio 登录", "Accio sign-in"), manualLabel: t("旧手工录入", "Legacy manual input"), secretLabel: "Access Token",
            note: t("仅保留旧手工录入兼容；此字段是 Access Token，不是原生 API Key。不会自动补齐设备、刷新或 SG 材料，亦不代表业务可用。", "Legacy manual input only: this field is an access token, not a native API key. Device, refresh and SG materials are not filled automatically; usability is not implied."),
          } : undefined}
          renderReauthentication={oauth.renderReauthentication}
          renderStoredAccountTools={(providerId, credentialId, disabled, apply) => credentialProvider(providerId)?.preset === "lumalabs-api" ? (
            <LumaAccountTools client={controller.client} providerId={providerId} credentialId={credentialId}
              expectedRevision={controller.routeConfig?.routeConfig.revision.id ?? ""} managementToken={session.managementToken}
              secretGrant={session.secretGrant?.grant ?? null} disabled={disabled || credentialDialogState.initialValue?.enabled === false || draftDirty || !draftMatchesActiveRevision || controller.autosavePending}
              onRequestSecretAccess={() => setSecretDialogOpen(true)} />
          ) : isLobsterAiProvider(credentialProvider(providerId)) ? (
            <LobsterAiCatalogPanel key={`${providerId}:${credentialId}`} client={controller.client}
              binding={savedLobsterAiBinding(credentialProvider(providerId), credentialId)} expectedRevision={controller.routeConfig?.routeConfig.revision.id ?? ""}
              managementToken={session.managementToken} secretGrant={session.secretGrant?.grant ?? null}
              disabled={disabled || draftDirty || !draftMatchesActiveRevision || controller.autosavePending}
              onRequestSecretAccess={() => setSecretDialogOpen(true)} onApply={(catalog) => {
                const binding = savedLobsterAiBinding(credentialProvider(providerId), credentialId);
                return !!binding && apply((value) => stageLobsterAiCatalog(value, catalog, binding));
              }} />
          ) : isNousProvider(credentialProvider(providerId)) ? (
            <NousCatalogPanel key={`${providerId}:${credentialId}`} client={controller.client}
              binding={savedNousBinding(credentialProvider(providerId), credentialId)} expectedRevision={controller.routeConfig?.routeConfig.revision.id ?? ""}
              managementToken={session.managementToken} secretGrant={session.secretGrant?.grant ?? null}
              disabled={disabled || draftDirty || !draftMatchesActiveRevision || controller.autosavePending}
              onRequestSecretAccess={() => setSecretDialogOpen(true)} onApply={(catalog) => {
                const binding = savedNousBinding(credentialProvider(providerId), credentialId);
                return !!binding && apply((value) => stageNousCatalog(value, catalog, binding));
              }} />
          ) : dimSite(credentialProvider(providerId)) ? (
            <DimCatalogPanel key={`${providerId}:${credentialId}`} client={controller.client}
              binding={savedDimBinding(credentialProvider(providerId), credentialId)} expectedRevision={controller.routeConfig?.routeConfig.revision.id ?? ""}
              managementToken={session.managementToken} secretGrant={session.secretGrant?.grant ?? null}
              disabled={disabled || draftDirty || !draftMatchesActiveRevision || controller.autosavePending}
              onRequestSecretAccess={() => setSecretDialogOpen(true)} onApply={(catalog) => {
                const binding = savedDimBinding(credentialProvider(providerId), credentialId);
                return !!binding && apply((value) => stageDimCatalog(value, catalog, binding));
              }} />
          ) : credentialProvider(providerId)?.preset === "freebuff" ? (
            <FreebuffCatalogPanel key={`${providerId}:${credentialId}`} client={controller.client} providerId={providerId} credentialId={credentialId}
              expectedRevision={controller.routeConfig?.routeConfig.revision.id ?? ""} managementToken={session.managementToken}
              secretGrant={session.secretGrant?.grant ?? null} disabled={disabled || draftDirty || !draftMatchesActiveRevision || controller.autosavePending}
              savedBusiness={savedFreebuffBusiness(credentialProvider(providerId), credentialId)}
              savedModelKeys={savedFreebuffModelKeys(credentialProvider(providerId), credentialId)}
              onApply={(catalog, keys) => apply((value) => stageFreebuffCatalog(value, catalog, keys))}
              onRequestSecretAccess={() => setSecretDialogOpen(true)} />
          ) : null}
          renderAuthentication={(id, onActivityChange) => {
            const authentication = oauth.renderAuthentication(id, onActivityChange);
            if (!draftDirty || googleWebAuthFamily(credentialProvider(id)?.preset) !== "gemini-canvas") {
              return authentication;
            }
            const saving = controller.autosavePending || editorLocked;
            return <>
              <Notice tone={saving ? "info" : "danger"}>
                {saving
                  ? t("正在保存配置，请在保存完成后重新打开「添加账号」。", "Saving configuration. Reopen Add account after it finishes.")
                  : t("当前配置尚未保存，无法导入。请先保存更改，再重新打开「添加账号」。", "Save the pending configuration changes and reopen Add account before importing.")}
                {!saving && controller.error && <div>{controller.error}</div>}
                {!saving && controller.error && !controller.draftDocumentState.invalid && (
                  <Button type="button" compact onClick={() => void controller.retrySave()}>
                    {t("重试保存当前配置", "Retry saving current configuration")}
                  </Button>
                )}
              </Notice>
              {authentication}
            </>;
          }}
        />
      ) : null}
      <GeminiManualAddDialog
        geminiManualAddDialogState={geminiManualAddDialogState}
        closeGeminiManualAddDialog={closeGeminiManualAddDialog}
        requestGeminiManualAddCompletion={requestGeminiManualAddCompletion}
        t={t}
      />
      <PilotActionDialog
        activeRevision={controller.routeConfig?.routeConfig.revision.id ?? null}
        authorizationContext={session.secretGrant?.grant ?? null}
        accountPilotSections={controller.accountPilotSections}
        testPolicyDocument={controller.testPolicyDocument}
        applyTestPolicy={controller.applyTestPolicy}
        applyTestPlanChanges={controller.applyTestPlanChanges}
        loadProviderProbeResults={controller.loadProviderProbeResults}
        t={t}
        pilotActionDialog={pilotActionDialog}
        closePilotActionDialog={closePilotActionDialog}
        credentialProbeBusy={credentialProbeBusy}
        activePilotManagedAccount={activePilotManagedAccount}
        activePilotProbeResult={activePilotProbeResult}
        draftDirty={draftDirty}
        draftMatchesActiveRevision={draftMatchesActiveRevision}
        startPilotProbe={startPilotProbe}
        providerProbeBusy={providerProbeBusy}
        providerProbeError={providerProbeError}
        providerProbeResponse={providerProbeResponse}
        startProviderProbe={startProviderProbe}
        editorLocked={editorLocked}
        pilotScheduleEnabled={pilotScheduleEnabled}
        setPilotScheduleEnabled={setPilotScheduleEnabled}
        pilotScheduleIntervalMinutes={pilotScheduleIntervalMinutes}
        setPilotScheduleIntervalMinutes={setPilotScheduleIntervalMinutes}
        applyProviderProbeSchedule={applyProviderProbeSchedule}
        telemetryError={telemetryError}
        activePilotStatsView={activePilotStatsView}
        applyPilotProbeSchedule={applyPilotProbeSchedule}
      />
      {secretDialogOpen && !session.secretGrant ? <Notice tone={session.error ? "danger" : "info"}>
        {session.error ?? t("正在恢复管理会话…", "Restoring management access…")}
        {session.error && session.managementToken ? <Button compact disabled={session.busy}
          onClick={() => void session.confirmSecretAccess(session.managementToken!).catch(() => { })}>{t("重试", "Retry")}</Button> : null}
      </Notice> : null}
    </>
  );
}
