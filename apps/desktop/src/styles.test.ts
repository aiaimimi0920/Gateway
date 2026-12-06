import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { describe, expect, it } from "vitest";

const sourceRoot = resolve(process.cwd(), "src");
const readStyles = (path: string) => readFileSync(resolve(sourceRoot, path), "utf8");

describe("Gateway Neuro theme contract", () => {
  it("maps application roles to the standard Provider palette without copying it", () => {
    const foundation = readStyles("styles/foundation.css");
    const providerAliases = foundation.match(/\.neuro-root\s*\{([^}]+)\}/)?.[1];
    expect(providerAliases).toBeDefined();
    for (const [application, standard] of [["color-background", "bg"], ["color-surface", "surface"], ["color-panel", "panel"], ["color-control", "control"], ["color-control-hover", "control-hover"], ["text", "text"], ["text-muted", "muted"], ["signal", "signal"], ["success", "success"], ["info", "info"], ["danger", "danger"], ["border", "line"], ["rail", "rail"], ["hover", "hover"], ["shadow-surface", "shadow"]]) {
      expect(providerAliases).toContain(`--nt-${application}: var(--n-${standard});`);
    }
    const rootFallback = foundation.match(/:root\s*\{([^}]+)\}/)?.[1];
    expect(rootFallback).toBeDefined();
    expect(rootFallback).not.toMatch(/var\(--n-/);
    expect(foundation).toContain("background: Canvas;");
  });

  it("loads base, responsive, theme and workspace overrides in cascade order", () => {
    const imports = Array.from(readStyles("styles.css").matchAll(/^@import\s+["']\.\/styles\/([^"']+)["'];/gm),
      (match) => match[1]);
    const ordered = [
      "foundation.css", "shell.css", "responsive-base.css", "theme-overrides.css",
      "responsive-overrides.css", "auth.css", "compact-shell.css",
      "unified-design-system.css", "unified-controls.css", "unified-modals.css",
    ];
    expect(imports.filter((path) => ordered.includes(path))).toEqual(ordered);
  });

  it("keeps the live announcement utility visually hidden without removing it from the accessibility tree", () => {
    const hidden = readStyles("styles/foundation.css").match(/\.nt-visually-hidden\s*\{([^}]+)\}/)?.[1];
    expect(hidden).toBeDefined();
    expect(hidden).toMatch(/position:\s*absolute;/);
    expect(hidden).toMatch(/clip-path:\s*inset\(50%\);/);
    expect(hidden).not.toMatch(/display:\s*none|visibility:\s*hidden/);
  });

  it("provides horizontal navigation and hides the desktop rail toggle on narrow screens", () => {
    const responsive = readStyles("styles/responsive-overrides.css");
    expect(responsive).toMatch(
      /@media \(max-width: 720px\)[\s\S]*\.nt-rail__nav\s*\{[^}]*display: flex;[^}]*overflow-x: auto;/,
    );
    expect(responsive).toMatch(
      /@media \(max-width: 720px\)[\s\S]*\.nt-console-rail-toggle\s*\{[^}]*display: none;/,
    );
  });

  it("keeps the active account card bounded and its actions shrinkable", () => {
    const cards = readStyles("styles/provider-account-library.css");
    const controls = readStyles("styles/account-workspace-controls.css");
    expect(cards).toMatch(/\.nt-provider-account-card\s*\{[^}]*\bwidth:\s*292px;/);
    expect(controls).toMatch(/\.nt-pool-card-actions > :is\(\.n-button, \.n-switch\)\s*\{[^}]*min-width: 0;/);
  });

  it("pairs provider settings on wide screens and stacks them on narrow screens", () => {
    const styles = readStyles("styles/provider-lifecycle.css");
    expect(styles).toMatch(/\.nt-pool-grid-3\s*\{[^}]*grid-template-columns: repeat\(3, minmax\(0, 1fr\)\);/);
    expect(styles).toMatch(/\.nt-pool-endpoints\s*\{[^}]*grid-template-columns: repeat\(2, minmax\(0, 1fr\)\);/);
    expect(styles).toMatch(/@media \(max-width: 520px\) \{\s*\.nt-pool-grid-3,\s*\.nt-pool-endpoints\s*\{[^}]*grid-template-columns: minmax\(0, 1fr\);/);
  });

  it("suppresses Edge/WebView2 duplicate password reveal icons and inner capsule focus split lines", () => {
    const unified = readStyles("styles/unified-design-system.css");
    expect(unified).toMatch(/(?:^|,\s*)input::-ms-reveal\b[^{}]*\{[^{}]*display:\s*none;/m);
    expect(readStyles("styles/auth.css")).toMatch(
      /\.neuro-root \.auth-secret-input > input:is\(:focus, :focus-visible\)\s*\{[^}]*outline:\s*none;/,
    );
  });
});
