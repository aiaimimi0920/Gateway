import { useEffect, useId, useRef, useState } from "react";
import { ConfirmDialog } from "@neuro/ui";
import { parseAccountGroupBillingMultiplier } from "./accountGroupDraft";
import type { TranslateFn } from "./credentialGroupsWorkspaceTypes";

export function EntitlementMultiplierControl({
  poolName,
  billingMultiplier,
  locked,
  t,
  onConfirmMultiplier,
}: {
  poolName: string;
  billingMultiplier: string;
  locked: boolean;
  t: TranslateFn;
  onConfirmMultiplier: (nextMultiplier: string) => void;
}) {
  const [editing, setEditing] = useState(false);
  const [draft, setDraft] = useState("");
  const [invalid, setInvalid] = useState(false);
  const [pendingValue, setPendingValue] = useState<string | null>(null);
  const errorId = useId();
  const inputRef = useRef<HTMLInputElement>(null);
  const skipBlurRef = useRef(false);

  useEffect(() => {
    setEditing(false);
    setInvalid(false);
  }, [poolName]);

  useEffect(() => {
    if (editing && inputRef.current) {
      inputRef.current.focus();
      inputRef.current.select();
    }
  }, [editing]);

  const startEditing = () => {
    if (locked) return;
    skipBlurRef.current = false;
    setInvalid(false);
    setDraft(billingMultiplier);
    setEditing(true);
  };

  const commitDraft = () => {
    const parsed = parseAccountGroupBillingMultiplier(draft);
    if (parsed === null) {
      setInvalid(true);
      return;
    }
    setInvalid(false);
    setEditing(false);
    if (parsed !== parseAccountGroupBillingMultiplier(billingMultiplier)) {
      setPendingValue(String(parsed));
    }
  };

  return (
    <>
      <div className="nt-ep-mult-capsule" data-error={invalid ? "true" : undefined}>
        <span className="nt-ep-mult-capsule__prefix">{t("倍率", "Rate")}</span>
        {editing ? (
          <input
            ref={inputRef}
            type="text"
            inputMode="decimal"
            className="nt-ep-mult-capsule__input"
            aria-label={t("计费倍率", "Billing multiplier")}
            aria-invalid={invalid}
            aria-describedby={invalid ? errorId : undefined}
            value={draft}
            onChange={(event) => {
              const next = event.target.value;
              setDraft(next);
              if (invalid && parseAccountGroupBillingMultiplier(next) !== null) {
                setInvalid(false);
              }
            }}
            onKeyDown={(event) => {
              if (event.key === "Escape") {
                event.preventDefault();
                skipBlurRef.current = true;
                setInvalid(false);
                setEditing(false);
              } else if (event.key === "Enter") {
                event.preventDefault();
                skipBlurRef.current = true;
                commitDraft();
              }
            }}
            onBlur={() => {
              if (skipBlurRef.current) {
                skipBlurRef.current = false;
                return;
              }
              if (!invalid) {
                commitDraft();
              }
            }}
          />
        ) : (
          <button
            type="button"
            className="nt-ep-mult-capsule__val"
            disabled={locked}
            title={t("双击或点击修改倍率", "Double-click or click to edit multiplier")}
            aria-label={t(
              `计费倍率 ${billingMultiplier}×`,
              `Billing multiplier ${billingMultiplier}x`,
            )}
            onClick={startEditing}
            onDoubleClick={startEditing}
          >
            {billingMultiplier}×
          </button>
        )}
      </div>
      {invalid ? (
        <span id={errorId} role="alert" className="n-sr-only">
          {t("计费倍率必须是大于等于 0 的数字。", "Billing multiplier must be a number >= 0.")}
        </span>
      ) : null}

      <ConfirmDialog
        open={pendingValue !== null}
        danger={false}
        onOpenChange={(open) => {
          if (!open) setPendingValue(null);
        }}
        title={t("修改倍率", "Change multiplier")}
        description=""
        confirmLabel={t("保存", "Save")}
        cancelLabel={t("取消", "Cancel")}
        confirmDisabled={locked}
        onConfirm={() => {
          if (pendingValue !== null) {
            onConfirmMultiplier(pendingValue);
          }
          setPendingValue(null);
        }}
      >
        {pendingValue !== null ? (
          <div className="u-confirm-strip u-confirm-strip--warn">
            <strong>{poolName}</strong>
            <code>
              {billingMultiplier}× → {pendingValue}×
            </code>
          </div>
        ) : null}
      </ConfirmDialog>
    </>
  );
}
