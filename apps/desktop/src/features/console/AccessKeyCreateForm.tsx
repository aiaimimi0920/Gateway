import { Button, CheckboxGroup, Notice } from "@neuro/ui";
import { useId, useState, type RefObject } from "react";
import type {
  ConsoleAccessBundle,
  ConsoleAccessKeyBalance,
  ConsoleAccessKeyGroup,
} from "../../api/contracts";
import { AccessKeyGroupPicker } from "./AccessKeyGroupPicker";
import { validKeyGroups } from "./accessKeyGroups";
import { accessKeyDraftValid } from "./accessKeyPresentation";
import type { AccessKeyDraft, TranslateFn } from "./accessKeysTypes";
import { AccessKeyQuotaFields } from "./AccessKeyQuotaFields";
import { validKeyQuota } from "./accessKeyQuota";
import "./accessKeyDialogs.css";

type Props = {
  draft: AccessKeyDraft;
  onChange(draft: AccessKeyDraft): void;
  onSubmit(): void;
  busy: boolean;
  locked: boolean;
  local: boolean;
  bundles: ConsoleAccessBundle[];
  groups: ConsoleAccessKeyGroup[] | undefined;
  error: string | null;
  t: TranslateFn;
  editing?: boolean;
  balance?: ConsoleAccessKeyBalance;
  cashQuotaSupported?: boolean;
  onCancel?(): void;
  nameInputRef: RefObject<HTMLInputElement | null>;
};

type ValidityChoice = "current" | "0" | "7" | "30" | "90" | "custom";

function localDateInput(date: Date): string {
  return `${date.getFullYear()}-${String(date.getMonth() + 1).padStart(2, "0")}-${String(date.getDate()).padStart(2, "0")}`;
}

