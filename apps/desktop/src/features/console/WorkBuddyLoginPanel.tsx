import { useEffect, useRef, useState } from "react";
import { Button, ButtonLink, Notice } from "@neuro/ui";
import { createWorkBuddyAuthApi, type WorkBuddySession } from "../../api/console/workbuddy-auth";
import { useUiLocale } from "../../i18n/UiLocaleProvider";
import { useManagedOAuth, type ManagedOAuthProps, type OAuthOperations } from "./useManagedOAuth";
import { workbuddy, type WorkBuddyKind } from "./workbuddyCatalog";

export type WorkBuddyOperations = OAuthOperations<WorkBuddySession>;
const policy = {
  polling: (status: string) => ["waiting_user", "ready", "importing"].includes(status),
  rejected: ["console_secret_access_required", "workbuddy_login_rejected", "console_revision_conflict"],
};

export function approvedLogin(kind: WorkBuddyKind, raw: string): string | null {
  const origin = new URL(workbuddy[kind].source).origin;
  if (!raw.startsWith(origin + "/login?") || raw.length > 4096 || raw.includes("#")) return null;
  try {
    const url = new URL(raw);
    const state = url.searchParams.get("state");
    const platform = kind === "workbuddy-cn" ? "workbuddy" : "workbuddy-ai";
    if (url.href !== raw || url.searchParams.size !== 2 || url.searchParams.get("platform") !== platform
      || !state || !/^[!-~]{1,1024}$/.test(state)) return null;
    return url.href;
  } catch { return null; }
}

// Only creation includes a login link. Keep it in this mounted panel, never in the save receipt.
function Approval({ kind, session }: { kind: WorkBuddyKind; session: WorkBuddySession }) {
  const { t } = useUiLocale();
  const [href] = useState(() => approvedLogin(kind, session.authorizationUrl ?? ""));
  const opened = useRef(false);
  const [failed, setFailed] = useState(false);
  useEffect(() => {
    if (!href) return;
    const fail = () => setFailed(true);
    window.addEventListener("gateway:oauth-browser-failed", fail);
    if (!opened.current) {
      opened.current = true;
      try { window.open(href, "_blank", "noopener,noreferrer"); }
      catch { fail(); }
    }
    return () => window.removeEventListener("gateway:oauth-browser-failed", fail);
  }, [href]);
  if (!href) return <Notice tone="danger">{t("授权地址与所选地区不符，请取消后重试。", "Invalid regional sign-in URL. Cancel and try again.")}</Notice>;
  return <>
    <Notice tone={failed ? "warning" : "info"}>{t(
      "请在 WorkBuddy 网页完成授权。若浏览器未打开，请点击下方链接。完成后返回此处，账号和模型会自动显示。",
      "Approve access in WorkBuddy. If the browser did not open, use the link below. Return here to review your account and models.",
    )}</Notice>
    <ButtonLink href={href} target="_blank" rel="noopener noreferrer" onClick={() => setFailed(false)}>
      {t("打开 WorkBuddy 授权页", "Open WorkBuddy sign-in")}
    </ButtonLink>
  </>;
}

type Props = ManagedOAuthProps<WorkBuddySession> & { kind: WorkBuddyKind; onActivityChange(active: boolean): void };
export function WorkBuddyLoginPanel(props: Props) {
  const { t } = useUiLocale();
  const flow = useManagedOAuth(props, createWorkBuddyAuthApi, policy);
  const { session, busy, pending, active, uncertain, stale } = flow;
  const unresolved = uncertain || session?.status === "save_unconfirmed";
  const locked = Boolean(busy || pending || active || unresolved);
  const disabled = props.disabled || !props.expectedRevision || !props.managementToken;
  useEffect(() => {
    props.onActivityChange(locked);
    return () => props.onActivityChange(false);
  }, [props.onActivityChange, locked]);
  const errors: Record<string, string> = {
    workbuddy_login_personal_only: t("只支持个人账号，请切换账号后重试。", "Switch to a personal account and try again."),
    workbuddy_login_duplicate: t("该账号已在池中，请编辑原账号并重新授权。", "This account already exists. Reauthorize it from Edit account."),
    workbuddy_login_identity_mismatch: t("登录账号与原账号不同，未覆盖原凭证。", "Account mismatch. The saved credential was not changed."),
    workbuddy_login_catalog_failed: t("未能读取账号模型目录，未保存账号。请重新登录或使用 JSON 手动指定模型。", "Could not load models. No account was saved. Retry or import JSON with manual models."),
    console_revision_conflict: t("配置已变化，请重新授权。", "Configuration changed. Sign in again."),
  };
  return <section className="n-stack" aria-label="WorkBuddy">
    {disabled && <Notice>{t("请先保存服务商配置。", "Save the provider configuration first.")}</Notice>}
    {!active && !unresolved && <Button variant="primary" loading={busy === "create"} disabled={disabled || locked}
      onClick={() => void flow.run({ action: "create", input: {
        providerId: props.providerId, credentialId: props.credentialId, expectedRevision: props.expectedRevision,
      } })}>{t("通过 WorkBuddy 网页登录", "Sign in with WorkBuddy")}</Button>}
    {pending && <Notice>{t("等待敏感信息访问权限", "Waiting for secret access")}</Notice>}
    {stale && active && <Notice tone="warning">{t("配置已变化，请取消后重新授权。", "Configuration changed. Cancel and sign in again.")}</Notice>}
    {session?.status === "waiting_user" && !stale && <Approval key={session.id} kind={props.kind} session={session} />}
    {session?.status === "ready" && !unresolved && <>
      <Notice tone="success">{session.accountName} · {t(`目录中有 ${session.modelCount} 个模型`, `${session.modelCount} models listed`)}</Notice>
      <Button variant="primary" disabled={disabled || stale || Boolean(busy || pending)}
        onClick={() => void flow.run({ action: "import" })}>{props.credentialId ? t("确认更新授权", "Update authorization") : t("保存账号", "Save account")}</Button>
    </>}
    {active && session?.status !== "importing" && !unresolved && <Button disabled={Boolean(busy)}
      onClick={() => void flow.run({ action: "cancel" })}>{t("取消登录", "Cancel sign-in")}</Button>}
    {session?.status === "importing" && <Notice>{t("正在保存账号…", "Saving account…")}</Notice>}
    {session?.status === "failed" && <Notice tone="danger">{errors[session.errorCode ?? ""] ?? t("授权失败，请重新登录。", "Sign-in failed. Please try again.")}</Notice>}
    {session?.status === "expired" && <Notice>{t("授权已过期，请重新登录。", "Sign-in expired. Try again.")}</Notice>}
    {unresolved && <Notice tone="warning">{t("保存结果未确认，请核对账号列表，不要重复提交。", "Save unconfirmed. Check the account list before retrying.")}</Notice>}
    {flow.pollStopped && <Button onClick={flow.resumePolling}>{t("继续检查状态", "Continue checking status")}</Button>}
    {flow.error && <Notice tone="danger">{flow.error}</Notice>}
  </section>;
}
