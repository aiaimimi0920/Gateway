import { Button, Field, Input, Select } from "@neuro/ui";
import type { ProbePolicy } from "./siteHealth";
import { officialHealthAdapter, officialHealthAdapters, selectHealthAdapter } from "./officialHealthAdapters";
import { gatewayHealthAdapters, gatewayHealthFamily, legacyHealthReader } from "./gatewayHealthAdapters";

type Props = {
  policy: ProbePolicy;
  onChange(value: ProbePolicy): void;
  t(zh: string, en: string): string;
};

/** Changing a family is explicit; merely displaying an old plan must not broaden its auth audience. */
export function SiteHealthAdapterFields({ policy, onChange, t }: Props) {
  const family = gatewayHealthFamily(policy.adapter);
  const legacy = legacyHealthReader(policy.adapter);
  const official = officialHealthAdapter(policy.adapter);
  const select = (adapter: ProbePolicy["adapter"]) => onChange(selectHealthAdapter(policy, adapter));
  return (
    <>
      <div className="nt-catalog-sheet-row">
        <Field label={t("适配器", "Adapter")}>
          <Select
            compact
            value={family}
            onChange={(event) => select(event.target.value as ProbePolicy["adapter"])}
          >
            <option value="auto">
              {t("自动（仅公开接口）", "Automatic (public capabilities)")}
            </option>
            <optgroup label={t("网关系统", "Gateway systems")}>
              {Object.entries(gatewayHealthAdapters).map(([id, label]) => (
                <option key={id} value={id}>
                  {id === "compatible-gateway" ? t(label, "Compatible gateway (unconfirmed type)") : label}
                </option>
              ))}
            </optgroup>
            <optgroup label={t("官方服务", "Official services")}>
              {Object.entries(officialHealthAdapters).map(([id, item]) => (
                <option key={id} value={id}>
                  {item.name}
                </option>
              ))}
            </optgroup>
          </Select>
        </Field>
      </div>
      <div className="nt-catalog-sheet-row">
        <Field label={t("监控站地址（留空使用本站）", "Monitor URL (empty: this site)")}>
          <Input
            compact
            type="url"
            value={official?.url ?? policy.site_url ?? ""}
            readOnly={!!official}
            placeholder={t("留空使用本站", "Empty: use provider URL")}
            onChange={(event) => onChange({ ...policy, site_url: event.target.value || null })}
          />
        </Field>
      </div>
      {family === "one-api" && (
        <small className="nt-site-health__wide" role="note">
          {t(
            "One API 的模型健康依赖站点扩展，不保证原版提供。",
            "One API model health depends on optional site extensions; upstream support is not assumed.",
          )}
        </small>
      )}
      {legacy && (
        <div className="nt-dlg-row nt-site-health__wide" role="note">
          <small>
            {t("旧读取器", "Legacy reader")}: <code>{legacy}</code>
          </small>
          <Button compact onClick={() => select(family)}>
            {t("改为按网关自动识别", "Use gateway capability discovery")}
          </Button>
        </div>
      )}
    </>
  );
}
