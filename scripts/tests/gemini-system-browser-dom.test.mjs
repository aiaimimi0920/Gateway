// Real layout and CSS selectors, but no real site traffic, account or browser profile.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { chromium } from "playwright-core";

const executablePath = process.env.GATEWAY_TEST_CHROMIUM;
const source = readFileSync(new URL("../../src/console/manual_browser_cdp/gemini_login_check.js", import.meta.url), "utf8");
const account = '<a aria-label="Google Account: fixture">avatar</a>';
const editor = '<div role="textbox">Ask</div>';
const avatar = '<img width="40" height="40" src="https://lh3.googleusercontent.com/a/fixture" alt="Profile photo">';
const menu = '<a href="https://accounts.google.com/SignOutOptions?hl=fr">Compte</a>';
const cases = [
  ["regular", account + editor, "ready"],
  ["localized role button", '<div role="button" aria-label="Google 账号：测试">头像</div>' + editor, "ready"],
  ["localized spacing", '<button aria-label="Google&nbsp;帳戶：測試">頭像</button>' + editor, "ready"],
  ["editable composer", account + '<div contenteditable="true">Ask</div>', "ready"],
  ["localized account link", menu + editor, "ready"],
  ["avatar menu in header", '<header><button>' + avatar + '</button></header>' + editor, "ready"],
  ["label on account widget", '<header><google-account-switcher aria-label="Google 帐号：测试">头像</google-account-switcher></header>' + editor, "ready"],
  ["open component", '<account-widget><template shadowrootmode="open">' + menu + '</template></account-widget>' + editor, "ready"],
  ["hidden login entry", account + editor + '<button hidden aria-label="Sign in">Sign in</button>', "ready"],
  ["only a prompt", editor, "account_missing"],
  ["profile image in a message", '<article><button>' + avatar + '</button></article>' + editor, "account_missing"],
  ["lookalike account link", '<a href="https://accounts.google.com.invalid/SignOutOptions">Account</a>' + editor, "account_missing"],
  ["hidden account", '<div style="display:none">' + account + '</div>' + editor, "account_missing"],
  ["no prompt", account, "composer_missing"],
  ["real login control", menu + editor + '<a href="https://accounts.google.com/ServiceLogin">Sign in</a>', "sign_in"],
  ["sign-in invitation is not a menu", '<button aria-label="Sign in to your Google Account">Sign in</button>' + editor, "sign_in"],
  ["text-only login control", menu + editor + '<button>登录</button>', "sign_in"],
  ["account help is not a menu", '<a title="About your Google Account">Help</a>' + editor, "account_missing"],
  ["challenge", menu + editor + '<p>Verify to continue</p>', "challenge"],
  ["wrong session index", menu + editor + '<script>window.WIZ_global_data={SessionIndex:"1"}</script>', "wrong_account"],
  ["secondary URL", menu + editor, "wrong_account", "/u/1/app"],
];

test("Gemini page admission through Chromium Runtime.evaluate on offline DOMs", {
  skip: !executablePath, timeout: 60000,
}, async t => {
  const browser = await chromium.launch({ executablePath, headless: true });
  try {
    const context = await browser.newContext({ offline: true, serviceWorkers: "block" });
    const page = await context.newPage();
    const cdp = await context.newCDPSession(page);
    let markup;
    await context.route("**/*", route => route.request().isNavigationRequest()
      ? route.fulfill({ contentType: "text/html; charset=utf-8", body: "<!doctype html><body>" + markup })
      : route.abort());
    for (const [label, html, expected, path = "/app"] of cases) {
      await t.test(label, async () => {
        markup = html;
        await page.goto("https://gemini.google.com" + path);
        const reply = await cdp.send("Runtime.evaluate", { expression: source, returnByValue: true });
        assert.equal(reply.exceptionDetails, undefined);
        assert.equal(reply.result.value, expected);
      });
    }
  } finally {
    await browser.close();
  }
});
