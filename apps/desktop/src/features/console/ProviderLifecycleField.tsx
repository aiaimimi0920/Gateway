import { Check, Pencil, X } from "lucide-react";
import { useCallback, useEffect, useId, useRef, useState } from "react";
import { IconButton, Input, Notice } from "@neuro/ui";
import type { TranslateFn } from "./accountsLedgerTypes";

type Props = {
  providerLabel: string;
  label: string;
  shortLabel?: string;
  value: string;
  secret?: boolean;
  configured?: boolean;
  numeric?: boolean;
  minimum?: number;
  maximum?: number;
  disabled: boolean;
  discardDraft?: boolean;
  unavailableReason?: string;
  description?: string;
  onEdit?: () => void;
  onSave?: (value: string) => boolean | void;
  t: TranslateFn;
};

/** Drafts are private to the open editor; cancel/explicit lock never retains a password. */
export function ProviderLifecycleField({ providerLabel, label, shortLabel, value, secret = false,
  configured = false, numeric = false, minimum = 0, maximum = Number.MAX_SAFE_INTEGER,
  disabled, discardDraft = false, unavailableReason, description, onSave, onEdit, t,
}: Props) {
  const inputId = useId();
  const [editing, setEditing] = useState(false);
  const [draft, setDraft] = useState("");
  const [savedSecret, setSavedSecret] = useState(false);
  const [error, setError] = useState("");
  const saving = useRef(false);
  const restoreFocus = useRef(false);
  const editButton = useRef<HTMLButtonElement>(null);
  const field = useRef<HTMLDivElement>(null);
  const close = useCallback(() => {
    restoreFocus.current = true;
    setEditing(false);
    setDraft("");
    setError("");
  }, []);
  useEffect(() => {
    if (!editing && restoreFocus.current) {
      restoreFocus.current = false;
      editButton.current?.focus();
    }
  }, [editing]);
  useEffect(() => {
    if (!editing) return;
    const handleEscape = (event: KeyboardEvent) => {
      if (event.key !== "Escape" || !(event.target instanceof Node) ||
        !field.current?.contains(event.target)) return;
      // Radix listens in document capture. Consume Escape here first so the
      // active inline editor closes without dismissing its settings dialog.
      event.preventDefault();
      event.stopPropagation();
      close();
    };
    window.addEventListener("keydown", handleEscape, true);
    return () => window.removeEventListener("keydown", handleEscape, true);
  }, [editing, close]);
  useEffect(() => {
    if (discardDraft) {
      setEditing(false);
      setDraft("");
      setError("");
    }
  }, [discardDraft]);
  const save = () => {
    if (disabled || !onSave || saving.current) return;
    if (numeric && (!/^\d+$/.test(draft) || !Number.isSafeInteger(Number(draft)) ||
      Number(draft) < minimum || Number(draft) > maximum)) {
      setError(t(`请输入 ${minimum} 至 ${maximum} 之间的安全整数。`, `Enter a safe integer between ${minimum} and ${maximum}.`));
      return;
    }
    if (secret && draft.length === 0) return;
    saving.current = true;
    try {
      if (onSave(draft) !== false) {
        if (secret) setSavedSecret(true);
        close();
      }
    } finally { saving.current = false; }
  };
  const display = secret ? (configured || savedSecret ? "••••" : "—") : value || "—";
  return (
    <div ref={field} className={`nt-provider-lifecycle__field${editing ? " nt-provider-lifecycle__field--editing" : ""}`}>
      <label htmlFor={editing ? inputId : undefined} className="nt-provider-lifecycle__label" title={description ? `${label}: ${description}` : label}>{shortLabel ?? label}</label>
      {editing ? <>
        <Input compact autoFocus id={inputId} className="nt-provider-lifecycle__field-input"
          type={secret ? "password" : numeric ? "number" : "text"}
          autoComplete={secret ? "new-password" : "off"}
          min={numeric ? minimum : undefined} step={numeric ? 1 : undefined}
          inputMode={numeric ? "numeric" : undefined}
          aria-label={`${providerLabel} ${label}`} aria-invalid={Boolean(error)}
          aria-describedby={error ? `${inputId}-error` : undefined}
          value={draft} disabled={disabled}
          onChange={(event) => { setDraft(event.currentTarget.value); setError(""); }}
          onKeyDown={(event) => {
            if (event.key === "Enter") { event.preventDefault(); save(); }
          }} />
        <IconButton compact variant="quiet" label={t(`保存 ${providerLabel} ${label}`, `Save ${providerLabel} ${label}`)}
          disabled={disabled || (secret && !draft)} onClick={save}><Check size={14} aria-hidden="true" /></IconButton>
        <IconButton compact variant="quiet" label={t(`取消编辑 ${providerLabel} ${label}`, `Cancel editing ${providerLabel} ${label}`)}
          onClick={close}><X size={14} aria-hidden="true" /></IconButton>
      </> : <>
        <span className="nt-provider-lifecycle__field-value" title={secret ? undefined : display}>{display}</span>
        <IconButton ref={editButton} compact variant="quiet"
          label={t(`编辑 ${providerLabel} ${label}`, `Edit ${providerLabel} ${label}`)}
          title={unavailableReason || t("编辑并保存到路由草稿", "Edit in the route draft")}
          disabled={disabled || (!onSave && !onEdit)} onClick={() => { if (onEdit) { onEdit(); return; } setDraft(secret ? "" : value); setError(""); setEditing(true); }}>
          <Pencil size={14} aria-hidden="true" />
        </IconButton>
      </>}
      {error ? <Notice tone="danger" id={`${inputId}-error`} className="nt-provider-lifecycle__field-error">{error}</Notice> : null}
    </div>
  );
}
