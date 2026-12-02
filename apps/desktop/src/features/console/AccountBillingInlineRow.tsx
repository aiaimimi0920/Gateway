import { Button, Input } from "@neuro/ui";
import { useEffect, useRef, useState } from "react";
import { pushAppToast } from "../../components/AppToast";
import { parseCashMicros } from "./cashAmount";
import { useCashBillingApi } from "./useCashBillingApi";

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

  useEffect(() => {
    setEditing(false);
  }, [providerId, accountId]);

  if (!editing) {
    return (
      <div className="nt-dlg-row">
        <span className="nt-dlg-label">{t("计费倍率", "Billing rate")}</span>
        <div className="nt-dlg-ctrl">
          <button
            type="button"
            className="nt-mp-quiet-btn"
            disabled={disabled || !providerId || !accountId}
            onClick={() => setEditing(true)}
          >
            {t("修改倍率", "Edit rate")}
          </button>
        </div>
      </div>
    );
  }

  return (
    <AccountBillingInlineEditor
      providerId={providerId}
      accountId={accountId}
      disabled={disabled}
      onDone={() => setEditing(false)}
      t={t}
    />
  );
}

function AccountBillingInlineEditor({
  providerId,
  accountId,
  disabled,
  onDone,
  t,
}: {
  providerId: string;
  accountId: string;
  disabled: boolean;
  onDone(): void;
  t: (zh: string, en: string) => string;
}) {
  const { api, token, sessionBusy } = useCashBillingApi();
  const [value, setValue] = useState("");
  const [loaded, setLoaded] = useState(false);
  const [pending, setPending] = useState(false);
  const [error, setError] = useState("");
  const lifetime = useRef<AbortController | null>(null);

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
        onDone();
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
    <div className="nt-dlg-row">
      <span className="nt-dlg-label">{t("计费倍率", "Billing rate")}</span>
      <div className="nt-dlg-ctrl">
        {error ? (
          <span style={{ color: "var(--n-danger)", fontSize: 11 }}>{error}</span>
        ) : null}
        <Input
          compact
          className="nt-dlg-num-input"
          aria-label={t("账户倍率", "Account multiplier")}
          value={value}
          disabled={inputDisabled}
          inputMode="decimal"
          placeholder="1"
          onChange={(event) => setValue(event.currentTarget.value)}
          onKeyDown={(event) => {
            if (event.key === "Enter") {
              event.preventDefault();
              void save();
            } else if (event.key === "Escape") {
              event.preventDefault();
              onDone();
            }
          }}
        />
        <span className="nt-dlg-unit">×</span>
        <Button compact variant="primary" loading={pending} disabled={inputDisabled} onClick={() => void save()}>
          {t("应用", "Apply")}
        </Button>
        <Button compact disabled={pending} onClick={onDone}>
          {t("取消", "Cancel")}
        </Button>
      </div>
    </div>
  );
}
