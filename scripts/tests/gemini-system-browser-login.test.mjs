import { readFileSync } from "node:fs";
import { runInNewContext } from "node:vm";
import assert from "node:assert/strict";
import test from "node:test";

const source = readFileSync(new URL("../../src/console/manual_browser_cdp/gemini_login_check.js", import.meta.url), "utf8");
function check({ url = "https://gemini.google.com/app", account = true, input = true,
  login = false, challenge = "", index = "0", hidden = false, visibility = "visible" } = {}) {
  const control = name => ({
    tagName: "BUTTON",
    getAttribute: key => key === "aria-label" ? name : null,
    getClientRects: () => hidden ? [] : [{}],
  });
  const buttons = [];
  if (account) buttons.push(control("Google Account: private fixture text"));
  if (login) buttons.push(control("Sign in"));
  return runInNewContext(source, {
    URL, location: { href: url }, WIZ_global_data: { SessionIndex: index },
    getComputedStyle: () => ({ visibility }),
    document: {
      body: { innerText: challenge },
      createTreeWalker: () => ({ nextNode: () => null }),
      querySelectorAll: selector => selector.includes("textarea")
        ? (input ? [control("prompt")] : []) : buttons,
    },
  });
}
test("post-login default-account page requires visible account control and input", () => {
  assert.equal(check(), "ready");
  for (const options of [{account:false}, {input:false}, {login:true}, {hidden:true},
    {challenge:"Verify it's you"}, {index:"1"}, {visibility:"hidden"},
    {url:"https://gemini.google.com/app?authuser=0&authuser=1"},
    {url:"https://gemini.google.com/u/1/app"}, {url:"https://gemini.google.com/app?authuser=1"},
    {url:"https://accounts.google.com/"}, {url:"https://gemini.google.com/about"}]) {
    assert.notEqual(check(options), "ready");
  }
  assert.equal(check({url:"https://gemini.google.com/u/0/app"}), "ready");
});
test("the page probe returns only fixed reasons and distinguishes incomplete UI from sign-out", () => {
  assert.equal(check({ account: false }), "account_missing");
  assert.equal(check({ input: false }), "composer_missing");
  assert.equal(check({ hidden: true }), "loading");
  assert.equal(check({ login: true }), "sign_in");
  assert.equal(check({ index: "1" }), "wrong_account");
  assert.equal(check({ challenge: "Verify it’s you: private fixture text" }), "challenge");
  assert.equal(check({ url: "https://gemini.google.com.evil.invalid/app" }), "outside_app");
});
