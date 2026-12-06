import { Check, X } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { pushAppToast } from "../../components/AppToast";
import { parseCashMicros } from "./cashAmount";
import { useCashBillingApi } from "./useCashBillingApi";

/** Compact 30px [倍率 | 1.0] prefix capsule inside CredentialDialog's 3-column meta row. */
export function AccountBillingInlineRow({
  providerId,
  accountId,
  disabled,
  t,
}: {
  providerId: string;
  accountId: string;
  disabled: boolean;
  t: (zh: string, en: string) => string;
}) {
  const [editing, setEditing] = useState(false);
  const [displayRate, setDisplayRate] = useState("1.0");

  useEffect(() => {
    setEditing(false);
    setDisplayRate("1.0");
  }, [providerId, accountId]);

  if (!editing) {
    return (
      <div className="nt-credential-inline-capsule">
        <span className="nt-credential-inline-capsule__prefix" aria-hidden="true">
          {t("倍率", "Rate")}
        </span>
        <button
          type="button"
          className="nt-credential-rate-btn"
          aria-label={t("修改计费倍率", "Edit billing multiplier")}
          title={t("点击查看或修改账号计费倍率", "Click to view or edit account billing multiplier")}
          disabled={disabled || !providerId || !accountId}
          onClick={() => setEditing(true)}
        >
          {displayRate}
        </button>
      </div>
    );
  }

  return (
    <AccountBillingInlineEditor
      providerId={providerId}
      accountId={accountId}
      disabled={disabled}
      onSaved={(nextRate) => {
        setDisplayRate(nextRate || "1.0");
        setEditing(false);
      }}
      onCancel={() => setEditing(false)}
      t={t}
    />
  );
}

function AccountBillingInlineEditor({
  providerId,
  accountId,
  disabled,
  onSaved,
  onCancel,
  t,
}: {
  providerId: string;
  accountId: string;
  disabled: boolean;
  onSaved(nextRate: string): void;
  onCancel(): void;
  t: (zh: string, en: string) => string;
}) {
  const { api, token, sessionBusy } = useCashBillingApi();
  const [value, setValue] = useState("");
  const [loaded, setLoaded] = useState(false);
  const [pending, setPending] = useState(false);
  const [error, setError] = useState("");
  const lifetime = useRef<AbortController | null>(null);
  const inputRef = useRef<HTMLInputElement | null>(null);

  useEffect(() => {
    const controller = new AbortController();
    lifetime.current = controller;
    setLoaded(false);
    setError("");
    if (token) {
      void api
        .pricing(token, providerId, controller.signal)
        .then((result) => {
          if (controller.signal.aborted) return;
          const current = Object.hasOwn(result.accountBillingMultipliers, accountId)
            ? result.accountBillingMultipliers[accountId]
            : undefined;
          setValue(current === undefined ? "" : String(current));
          setLoaded(true);
          setTimeout(() => inputRef.current?.focus(), 0);
        })
        .catch(() => {
          if (!controller.signal.aborted) {
            setError(t("读取失败", "Load failed"));
          }
        });
    }
    return () => controller.abort();
  }, [accountId, api, providerId, t, token]);

  const inputDisabled = disabled || sessionBusy || !token || !loaded || pending;

  const save = async () => {
    const controller = lifetime.current;
    if (inputDisabled || !token || !controller || controller.signal.aborted) return;
    const trimmed = value.trim();
    const ppm = trimmed === "" ? 1_000_000 : parseCashMicros(trimmed);
    if (ppm === null || ppm > 1_000_000_000_000) {
      setError(t("倍率无效", "Invalid rate"));
      return;
    }
    setPending(true);
    setError("");
    try {
      await api.saveMultiplier(token, providerId, accountId, trimmed || null, controller.signal);
      if (!controller.signal.aborted) {
        pushAppToast("info", t("已保存计费倍率", "Saved billing multiplier"));
        onSaved(trimmed);
      }
    } catch {
      if (!controller.signal.aborted) {
        setError(t("保存失败", "Save failed"));
      }
    } finally {
      if (!controller.signal.aborted) {
        setPending(false);
      }
    }
  };

  return (
    <div
      className="nt-credential-inline-capsule nt-credential-inline-capsule--wide"
      data-error={error ? "true" : undefined}
      title={error || undefined}
    >
      <span className="nt-credential-inline-capsule__prefix" aria-hidden="true">
        {t("倍率", "Rate")}
      </span>
      <input
        ref={inputRef}
        className="nt-credential-inline-capsule__input"
        aria-label={t("账户倍率", "Account multiplier")}
        value={value}
        disabled={inputDisabled}
        inputMode="decimal"
        placeholder="1.0"
        onChange={(event) => setValue(event.currentTarget.value)}
        onKeyDown={(event) => {
          if (event.key === "Enter") {
            event.preventDefault();
            void save();
          } else if (event.key === "Escape") {
            event.preventDefault();
            event.stopPropagation();
            onCancel();
          }
        }}
      />
      {error ? (
        <span className="nt-credential-rate-err" role="alert">
          {error}
        </span>
      ) : null}
      <button
        type="button"
        className="nt-credential-rate-icon nt-credential-rate-icon--ok"
        aria-label={t("应用倍率", "Apply multiplier")}
        disabled={inputDisabled}
        onClick={() => void save()}
      >
        <Check size={12} aria-hidden="true" />
      </button>
      <button
        type="button"
        className="nt-credential-rate-icon"
        aria-label={t("取消修改倍率", "Cancel multiplier edit")}
        disabled={pending}
        onClick={onCancel}
      >
        <X size={12} aria-hidden="true" />
      </button>
    </div>
  );
}
