import { Field, Input } from "@neuro/ui";
import { useUiLocale } from "../../i18n/UiLocaleProvider";
import type { VertexTarget } from "./vertexOAuth";

export function VertexTargetFields({
  value,
  disabled,
  fixed = false,
  quotaFixed = fixed,
  quota = true,
  onChange,
}: {
  value: VertexTarget;
  disabled: boolean;
  fixed?: boolean;
  quotaFixed?: boolean;
  quota?: boolean;
  onChange(value: VertexTarget): void;
}) {
  const { t } = useUiLocale();
  return (
    <>
      <div className="nt-catalog-grid-2">
        <div className="nt-catalog-sheet-row nt-dlg-ctrl--mono">
          <Field label="Project">
            <Input
              compact
              value={value.project}
              maxLength={256}
              disabled={disabled}
              readOnly={fixed}
              autoComplete="off"
              spellCheck={false}
              onChange={(event) => {
                if (!fixed) onChange({ ...value, project: event.target.value });
              }}
            />
          </Field>
        </div>
        <div className="nt-catalog-sheet-row nt-dlg-ctrl--mono">
          <Field label="Location">
            <Input
              compact
              value={value.location}
              maxLength={52}
              disabled={disabled}
              readOnly={fixed}
              autoComplete="off"
              spellCheck={false}
              onChange={(event) => {
                if (!fixed) onChange({ ...value, location: event.target.value });
              }}
            />
          </Field>
        </div>
      </div>
      {quota && (
        <div className="nt-catalog-sheet-row nt-dlg-ctrl--mono">
          <Field label={t("Quota Project（可选）", "Quota project (optional)")}>
            <Input
              compact
              value={value.quota_project ?? ""}
              maxLength={256}
              disabled={disabled}
              readOnly={quotaFixed}
              autoComplete="off"
              spellCheck={false}
              onChange={(event) => {
                if (quotaFixed) return;
                const { quota_project: _previous, ...base } = value;
                onChange(
                  event.target.value ? { ...base, quota_project: event.target.value } : base,
                );
              }}
            />
          </Field>
        </div>
      )}
    </>
  );
}
