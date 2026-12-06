import { Checkbox, Input, Select, Switch } from "@neuro/ui";
import type { Dispatch, SetStateAction } from "react";
import type { ProviderCatalogDraft, ProviderCatalogTemplate } from "./providerCatalog";
import type { SiteHealthConfig } from "./siteHealth";
import { catalogHealthAdapter } from "./providerCatalogWorkflow";
import {
  officialHealthAdapter,
  officialHealthAdapters,
  selectHealthAdapter,
} from "./officialHealthAdapters";
import { gatewayHealthAdapters } from "./gatewayHealthAdapters";
import { CatalogField, type CatalogFieldsProps } from "./ProviderCatalogFields";

/** V2 compact 2/1/3-column prefix-capsule Site Health tab inside ProviderCatalogDialog. */
export function ProviderCatalogHealthFields({
  t,
  workflow,
  update,
  locked,
  template,
  draft,
  setDraft,
}: CatalogFieldsProps & {
  template: ProviderCatalogTemplate;
  draft: ProviderCatalogDraft;
  setDraft: Dispatch<SetStateAction<ProviderCatalogDraft>>;
}) {
  const health = workflow.health;
  const preset = catalogHealthAdapter(template);
  const fixed = !template.custom;
  const official = officialHealthAdapter(health.adapter);
  const change = (patch: Partial<SiteHealthConfig>) => update({ health: { ...health, ...patch } });
  const disabled = locked || !health.enabled;
  const clearToken = () =>
    setDraft((current) => ({
      ...current,
      secrets: Object.fromEntries(
        Object.entries(current.secrets ?? {}).filter(([key]) => key !== "site_health/auth/token"),
      ),
    }));

  return (
    <div className="nt-dlg-sheet">
      <div className="nt-catalog-grid-2">
        <CatalogField name={t("站点健康", "Site health")}>
          <Switch
            aria-label={t("站点健康", "Site health")}
            disabled={locked || !preset}
            checked={health.enabled}
            onChange={(event) => {
              change({ enabled: event.target.checked });
              if (!event.target.checked) clearToken();
            }}
          />
        </CatalogField>
        <CatalogField name={t("策略", "Policy")}>
          <Select
            compact
            aria-label={t("控制策略", "Control policy")}
            disabled={disabled}
            value={health.mode}
            onChange={(event) => change({ mode: event.target.value as SiteHealthConfig["mode"] })}
          >
            <option value="advisory">{t("仅提示", "Advisory")}</option>
            <option value="restrict">{t("低于阈值禁用", "Restrict below threshold")}</option>
          </Select>
        </CatalogField>
      </div>

      <div className="nt-catalog-grid-2">
        <CatalogField name={t("适配器", "Adapter")} mono>
          {fixed ? (
            <Input
              compact
              aria-label={t("适配器", "Adapter")}
              readOnly
              value={preset ?? t("未匹配", "No matching adapter")}
            />
          ) : (
            <Select
              compact
              aria-label={t("适配器", "Adapter")}
              disabled={disabled}
              value={health.adapter}
              onChange={(event) => {
                update({
                  health: {
                    ...health,
                    ...selectHealthAdapter(
                      health,
                      event.target.value as SiteHealthConfig["adapter"],
                    ),
                  },
                });
                clearToken();
              }}
            >
              <option value="auto">{t("自动（公开接口）", "Automatic")}</option>
              <optgroup label={t("网关系统", "Gateway systems")}>
                {Object.entries(gatewayHealthAdapters).map(([id, name]) => (
                  <option key={id} value={id}>
                    {name}
                  </option>
                ))}
              </optgroup>
              <optgroup label={t("官方状态", "Official status")}>
                {Object.entries(officialHealthAdapters).map(([id, item]) => (
                  <option key={id} value={id}>
                    {item.name}
                  </option>
                ))}
              </optgroup>
            </Select>
          )}
        </CatalogField>

        <CatalogField name={t("过期", "Stale")}>
          <Select
            compact
            aria-label={t("未知或过期信息", "Unknown or stale data")}
            disabled={disabled}
            value={health.unknown_policy}
            onChange={(event) =>
              change({
                unknown_policy: event.target.value as SiteHealthConfig["unknown_policy"],
              })
            }
          >
            <option value="allow">{t("放行", "Allow")}</option>
            <option value="block">{t("阻止", "Block")}</option>
          </Select>
        </CatalogField>
      </div>

      <CatalogField name={t("监控URL", "URL")} mono>
        <Input
          compact
          type="url"
          aria-label={t("监控站地址", "Monitor URL")}
          readOnly={fixed || Boolean(official)}
          disabled={!fixed && disabled}
          value={official?.url ?? health.site_url ?? ""}
          onChange={(event) => {
            change({ site_url: event.target.value || null });
            clearToken();
          }}
        />
      </CatalogField>

      <div className="nt-catalog-grid-3">
        <CatalogField name={t("阈值", "Min %")} mono>
          <Input
            compact
            type="number"
            min={0}
            max={100}
            aria-label={t("最低成功率 %", "Minimum success rate %")}
            value={health[("minimum_success_rate")]}
            disabled={disabled}
            onChange={(event) => change({ minimum_success_rate: Number(event.target.value) })}
          />
        </CatalogField>
        <CatalogField name={t("间隔", "Poll s")} mono>
          <Input
            compact
            type="number"
            min={30}
            max={86400}
            aria-label={t("刷新间隔（秒）", "Refresh interval (seconds)")}
            value={health[("refresh_interval_secs")]}
            disabled={disabled}
            onChange={(event) => change({ refresh_interval_secs: Number(event.target.value) })}
          />
        </CatalogField>
        <CatalogField name={t("有效", "Max s")} mono>
          <Input
            compact
            type="number"
            min={30}
            max={604800}
            aria-label={t("信息有效期（秒）", "Maximum age (seconds)")}
            value={health[("max_age_secs")]}
            disabled={disabled}
            onChange={(event) => change({ max_age_secs: Number(event.target.value) })}
          />
        </CatalogField>
      </div>

      {!fixed && (
        <>
          <div className="nt-catalog-grid-2">
            <CatalogField name={t("监控分组", "Groups")}>
              <Input
                compact
                aria-label={t("监控分组", "Monitor groups")}
                disabled={disabled || Boolean(official)}
                placeholder={t("选填", "Optional")}
                value={health.monitor_groups.join(", ")}
                onChange={(event) =>
                  change({
                    monitor_groups: event.target.value
                      .split(",")
                      .map((entry) => entry.trim())
                      .filter(Boolean),
                  })
                }
              />
            </CatalogField>
            <CatalogField name={t("监控认证", "Auth")}>
              <Select
                compact
                aria-label={t("监控认证", "Monitor authentication")}
                disabled={disabled || Boolean(official) || health.adapter === "auto"}
                value={health.auth.kind}
                onChange={(event) => {
                  change({
                    auth: {
                      kind: event.target.value as SiteHealthConfig["auth"]["kind"],
                      header: "x-api-key",
                      token: null,
                    },
                  });
                  clearToken();
                }}
              >
                <option value="none">{t("无需认证", "None")}</option>
                <option value="bearer">Bearer</option>
                <option value="api_key">API key</option>
              </Select>
            </CatalogField>
          </div>

          {health.auth.kind === "api_key" && (
            <CatalogField name="Header" mono>
              <Select
                compact
                aria-label={t("认证 Header", "Authentication header")}
                disabled={disabled}
                value={health.auth.header ?? "x-api-key"}
                onChange={(event) => {
                  change({ auth: { ...health.auth, header: event.target.value } });
                  clearToken();
                }}
              >
                <option value="x-api-key">x-api-key</option>
                <option value="api-key">api-key</option>
              </Select>
            </CatalogField>
          )}

          {health.auth.kind !== "none" && (
            <CatalogField name={t("监控密钥", "Token")} mono>
              <Input
                compact
                type="password"
                aria-label={t("监控密钥", "Monitor token")}
                autoComplete="new-password"
                disabled={disabled}
                value={draft.secrets?.["site_health/auth/token"] ?? ""}
                onChange={(event) =>
                  setDraft((current) => ({
                    ...current,
                    secrets: { ...current.secrets, "site_health/auth/token": event.target.value },
                  }))
                }
              />
            </CatalogField>
          )}

          <div className="nt-catalog-inline-bar">
            <span className="nt-catalog-inline-bar__prefix">{t("内网监控", "Private")}</span>
            <div className="nt-catalog-inline-bar__ctrl">
              <Checkbox
                label={t("允许内网地址", "Allow private addresses")}
                disabled={disabled || Boolean(official)}
                checked={health.allow_private_network}
                onChange={(event) => change({ allow_private_network: event.target.checked })}
              />
            </div>
          </div>
        </>
      )}
    </div>
  );
}
