import {
  Button,
  CheckboxGroup,
  Field,
  Input,
  Notice,
  Select,
} from "@neuro/ui";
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
      const defaultCustom = localDateInput(new Date(Date.now() + 30 * 86_400_000));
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

  const footerHint = !draft.displayName.trim()
    ? t("请输入密钥名称", "Enter a key name")
    : draft.accountGroupIds.length === 0
      ? t("请至少选择 1 个权益组", "Select at least 1 group")
      : !validKeyQuota(draft)
        ? t("请填写有效的额度上限", "Enter a valid allowance")
        : editing
          ? ""
          : t("创建后仅展示一次完整明文", "Full secret is shown once on creation");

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
          <Field label={t("名称", "Name")}>
            <Input
              ref={nameInputRef}
              required
              maxLength={128}
              value={draft.displayName}
              placeholder={t("例如：我的客户端", "e.g. My client")}
              onChange={(event) => patch({ displayName: event.target.value })}
            />
          </Field>

          <AccessKeyGroupPicker
            inline
            groups={groups}
            selected={draft.accountGroupIds}
            onChange={(accountGroupIds) => patch({ accountGroupIds })}
            disabled={busy || locked}
            t={t}
          />

          <div className="nt-key-field-stack">
            <div className="nt-key-field-head">
              <span className="nt-key-field-label">
                {t("有效期", "Validity")}
              </span>
              {validityChoice === "current" && draft.expiresAt ? (
                <small className="n-muted">
                  {new Date(draft.expiresAt).toLocaleString()}
                </small>
              ) : null}
            </div>
            <div
              className="n-segmented nt-key-seg-grid"
              role="radiogroup"
              aria-label={t("有效期", "Validity")}
            >
              {validityOptions.map(([choice, label]) => (
                <label className="n-segment" key={choice}>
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
            {validityChoice === "custom" ? (
              <Input
                type="date"
                min={tomorrow}
                aria-label={t("自定义到期日期", "Custom expiry date")}
                value={draft.expiresAt ? localDateInput(new Date(draft.expiresAt)) : ""}
                onChange={(event) =>
                  patch({
                    expiresAt: event.target.value
                      ? `${event.target.value}T23:59:59.999`
                      : "",
                  })
                }
              />
            ) : null}
          </div>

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
                <Field label={label} key={field}>
                  <Input
                    required
                    maxLength={128}
                    disabled={
                      editing &&
                      (field === "resolvedProjectId" ||
                        field === "resolvedTenantId")
                    }
                    value={draft[field]}
                    onChange={(event) => patch({ [field]: event.target.value })}
                  />
                </Field>
              ))}
              <Field label={t("密钥类型", "Key kind")}>
                <Select
                  value={draft.keyKind}
                  disabled={editing}
                  onChange={(event) => patch({ keyKind: event.target.value })}
                >
                  <option value="normal">{t("普通", "Normal")}</option>
                  <option value="aggregate">{t("聚合", "Aggregate")}</option>
                </Select>
              </Field>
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
      </div>

      <footer className="nt-key-dialog__footer">
        {error ? (
          <Notice tone="danger" tabIndex={0} title={error}>
            {error}
          </Notice>
        ) : footerHint ? (
          <small className="n-muted nt-key-footer-hint">{footerHint}</small>
        ) : null}
        <div className="n-dialog-actions">
          {onCancel ? (
            <Button
              type="button"
              disabled={busy || locked}
              onClick={onCancel}
            >
              {t("取消", "Cancel")}
            </Button>
          ) : null}
          <Button
            variant="primary"
            loading={busy}
            type="submit"
            disabled={busy || locked || !valid}
          >
            {editing ? t("保存", "Save") : t("创建 API Key", "Create API Key")}
          </Button>
        </div>
      </footer>
    </form>
  );
}
