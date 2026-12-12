// Evaluated read-only after normal sign-in has ended, in the owned Gemini top-level page.
// Return fixed status tags only. Never return account names, URLs or page contents.
(() => {
  const url = new URL(location.href);
  const authUsers = url.searchParams.getAll("authuser");
  if (url.origin !== "https://gemini.google.com") return "outside_app";
  if (/^\/u\/(?!0\/)/.test(url.pathname) || authUsers.length > 1 ||
      authUsers.some(value => value !== "0")) return "wrong_account";
  if (!/^\/(?:u\/0\/)?app(?:\/|$)/.test(url.pathname)) return "outside_app";
  const index = globalThis.WIZ_global_data?.SessionIndex;
  if (index !== undefined && String(index) !== "0") return "wrong_account";
  const challenge = /verify (?:it['’]s you|to continue|you are human)|unusual traffic|选择所有符合描述的图片|为了您的账号安全.*请验证后登录/i;
  if (challenge.test(document.body?.innerText ?? "")) return "challenge";

  const visible = element => element.getClientRects().length > 0 &&
    !["hidden", "collapse"].includes(getComputedStyle(element).visibility) &&
    (element.checkVisibility?.({ opacityProperty: true }) ?? true);
  const widget = "google-account-switcher, [data-test-id='account-switcher-button']";
  const control = "a, button, [role='button'], [role='link'], [aria-haspopup], " + widget;
  const normalize = value => value.normalize("NFKC").replace(/[\s\u200b\u200e\u200f]+/g, "");
  const accountName = /^Google(?:Account|账号|帐号|账户|帐户|帳戶|帳號)/i;
  const loginName = /^(?:signin(?:to(?:your)?googleaccount)?|(?:登录|登入)(?:google(?:账号|帐号|账户|帐户|帳戶|帳號))?)$/i;
  const accountArea = "header, [role='banner'], #gb, top-bar-actions, " + widget;
  function parseUrl(value) {
    try { return new URL(value); } catch { return null; }
  }
  function isProfileMenu(button) {
    // A profile image in a prompt, result or conversation is not an account control.
    if (!button.closest(accountArea) && !button.getRootNode().host?.closest(accountArea)) return false;
    const image = button.querySelector("img");
    if (!image || !visible(image)) return false;
    const src = parseUrl(image.currentSrc || image.src);
    return src?.protocol === "https:" && !src.port && /^lh\d+\.googleusercontent\.com$/.test(src.hostname) &&
      /^\/(?:a-?|(?:u\/0\/)?ogw)\/[^/]+/.test(src.pathname) && !src.pathname.includes("default-user");
  }

  // Account menus and editors may live in open web components. Bound discovery and
  // stay in this document; never follow a frame, load a URL or click a control.
  const roots = [document];
  let remaining = 6000;
  let account = false, composer = false;
  for (const root of roots) {
    const walker = document.createTreeWalker(root, 1);
    while (remaining > 0 && roots.length < 24 && walker.nextNode()) {
      remaining--;
      if (walker.currentNode.shadowRoot) roots.push(walker.currentNode.shadowRoot);
    }
    for (const button of root.querySelectorAll(control)) {
      const name = normalize(button.getAttribute("aria-label") || button.getAttribute("title") || "");
      const link = button.tagName === "A" && button.href ? parseUrl(button.href) : null;
      const action = link?.origin === "https://accounts.google.com" ? link.pathname : "";
      if (loginName.test(name || normalize(button.textContent || "")) ||
          /^\/(?:ServiceLogin|v3\/signin)(?:\/|$)/i.test(action)) {
        if (visible(button)) return "sign_in";
      } else if (!account && (accountName.test(name) || action === "/SignOutOptions" ||
          isProfileMenu(button)) && visible(button)) {
        account = true;
      }
    }
    const editors = "textarea, [role='textbox'], rich-textarea, [contenteditable='true'], [contenteditable='plaintext-only']";
    if (!composer) composer = Array.from(root.querySelectorAll(editors)).some(visible);
  }
  if (!account && !composer) return "loading";
  if (!account) return "account_missing";
  return composer ? "ready" : "composer_missing";
})()
