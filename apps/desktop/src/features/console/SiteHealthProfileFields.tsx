import { Checkbox, CheckboxGroup, Field, Input, MultiSelect } from "@neuro/ui";
import { useEffect, useRef, useState } from "react";
import type { RouteAccountGroup } from "./routeAccountCatalog";
import type { SiteHealthConfig } from "./siteHealth";

type Props = {
  config: SiteHealthConfig;
  selectedId: string | null;
  groups: RouteAccountGroup[];
  disabled?: boolean;
  onChange(config: SiteHealthConfig): void;
  t(zh: string, en: string): string;
};

export function SiteHealthProfileFields({
  config,
  selectedId,
  groups,
  disabled,
  onChange,
  t,
}: Props) {
  const selected = config.profiles.find((p) => p.id === selectedId);
  const occupied = new Set(
    config.profiles
      .filter((p) => p.id !== selectedId)
      .flatMap((p) => p.account_group_ids),
  );
  const update = (patch: Partial<NonNullable<typeof selected>>) =>
    onChange({
      ...config,
      profiles: config.profiles.map((p) =>
        p.id === selectedId ? { ...p, ...patch } : p,
      ),
    });
  const name = useRef<HTMLInputElement | null>(null);
  const sharing = useRef<HTMLInputElement | null>(null);
  // Retain removed candidates for this provider session: unchecking must not remove its DOM node.
  const [knownIds, setKnownIds] = useState(() => selected?.account_group_ids ?? []);
  useEffect(() => {
    setKnownIds((previous) => {
      const next = [...new Set([...previous, ...selected?.account_group_ids ?? []])];
      return next.length === previous.length ? previous : next;
    });
  }, [selected?.account_group_ids]);
  const missingIds = [...new Set([...knownIds, ...selected?.account_group_ids ?? []])].filter((id) => !groups.some((g) => g.id === id));
  const values = selected?.account_group_ids ?? [];
  const options = [
    ...groups.map((g) => ({
      value: g.id,
      label: `${g.name || g.id} (${g.id})${occupied.has(g.id) ? t(" · 已绑定其他方案", " · assigned elsewhere") : ""}`,
      disabled: occupied.has(g.id) || (values.length === 1 && values.includes(g.id)),
    })),
    ...missingIds.map((id) => ({
      value: id,
      label: t(`已删除的分组：${id}（只能取消绑定）`, `Missing group: ${id} (can only unbind)`),
      disabled: !values.includes(id),
    })),
  ];
  const groupLabel = t("绑定本地凭证组（可多选共享）", "Local account groups (select multiple to share)");
  const changeGroups = (next: string[]) => {
    update({ account_group_ids: next });
    // The last missing binding becomes all-groups sharing; return to a usable field.
    if (!next.length) (sharing.current?.disabled ? name.current : sharing.current)?.focus();
  };
  if (!selected) return null;
  return (
    <div className="nt-dlg-sheet nt-health-profile-fields">
      <div className="nt-catalog-sheet-row">
        <Field label={t("方案名称", "Plan name")}>
          <Input
            ref={name}
            compact
            maxLength={128}
            value={selected.name}
            onChange={(e) => update({ name: e.target.value })}
          />
        </Field>
      </div>
      <div className="nt-dlg-row" style={{ flexDirection: "column", alignItems: "stretch", gap: 6 }}>
        <Checkbox
          ref={sharing}
          checked={!selected.account_group_ids.length}
          disabled={config.profiles.length !== 1 || !groups.length}
          onChange={(e) =>
            update({
              account_group_ids: e.target.checked ? [] : [groups[0].id],
            })
          }
          label={t("全部分组共享一次检测", "Share one probe across all groups")}
        />
        {options.length > 6 ? (
          <MultiSelect
            compact
            label={groupLabel}
            options={options}
            values={values}
            disabled={disabled || !values.length}
            onValuesChange={changeGroups}
            formatSummary={(count) => t(`已选 ${count}/${options.length} 项`, `${count}/${options.length} selected`)}
            search={{
              label: t("搜索本地凭证组", "Search local account groups"),
              emptyMessage: t("未找到凭证组", "No account groups found"),
            }}
          />
        ) : (
          <CheckboxGroup
            label={groupLabel}
            options={options}
            values={values}
            disabled={disabled || !values.length}
            orientation="vertical"
            onValuesChange={changeGroups}
          />
        )}
      </div>
    </div>
  );
}
