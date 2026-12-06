import { Button, Input, Notice, Tab, TabList, TabPanel, TabsRoot } from "@neuro/ui";
import { useCallback, useMemo, type Dispatch, type Ref, type SetStateAction } from "react";
import type { ConsoleCredentialPoolAutomationDriver } from "../../api/contracts";
import type { DiscoverSapDeployments } from "../../api/sapAiCoreDeployments";
import { CatalogFirstAccountFields } from "./CatalogFirstAccountFields";
import { kiroProfileTarget } from "./kiroOAuthCatalog";
import { OPENCODE_FREE_ID } from "./opencodeFreeCatalog";
import type { ProviderCatalogDraft, ProviderCatalogTemplate } from "./providerCatalog";
import type { CatalogTab } from "./ProviderCatalogDialog";
import { CatalogField } from "./ProviderCatalogFields";
import { ProviderCatalogHealthFields } from "./ProviderCatalogHealthFields";
import { ProviderCatalogMappingFields, type ReadCatalogMappings } from "./ProviderCatalogMappingFields";
import { ProviderCatalogPoolFields } from "./ProviderCatalogPoolFields";
import { ProviderCatalogRequestFields } from "./ProviderCatalogRequestFields";
import { ProviderCatalogTestFields } from "./ProviderCatalogTestFields";
import {
  CALL_ADAPTERS,
  SPECIAL_ADAPTERS,
  type CatalogWorkflow,
} from "./providerCatalogWorkflow";
import { buildQwenEndpoint, emptyQwenEndpoint } from "./qwenEndpoint";
import { QwenEndpointFields } from "./QwenEndpointFields";
import { setCatalogDeploymentUrl } from "./sapAiCore";
import { SapAiCoreFields } from "./SapAiCoreFields";
import { vertexTargetBase } from "./vertexOAuth";
import { VertexTargetFields } from "./VertexTargetFields";

export type ProviderCatalogFormProps = {
  t(zh: string, en: string): string;
  selectedTemplate: ProviderCatalogTemplate;
  draft: ProviderCatalogDraft;
  setDraft: Dispatch<SetStateAction<ProviderCatalogDraft>>;
  locked: boolean;
  tab: CatalogTab;
  setTab(tab: CatalogTab): void;
  drivers: readonly ConsoleCredentialPoolAutomationDriver[];
  readMappingsRef: Ref<ReadCatalogMappings>;
  validationError: string | null;
  discoverSapDeployments?: DiscoverSapDeployments;
  hasSecretAccess: boolean;
  onRequestSecretAccess(): void;
  onCancel?(): void;
};

