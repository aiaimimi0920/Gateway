import { Checkbox, Field, Input, Select } from "@neuro/ui";
import type { ProbePolicy } from "./siteHealth";
import { officialHealthAdapter, officialHealthScopeNote } from "./officialHealthAdapters";
import { SiteHealthAdapterFields } from "./SiteHealthAdapterFields";

type Props = {
  policy: ProbePolicy;
  onChange(value: ProbePolicy): void;
  groups: string;
  mapping: string;
  onText(groups: string, mapping: string): void;
  t(zh: string, en: string): string;
};

/** Policy fields are ordinary metadata; no monitoring token is accepted here. */
export function SiteHealthPolicyFields({
  policy: p,
  onChange,
  groups,
  mapping,
  onText,
  t,
}: Props) {
  const official = officialHealthAdapter(p.adapter);
  return (
    <div className="nt-dlg-sheet nt-health-policy-fields">
      <div className="nt-storage-grid-2">
        <div className="nt-catalog-sheet-row">
          <Field label={t("策略", "Policy")}>
            <Select
              compact
              aria-label={t("控制策略", "Policy")}
              value={p.mode}
              onChange={(e) =>
                onChange({ ...p, mode: e.target.value as ProbePolicy["mode"] })
              }
            >
              <option value="advisory">{t("仅提示", "Advisory")}</option>
              <option value="restrict">
                {t("低于阈值时禁用模型", "Exclude models below threshold")}
              </option>
            </Select>
          </Field>
        </div>
        <div className="nt-catalog-sheet-row">
          <Field label={t("过期", "Stale")}>
            <Select
              compact
              aria-label={t("未知或过期信息", "Unknown or stale information")}
              value={p.unknown_policy}
              onChange={(e) =>
                onChange({
                  ...p,
                  unknown_policy: e.target.value as ProbePolicy["unknown_policy"],
                })
              }
            >
              <option value="allow">{t("放行", "Allow")}</option>
              <option value="block">{t("阻止", "Block")}</option>
            </Select>
          </Field>
        </div>
      </div>

      <SiteHealthAdapterFields policy={p} onChange={onChange} t={t} />

      <div className="nt-storage-grid-3">
        <div className="nt-catalog-sheet-row">
          <Field label={t("阈值", "Min %")}>
            <Input
              compact
              type="number"
              min={0}
              max={100}
              aria-label={t("最低成功率 %", "Minimum success rate %")}
              disabled={!!official}
              value={p.minimum_success_rate}
              onChange={(e) =>
                onChange({ ...p, minimum_success_rate: e.target.valueAsNumber })
              }
            />
          </Field>
        </div>
        <div className="nt-catalog-sheet-row">
          <Field label={t("间隔", "Interval")}>
            <Input
              compact
              type="number"
              min={30}
              max={86400}
              aria-label={t("刷新间隔（秒）", "Refresh interval (seconds)")}
              value={p.refresh_interval_secs}
              onChange={(e) =>
                onChange({ ...p, refresh_interval_secs: e.target.valueAsNumber })
              }
            />
          </Field>
        </div>
        <div className="nt-catalog-sheet-row">
          <Field label={t("有效", "Max age")}>
            <Input
              compact
              type="number"
              min={30}
              max={604800}
              aria-label={t("信息有效期（秒）", "Maximum age (seconds)")}
              value={p.max_age_secs}
              onChange={(e) =>
                onChange({ ...p, max_age_secs: e.target.valueAsNumber })
              }
            />
          </Field>
        </div>
      </div>

      <div className="nt-catalog-sheet-row" hidden={!!official}>
        <Field label={t("分组", "Groups")}>
          <Input
            compact
            aria-label={t("监控分组（逗号分隔）", "Monitor groups (comma separated)")}
            value={groups}
            placeholder="sub2api: group ID"
            onChange={(e) => onText(e.target.value, mapping)}
          />
        </Field>
      </div>
      <div className="nt-dlg-row" hidden={!!official}>
        <Checkbox
          checked={p.allow_private_network}
          onChange={(e) =>
            onChange({ ...p, allow_private_network: e.target.checked })
          }
          label={t(
            "允许访问所选站点的内网地址",
            "Allow private network addresses for this site",
          )}
        />
      </div>
      {officialHealthScopeNote(p.adapter, t) && (
        <small className="nt-site-health__wide" role="note" style={{ padding: "4px 10px" }}>
          {officialHealthScopeNote(p.adapter, t)}
        </small>
      )}
    </div>
  );
}