export function AccessKeyCreateForm({
  draft,
  onChange,
  onSubmit,
  busy,
  locked,
  local,
  bundles,
  groups,
  error,
  t,
  editing = false,
  balance,
  cashQuotaSupported = false,
  onCancel,
  nameInputRef,
}: Props) {
  const validityGroupId = useId();
  const [validityChoice, setValidityChoice] = useState<ValidityChoice>(() =>
    draft.expiresAt ? "current" : "0",
  );
  const patch = (value: Partial<AccessKeyDraft>) =>
    onChange({ ...draft, ...value });
  const valid =
    (validityChoice !== "custom" || Boolean(draft.expiresAt)) &&
    accessKeyDraftValid(draft) &&
    validKeyGroups(draft.accountGroupIds, groups) &&
    validKeyQuota(draft) &&
    (draft.quotaMode !== "cash_prepaid" || cashQuotaSupported);

  const selectValidity = (choice: ValidityChoice) => {
    setValidityChoice(choice);
    if (choice === "0") {
      patch({ expiresAt: "" });
    } else if (choice === "7" || choice === "30" || choice === "90") {
      patch({
        expiresAt: new Date(
          Date.now() + Number(choice) * 86_400_000,
        ).toISOString(),
      });
    } else if (choice === "custom") {
      const defaultCustom = localDateInput(
        new Date(Date.now() + 30 * 86_400_000),
      );
      patch({
        expiresAt: draft.expiresAt || `${defaultCustom}T23:59:59.999`,
      });
    }
  };

  const tomorrowDate = new Date();
  tomorrowDate.setDate(tomorrowDate.getDate() + 1);
  const tomorrow = localDateInput(tomorrowDate);
  const validityOptions: [ValidityChoice, string][] = [
    ...(editing && validityChoice === "current" && draft.expiresAt
      ? ([["current", t("保持原期", "Current")]] as [ValidityChoice, string][])
      : []),
    ["0", t("永不过期", "Never expires")],
    ["7", t("7 天", "7 days")],
    ["30", t("30 天", "30 days")],
    ["90", t("90 天", "90 days")],
    ["custom", t("自定义", "Custom")],
  ];

  return (
    <form
      className="nt-key-editor"
      onSubmit={(event) => {
        event.preventDefault();
        if (!busy && !locked && valid) onSubmit();
      }}
    >
      <div className="nt-key-dialog__body">
        <fieldset className="nt-key-form" disabled={busy || locked}>
          <label className="u-prefix-field">
            <span className="u-prefix-field__label">{t("名称", "Name")}</span>
            <input
              ref={nameInputRef}
              required
              maxLength={128}
              aria-label={t("名称", "Name")}
              value={draft.displayName}
              placeholder={t("例如：我的客户端", "e.g. My client")}
              onChange={(event) => patch({ displayName: event.target.value })}
            />
          </label>

          <AccessKeyGroupPicker
            inline
            groups={groups}
            selected={draft.accountGroupIds}
            onChange={(accountGroupIds) => patch({ accountGroupIds })}
            disabled={busy || locked}
            t={t}
          />

          <div className="u-prefix-field nt-key-prefix-segments">
            <span className="u-prefix-field__label">
              {t("有效期", "Validity")}
            </span>
            <div
              className="nt-key-inline-radios"
              role="radiogroup"
              aria-label={t("有效期", "Validity")}
            >
              {validityOptions.map(([choice, label]) => (
                <label
                  className="nt-key-radio-pill"
                  key={choice}
                  title={
                    choice === "current" && draft.expiresAt
                      ? new Date(draft.expiresAt).toLocaleString()
                      : undefined
                  }
                >
                  <input
                    type="radio"
                    name={validityGroupId}
                    value={choice}
                    checked={validityChoice === choice}
                    onChange={() => selectValidity(choice)}
                  />
                  <span>{label}</span>
                </label>
              ))}
            </div>
          </div>

          {validityChoice === "custom" ? (
            <label className="u-prefix-field">
              <span className="u-prefix-field__label">
                {t("到期日", "Expires")}
              </span>
              <input
                type="date"
                min={tomorrow}
                aria-label={t("自定义到期日期", "Custom expiry date")}
                value={
                  draft.expiresAt
                    ? localDateInput(new Date(draft.expiresAt))
                    : ""
                }
                onChange={(event) =>
                  patch({
                    expiresAt: event.target.value
                      ? `${event.target.value}T23:59:59.999`
                      : "",
                  })
                }
              />
            </label>
          ) : null}

          <AccessKeyQuotaFields
            draft={draft}
            onChange={patch}
            balance={balance}
            cashQuotaSupported={cashQuotaSupported}
            t={t}
          />

          {!local ? (
            <div className="nt-key-server-fields">
              {(
                [
                  ["ownerType", t("归属类型", "Owner type")],
                  ["ownerId", t("归属 ID", "Owner ID")],
                  ["resolvedProjectId", t("项目 ID", "Project ID")],
                  ["resolvedTenantId", t("租户 ID", "Tenant ID")],
                ] as const
              ).map(([field, label]) => (
                <label className="u-prefix-field" key={field}>
                  <span className="u-prefix-field__label">{label}</span>
                  <input
                    required
                    maxLength={128}
                    aria-label={label}
                    disabled={
                      editing &&
                      (field === "resolvedProjectId" ||
                        field === "resolvedTenantId")
                    }
                    value={draft[field]}
                    onChange={(event) => patch({ [field]: event.target.value })}
                  />
                </label>
              ))}
              <label className="u-prefix-field">
                <span className="u-prefix-field__label">
                  {t("密钥类型", "Key kind")}
                </span>
                <select
                  aria-label={t("密钥类型", "Key kind")}
                  value={draft.keyKind}
                  disabled={editing}
                  onChange={(event) => patch({ keyKind: event.target.value })}
                >
                  <option value="normal">{t("普通", "Normal")}</option>
                  <option value="aggregate">{t("聚合", "Aggregate")}</option>
                </select>
              </label>
            </div>
          ) : null}

          {bundles.length > 0 ? (
            <CheckboxGroup
              label={t("权益包", "Bundles")}
              orientation="vertical"
              options={bundles.map((bundle) => ({
                value: bundle.id,
                label: bundle.displayName || bundle.slug,
              }))}
              values={draft.bundleIds}
              onValuesChange={(bundleIds) => patch({ bundleIds })}
            />
          ) : null}
        </fieldset>
        {error ? <Notice tone="danger">{error}</Notice> : null}
      </div>

      <footer className="u-modal-footer u-modal-footer--end">
        {onCancel ? (
          <Button
            compact
            type="button"
            className="u-btn-52"
            disabled={busy || locked}
            onClick={onCancel}
          >
            {t("取消", "Cancel")}
          </Button>
        ) : null}
        <Button
          compact
          variant="primary"
          className="u-btn-52"
          loading={busy}
          type="submit"
          disabled={busy || locked || !valid}
        >
          {editing ? t("保存", "Save") : t("创建", "Create")}
        </Button>
      </footer>
    </form>
  );
}