export function ProviderCatalogForm({
  t,
  selectedTemplate,
  draft,
  setDraft,
  locked,
  tab,
  setTab,
  drivers,
  readMappingsRef,
  validationError,
  discoverSapDeployments,
  hasSecretAccess,
  onRequestSecretAccess,
  onCancel,
}: ProviderCatalogFormProps) {
  const update = useCallback(
    (patch: Partial<CatalogWorkflow>) =>
      setDraft((current) => ({ ...current, workflow: { ...current.workflow!, ...patch } })),
    [setDraft],
  );
  const fields = { t, workflow: draft.workflow!, update, locked };
  const allTabs = [
    ["basics", t("基础与账号", "Basics & account"), t("基础", "Base")],
    ["request", t("调用配置", "Call settings"), t("调用", "Call")],
    ["mapping", t("模型映射", "Model mapping"), t("映射", "Map")],
    ["tests", t("自动测试", "Automatic tests"), t("测试", "Test")],
    ["pool", t("账号池", "Account pool"), t("号池", "Pool")],
    ["health", t("站点健康", "Site health"), t("健康", "Health")],
  ] as const;
  const tabs = allTabs.filter(
    ([id]) =>
      !["lumalabs-mcp", "kilo-free", OPENCODE_FREE_ID, "cursor-remote-oauth"].includes(
        selectedTemplate.id,
      ) || id === "basics",
  );
  const hasRequestTab = tabs.some(([id]) => id === "request");
  const wf = draft.workflow;
  const callSummary = wf
    ? wf.specialAdapter !== "none"
      ? t("专用通道", "Specialized")
      : selectedTemplate.id === "chatgpt"
        ? "OpenAI Responses"
        : selectedTemplate.id === "openai" || selectedTemplate.compatibility === "openai"
          ? "OpenAI API"
          : t(CALL_ADAPTERS[wf.callAdapter][0], CALL_ADAPTERS[wf.callAdapter][1])
    : "";
  const fpSummary = wf
    ? wf.specialAdapter === "antigravity_oauth"
      ? "Antigravity"
      : wf.specialAdapter !== "none"
        ? t("会话指纹", "Session")
        : draft.requestClientProfile && draft.requestClientProfile !== "auto"
          ? !selectedTemplate.custom && draft.requestClientProfile === "codex_cli"
            ? "Codex"
            : draft.requestClientProfile
          : t("自动", "Auto")
    : "";
  const spSummary = wf
    ? t(SPECIAL_ADAPTERS[wf.specialAdapter][0], SPECIAL_ADAPTERS[wf.specialAdapter][1])
    : "";

  const basics = (
    <div className="nt-dlg-sheet nt-provider-catalog__basics">
      <div className="nt-catalog-grid-2">
        <CatalogField name={t("名称", "Name")}>
          <Input
            compact
            aria-label={t("名称", "Name")}
            value={draft.providerLabel}
            disabled={locked}
            onChange={(event) =>
              setDraft((current) => ({ ...current, providerLabel: event.target.value }))
            }
          />
        </CatalogField>
        <CatalogField name="ID" mono>
          <Input
            compact
            aria-label="Provider ID"
            value={draft.providerId}
            maxLength={256}
            disabled={locked}
            onChange={(event) =>
              setDraft((current) => ({ ...current, providerId: event.target.value }))
            }
          />
        </CatalogField>
      </div>
      {!["cloudflare-workers-ai", "cursor-remote-oauth"].includes(selectedTemplate.id) && (
        <CatalogField name="URL" mono>
          <Input
            compact
            aria-label="Base URL"
            type="url"
            value={draft.baseUrl}
            disabled={locked}
            readOnly={
              !selectedTemplate.custom &&
              !["azure-api", "sap-aicore-chat"].includes(selectedTemplate.id)
            }
            spellCheck={false}
            onChange={(event) =>
              setDraft((current) => setCatalogDeploymentUrl(current, event.target.value))
            }
          />
        </CatalogField>
      )}
      {selectedTemplate.id === "sap-aicore-chat" && (
        <SapAiCoreFields
          draft={draft}
          setDraft={setDraft}
          disabled={locked}
          discover={tab === "basics" ? discoverSapDeployments : undefined}
          hasSecretAccess={hasSecretAccess}
          onRequestSecretAccess={onRequestSecretAccess}
        />
      )}
      {selectedTemplate.preset === "qwen-official-api" && (
        <div className="nt-provider-catalog__qwen">
          <QwenEndpointFields
            t={t}
            disabled={locked}
            value={draft.qwenEndpoint ?? emptyQwenEndpoint()}
            onChange={(qwenEndpoint) =>
              setDraft((current) => ({
                ...current,
                qwenEndpoint,
                baseUrl: buildQwenEndpoint(qwenEndpoint) ?? "",
              }))
            }
          />
        </div>
      )}
      {selectedTemplate.id === "vertex-oauth" && (
        <VertexTargetFields
          value={draft.vertexTarget ?? { project: "", location: "" }}
          quota={false}
          disabled={locked}
          onChange={(vertexTarget) =>
            setDraft((current) => ({
              ...current,
              vertexTarget,
              baseUrl: vertexTargetBase(vertexTarget) ?? "",
            }))
          }
        />
      )}
      {selectedTemplate.id === "kiro-oauth" && (
        <CatalogField name="Profile ARN" mono>
          <Input
            compact
            value={draft.kiroProfileArn ?? ""}
            disabled={locked}
            maxLength={2048}
            spellCheck={false}
            onChange={(event) => {
              const kiroProfileArn = event.target.value;
              setDraft((current) => ({
                ...current,
                kiroProfileArn,
                baseUrl: kiroProfileTarget(kiroProfileArn) ?? "",
              }));
            }}
          />
        </CatalogField>
      )}
      <CatalogFirstAccountFields
        template={selectedTemplate}
        draft={draft}
        setDraft={setDraft}
        locked={locked}
        t={t}
      />
      {hasRequestTab && wf ? (
        <button
          type="button"
          className="nt-provider-catalog__adapter-strip"
          onClick={() => setTab("request")}
        >
          <span className="nt-ep-truncate nt-mono">
            <strong>{callSummary}</strong> · {t("指纹", "FP")} <strong>{fpSummary}</strong> ·{" "}
            {t("专用", "Spec")} <strong>{spSummary}</strong>
          </span>
          <span className="nt-provider-catalog__adapter-jump" aria-hidden="true">
            {t("适配器 ›", "Adapters ›")}
          </span>
        </button>
      ) : null}
    </div>
  );

  const requestPanel = useMemo(
    () => (
      <ProviderCatalogRequestFields
        t={t}
        workflow={draft.workflow!}
        update={update}
        locked={locked}
        template={selectedTemplate}
        draft={draft}
        setDraft={setDraft}
      />
    ),
    [
      t,
      draft.workflow,
      draft.requestClientProfile,
      draft.recoveryWait,
      draft.baseUrl,
      update,
      locked,
      selectedTemplate,
      setDraft,
    ],
  );
  const mappingPanel = useMemo(
    () => (
      <ProviderCatalogMappingFields
        key={draft.templateId}
        t={t}
        workflow={draft.workflow!}
        update={update}
        locked={locked}
        models={draft.supportedModels}
        readMappingsRef={readMappingsRef}
      />
    ),
    [draft.templateId, draft.workflow, draft.supportedModels, locked, readMappingsRef, t, update],
  );
  const testsPanel = useMemo(
    () => (
      <ProviderCatalogTestFields
        key={draft.templateId}
        t={t}
        workflow={draft.workflow!}
        update={update}
        locked={locked}
      />
    ),
    [draft.templateId, draft.workflow, locked, t, update],
  );
  const poolPanel = useMemo(
    () => (
      <ProviderCatalogPoolFields
        key={draft.templateId}
        t={t}
        workflow={draft.workflow!}
        update={update}
        locked={locked}
        draft={draft}
        setDraft={setDraft}
        drivers={drivers}
      />
    ),
    [draft.templateId, draft.workflow, draft.secrets, drivers, locked, setDraft, t, update],
  );
  const healthPanel = useMemo(
    () => (
      <ProviderCatalogHealthFields
        t={t}
        workflow={draft.workflow!}
        update={update}
        locked={locked}
        template={selectedTemplate}
        draft={draft}
        setDraft={setDraft}
      />
    ),
    [draft.workflow, draft.secrets, locked, selectedTemplate, setDraft, t, update],
  );

  const panel = {
    basics,
    request: requestPanel,
    mapping: mappingPanel,
    tests: testsPanel,
    pool: poolPanel,
    health: healthPanel,
  };

  return (
    <div className="nt-provider-catalog__form" aria-label={t("服务商配置", "Provider configuration")}>
      <TabsRoot
        className="nt-provider-catalog__tab-root"
        value={tab}
        onValueChange={(next) => setTab(next as CatalogTab)}
      >
        <TabList
          className="nt-provider-catalog__tabs u-modal-head-right u-segments"
          label={t("服务商标准配置", "Provider configuration tabs")}
        >
          {tabs.map(([id, fullName, shortName]) => (
            <Tab
              key={id}
              value={id}
              aria-label={tabs.length > 1 ? fullName : undefined}
            >
              {tabs.length > 1 ? shortName : fullName}
            </Tab>
          ))}
        </TabList>
        <div className="nt-provider-catalog__panels">
          {tabs.map(([id]) => (
            <TabPanel key={id} value={id} forceMount hidden={tab !== id}>
              {panel[id]}
            </TabPanel>
          ))}
        </div>
      </TabsRoot>
      <footer className="nt-provider-catalog__actions u-modal-footer">
        <div className="nt-provider-catalog__error">
          {validationError && <Notice tone="danger">{validationError}</Notice>}
        </div>
        {onCancel ? (
          <Button compact type="button" onClick={onCancel}>
            {t("取消", "Cancel")}
          </Button>
        ) : null}
        <Button compact variant="primary" type="submit" disabled={locked}>
          {t("添加", "Add")}
        </Button>
      </footer>
    </div>
  );
}
