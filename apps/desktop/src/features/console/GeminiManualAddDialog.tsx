import { Badge, Button, Dialog, Notice } from "@neuro/ui";
import { useState } from "react";
import { canManuallyCompleteGeminiAuthSession } from "./geminiCredentialDraft";
import type { useGeminiManualAddSession } from "./useGeminiManualAddSession";

type ManualAddSession = ReturnType<typeof useGeminiManualAddSession>;
const validationPrompt = "法国的首都在哪里";
type GeminiManualAddDialogProps = {
  geminiManualAddDialogState: ManualAddSession["geminiManualAddDialogState"];
  closeGeminiManualAddDialog: ManualAddSession["closeGeminiManualAddDialog"];
  requestGeminiManualAddCompletion: ManualAddSession["requestGeminiManualAddCompletion"];
  t: (zh: string, en: string) => string;
};

// The surrounding Notice owns the only live region, including copy feedback.
function ValidationPrompt({ t }: Pick<GeminiManualAddDialogProps, "t">) {
  const [copy, setCopy] = useState<"idle" | "pending" | "copied" | "failed">("idle");
  async function copyPrompt() {
    setCopy("pending");
    try {
      await navigator.clipboard.writeText(validationPrompt);
      setCopy("copied");
    } catch {
      setCopy("failed");
    }
  }
  return <span className="nt-gemini-manual-prompt">
    {t("登录后发送", "After sign-in, send")} <code>{validationPrompt}</code>
    <Button compact disabled={copy === "pending"} onClick={() => { void copyPrompt(); }}>
      {copy === "copied" ? t("已复制", "Copied") : copy === "failed" ? t("复制失败", "Copy failed") : t("复制", "Copy")}
    </Button>
  </span>;
}

export function GeminiManualAddDialog({
  geminiManualAddDialogState,
  closeGeminiManualAddDialog,
  requestGeminiManualAddCompletion,
  t,
}: GeminiManualAddDialogProps) {
  if (!geminiManualAddDialogState) {
    return null;
  }
  const { targetFamily, providerId, importMethod, session, busy } = geminiManualAddDialogState;
  const systemBrowser = importMethod === "system_browser" || session?.browserMode === "system";
  const webWaiting = targetFamily === "gemini-web" && session?.status === "waiting_user" && !systemBrowser;
  const canComplete = !systemBrowser && canManuallyCompleteGeminiAuthSession(session);
  const succeeded = session?.status === "succeeded";
  const failed = session?.status === "failed";
  const title = targetFamily === "stitch-web" ? t("Google Stitch 账号导入", "Google Stitch account import")
    : targetFamily === "flow-web" ? t("Google Flow 账号导入", "Google Flow account import")
    : targetFamily === "flowmusic-web" ? t("FlowMusic 账号导入", "FlowMusic account import")
    : targetFamily === "aistudio-web" ? t("AI Studio 账号导入", "AI Studio account import")
    : t("Gemini 手动添加", "Gemini manual add");
  const progress = canComplete ? t("正在导入…", "Importing…")
    : importMethod === "json" ? t("正在解析网页会话 JSON。", "Parsing web session JSON.")
    : systemBrowser ? t("正在打开普通 Chrome/Edge 录入窗口。", "Opening a regular Chrome/Edge sign-in window.")
    : t("正在启动网页登录助手。", "Starting the web sign-in helper.");
  return (
    <Dialog open className="nt-gemini-manual-dialog u-modal--420" title={title}
      closeLabel={t("关闭", "Close")} onOpenChange={(open) => {
        if (!open) closeGeminiManualAddDialog();
      }}>
      <div className="u-modal-head-right">
        <Badge tone={succeeded ? "success" : failed ? "danger" : "info"}>
          {succeeded ? t("已检测", "Detected") : failed ? t("导入失败", "Failed")
            : busy || session?.status === "pending" ? t("处理中", "Working") : t("等待登录", "Waiting")}
        </Badge>
      </div>
      <div className="nt-gemini-manual-context">
        <code className="nt-gemini-manual-pool" title={providerId}>{providerId}</code>
        <Notice role="status" aria-live="polite" aria-atomic="true" tone={failed ? "danger" : "info"}>
          {busy ? progress : webWaiting ? <ValidationPrompt key={session.id} t={t} />
            : session?.message ?? t("等待网页登录认证结果。", "Waiting for web sign-in results.")}
        </Notice>
      </div>
      {/* Session success precedes the separate, grant-dependent save. */}
      {succeeded && <Notice tone="success" role="note">
        {t("已检测到凭据，保存结果以通知为准。", "Credentials detected. Check the save notification.")}
      </Notice>}
      {canComplete && <div className="u-modal-footer u-modal-footer--end">
        <Button compact variant="primary" loading={busy} disabled={busy}
          aria-label={busy ? progress : undefined}
          onClick={() => { void requestGeminiManualAddCompletion(); }}>
          {t("已完成登录，继续导入", "I finished login, continue import")}
        </Button>
      </div>}
    </Dialog>
  );
}
