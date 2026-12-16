import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import type { ConsoleProviderProbeResponse } from "../../api/contracts";
import { CredentialTestResults } from "./CredentialTestResults";
import { testScopeKey } from "./credentialTestPolicyDocument";

function showResult(code: string, status: "failed" | "passed" = "failed") {
  const providerId = "studio-custom";
  const model = "gemini-3.5-flash-lite";
  const message = `Model call failed. Model: ${model}. AI Studio Web request failed. (${code})`;
  const checkedAt = "2026-12-12T06:00:00Z";
  const response = { result: {
    providerId, checkedAt, status, message: "round", totalCount: 1, passedCount: Number(status === "passed"),
    failedCount: Number(status === "failed"), unsupportedCount: 0,
    results: [{
      credentialId: "selected", providerId, status, checkedAt, probePoint: "matrix", message: "summary",
      assessment: {
        policySource: "account:temporary", mode: "manual",
        models: [{ model, callable: status === "passed", completedCount: 2, gradedCount: 0,
          correctCount: 0, score: null, capabilityLevel: "unrated" }],
        cases: ["a", "b"].map((caseId) => ({
          caseId, model, name: caseId, difficulty: 1, status, message,
          expectedAnswer: null, answer: null, correct: null,
        })),
      },
    }],
  } } satisfies ConsoleProviderProbeResponse;
  render(<CredentialTestResults response={response} responses={[]} accounts={[{
    key: testScopeKey({ kind: "account", providerId, id: "selected" }),
    providerId, id: "selected", name: "Selected", models: [model], enabled: true,
  }]} busy={false} error={null} t={(zh) => zh} />);
}

describe("AI Studio Web test feedback", () => {
  it("keeps the result header, failure and model evidence on separate rows", () => {
    showResult("aistudio_http_login_required");
    const result = screen.getByRole("article");
    expect(result).not.toHaveClass("u-track-item");
    const head = result.querySelector(".nt-test-result__head");
    expect(head).toContainElement(screen.getByRole("heading", { name: "Selected" }));
    expect(head).toHaveTextContent("2026-12-12T06:00:00Z · 手动");
    expect(head?.querySelector(".nt-test-result__dot")).toHaveAttribute("data-status", "failed");
    expect(screen.getByText("summary").parentElement).toBe(result);
    const meta = screen.getByText("未证明可调用").closest(".nt-test-model-result__meta");
    expect(meta).toHaveTextContent("未评级 · — (0/0)");
    expect(meta?.parentElement?.parentElement).toBe(result);
  });

  it("shows a deployment problem once above collapsed answers without blaming sign-in", () => {
    showResult("aistudio_http_waa_helper_missing");
    expect(screen.getByText(/内置的 AI Studio Web 运行组件/)).toHaveTextContent("完整 Gateway 包");
    expect(screen.getByText(/请求未发往 Google/)).toHaveTextContent("aistudio_http_waa_helper_missing");
    expect(screen.queryByText(/Google 要求重新登录/)).not.toBeInTheDocument();
  });

  it.each(["aistudio_http_worker_failed", "aistudio_http_worker_output_invalid"])(
    "points to the native runtime for %s without assuming the request was never sent",
    (code) => {
      showResult(code);
      expect(screen.getByText(/Gateway 原生运行组件和子进程启动权限/)).toHaveTextContent(code);
      expect(screen.queryByText(/Node\.js|重新登录|请求未发往 Google/)).not.toBeInTheDocument();
    },
  );

  it("asks for login only on the explicit sign-in error", () => {
    showResult("aistudio_http_login_required");
    expect(screen.getByText(/Google 要求重新登录/)).toBeVisible();
    expect(screen.queryByText(/内置的 AI Studio Web 运行组件/)).not.toBeInTheDocument();
  });

  it("does not interpret a successful reply as an error", () => {
    showResult("aistudio_http_waa_helper_missing", "passed");
    expect(screen.queryByText(/内置的 AI Studio Web 运行组件/)).not.toBeInTheDocument();
  });
});
