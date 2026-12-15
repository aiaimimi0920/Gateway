import { defineDeclarativeProvider } from "./declarativeProviderSpec";
import { isRecord } from "./routeDocument";

export type WorkBuddyKind = "workbuddy-cn" | "workbuddy-global";
export function isWorkBuddy(kind: unknown): kind is WorkBuddyKind {
  return kind === "workbuddy-cn" || kind === "workbuddy-global";
}

function product(id: WorkBuddyKind, host: string, labelZh: string, labelEn: string) {
  const bundle = defineDeclarativeProvider({
    id, preset: id, vendorKey: "tencent", vendorName: "Tencent WorkBuddy",
    defaultBaseUrl: `https://${host}/v2`,
    descriptionZh: "先保存服务商，再通过 WorkBuddy 网页登录个人账号，自动读取模型目录。支持文本和函数工具。",
    descriptionEn: "Save the provider, then sign in to your personal WorkBuddy account in the browser to load its models. Text and functions only.",
  });
  return { ...bundle, template: { ...bundle.template, labelZh, labelEn }, source: `https://${host}/v3/config` };
}
export const workbuddy = {
  "workbuddy-cn": product("workbuddy-cn", "www.workbuddy.cn", "WorkBuddy · 国内版", "WorkBuddy · China"),
  "workbuddy-global": product("workbuddy-global", "www.workbuddy.ai", "WorkBuddy · 国际版", "WorkBuddy · Global"),
};

// Normalize locally before either catalog lookup or secret patch creation. An exported
// refresh token, email, profile or other extra material never leaves the dialog.
export function workBuddySession(kind: WorkBuddyKind, raw: string): string | null {
  if (raw.length > 65536) return null;
  let value: unknown;
  try { value = JSON.parse(raw); } catch { return null; }
  if (!isRecord(value)) return null;
  const nested = "auth" in value || "account" in value;
  const auth = nested ? value.auth : value;
  const account = nested ? value.account : value;
  if (!isRecord(auth) || !isRecord(account) || account.enterpriseId) return null;
  const uid = account.uid;
  const accessToken = auth.accessToken ?? auth.access_token;
  if (typeof uid !== "string" || !/^[!-~]{1,256}$/.test(uid)
    || typeof accessToken !== "string" || !/^[!-~]+$/.test(accessToken)) return null;
  const realm = kind === "workbuddy-cn" ? "cn" : "global";
  const domain = new URL(workbuddy[kind].source).hostname;
  if (auth.realm && auth.realm !== realm || auth.domain && auth.domain !== domain
    || (!auth.realm && !auth.domain)) return null;
  const secret = JSON.stringify({ realm, uid, accessToken });
  return secret.length <= 16384 ? secret : null;
}
