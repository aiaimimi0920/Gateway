import { Badge, Button, Dialog, Notice, Stack, Toolbar } from "@neuro/ui";
import { canManuallyCompleteGeminiAuthSession } from "./geminiCredentialDraft";
import type { useGeminiManualAddSession } from "./useGeminiManualAddSession";

type ManualAddSession = ReturnType<typeof useGeminiManualAddSession>;
type GeminiManualAddDialogProps = {
  geminiManualAddDialogState: ManualAddSession["geminiManualAddDialogState"];
  closeGeminiManualAddDialog: ManualAddSession["closeGeminiManualAddDialog"];
  requestGeminiManualAddCompletion: ManualAddSession["requestGeminiManualAddCompletion"];
  t: (zh: string, en: string) => string;
};

export function GeminiManualAddDialog({
  geminiManualAddDialogState,
  closeGeminiManualAddDialog,
  requestGeminiManualAddCompletion,
  t,
}: GeminiManualAddDialogProps) {
  if (!geminiManualAddDialogState) {
    return null;
  }
  const aistudio = geminiManualAddDialogState.targetFamily === "aistudio-web";
  const flowmusic = geminiManualAddDialogState.targetFamily === "flowmusic-web";
  const flow = geminiManualAddDialogState.targetFamily === "flow-web";
  const stitch = geminiManualAddDialogState.targetFamily === "stitch-web";
  const systemBrowser = geminiManualAddDialogState.importMethod === "system_browser"
    || geminiManualAddDialogState.session?.browserMode === "system";
  const webWaiting = geminiManualAddDialogState.targetFamily === "gemini-web"
    && geminiManualAddDialogState.session?.status === "waiting_user" && !systemBrowser;
  return (
    <Dialog open closeLabel={t("关闭", "Close")} onOpenChange={(open) => {
      if (!open) closeGeminiManualAddDialog();
    }} title={stitch ? t("Google Stitch 账号导入", "Google Stitch account import") : flow ? t("Google Flow 账号导入", "Google Flow account import") : flowmusic ? t("FlowMusic 账号导入", "FlowMusic account import") : aistudio ? t("AI Studio 账号导入", "AI Studio account import") : t("Gemini 手动添加", "Gemini manual add")}>
      {/* Closing remains available while the application owns a pending import. */}
      <Stack>
        <strong>{geminiManualAddDialogState.providerId}</strong>
        <Notice aria-live="polite" aria-atomic="true">
          {geminiManualAddDialogState.busy
            ? geminiManualAddDialogState.importMethod === "json"
              ? t("正在解析网页会话 JSON。", "Parsing web session JSON.")
              : systemBrowser ? t("正在打开普通 Chrome/Edge 录入窗口。", "Opening a regular Chrome/Edge sign-in window.")
              : t("正在启动网页登录助手。", "Starting the web sign-in helper.")
            : webWaiting
              ? t("请在专用浏览器窗口完成登录，原样发送「法国的首都在哪里」（不含引号或标点），然后保持窗口打开，等待导入结果。",
                "Sign in in the dedicated browser window. Send exactly 法国的首都在哪里 (no quotes or punctuation), then keep the window open until the import finishes.")
              : geminiManualAddDialogState.session?.message ??
              t("等待网页登录认证结果。", "Waiting for web sign-in results.")}
        </Notice>
        {geminiManualAddDialogState.session ? (
          <Toolbar>
            <Badge>
              {t("状态", "Status")} {geminiManualAddDialogState.session.status}
            </Badge>
            <Badge>
              {t("目标族", "Target family")} {geminiManualAddDialogState.session.targetFamily}
            </Badge>
          </Toolbar>
        ) : null}
        {geminiManualAddDialogState.session?.status === "succeeded" ? (
          <Notice tone="success" role="note">
            {t(
              "账号材料检测完成。导入结果会按当前授权自动保存；请以界面的保存结果为准，若授权失效或保存失败，请处理提示。",
              "Account material detection is complete. Import results are saved under the current authorization; check the save result and resolve any access or save error shown.",
            )}
          </Notice>
        ) : null}
        {!systemBrowser && canManuallyCompleteGeminiAuthSession(geminiManualAddDialogState.session) ? (
          <Stack>
            <p className="n-muted">
              {t(
                "如果你已经在弹出的浏览器里完成 Gemini 登录，但仍然没有自动导入，请点击下面的按钮继续导入。",
                "If you already completed Gemini login in the opened browser window but the import did not finish automatically, click the button below to continue the import.",
              )}
            </p>
            <Button
              variant="primary"
              wrap
              loading={geminiManualAddDialogState.busy}
              aria-label={geminiManualAddDialogState.busy ? t("正在导入…", "Importing…") : undefined}
              disabled={geminiManualAddDialogState.busy}
              onClick={() => {
                void requestGeminiManualAddCompletion();
              }}
            >
              {t("已完成登录，继续导入", "I finished login, continue import")}
            </Button>
          </Stack>
        ) : null}
      </Stack>
    </Dialog>
  );
}
