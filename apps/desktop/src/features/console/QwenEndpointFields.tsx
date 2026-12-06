import { Field, Input, Notice, Select } from "@neuro/ui";
import { buildQwenEndpoint, QWEN_REGIONS, type QwenEndpointDraft } from "./qwenEndpoint";

export function QwenEndpointFields({
  value,
  onChange,
  disabled,
  t,
}: {
  value: QwenEndpointDraft;
  onChange(value: QwenEndpointDraft): void;
  disabled?: boolean;
  t(zh: string, en: string): string;
}) {
  return (
    <fieldset
      className="nt-qwen-endpoint-fields"
      disabled={disabled}
      style={{ border: 0, padding: 0, margin: 0, minWidth: 0, display: "flex", flexDirection: "column", gap: 6 }}
    >
      <legend className="nt-visually-hidden">
        {t("Qwen 地域与工作空间", "Qwen region and workspace")}
      </legend>
      <div className="nt-catalog-sheet-row">
        <Field label={t("Qwen 地域", "Qwen region")}>
          <Select
            compact
            value={value.region}
            onChange={(e) => onChange({ ...value, region: e.target.value })}
          >
            <option value="">{t("请选择地域", "Select a region")}</option>
            {QWEN_REGIONS.map(([region, zh, en]) => (
              <option key={region} value={region}>
                {t(zh, en)} ({region})
              </option>
            ))}
          </Select>
        </Field>
      </div>
      <div className="nt-catalog-sheet-row nt-dlg-ctrl--mono">
        <Field label={t("Qwen 工作空间", "Qwen workspace")}>
          <Input
            compact
            value={value.workspaceId}
            maxLength={63}
            spellCheck={false}
            autoComplete="off"
            onChange={(e) => onChange({ ...value, workspaceId: e.target.value })}
          />
        </Field>
      </div>
      <div className="nt-catalog-sheet-row nt-dlg-ctrl--mono">
        <Field label={t("Qwen 推理地址", "Qwen inference endpoint")}>
          <Input compact value={buildQwenEndpoint(value) ?? ""} readOnly />
        </Field>
      </div>
      <Notice tone="warning">
        {t(
          "Key 必须属于所选地域与工作空间；与 Coding Plan、Web 的材料和额度不混用。",
          "The Key must belong to this region and workspace; do not mix Coding Plan or Web material and quota.",
        )}
      </Notice>
    </fieldset>
  );
}
