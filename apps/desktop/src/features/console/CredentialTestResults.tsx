import { Disclosure, EmptyState, Notice } from "@neuro/ui";
import type { ConsoleCredentialProbeResult, ConsoleProviderProbeResponse } from "../../api/contracts";
import type { TranslateFn } from "./accountsLedgerTypes";
import type { TestSelectionAccount } from "./credentialTestSelection";
import { testScopeKey } from "./credentialTestPolicyDocument";
import { testCapabilityLevels as LEVELS } from "./credentialTestSummary";
import { ModelHealthRecoveryNotice } from "./ModelHealthRecoveryNotice";

// Matrix summaries only contain counts. Surface each distinct failure once
// without expanding Answers, and never interpret text from successful replies.
function StudioTestIssues({ result, t }: { result: ConsoleCredentialProbeResult; t: TranslateFn }) {
  const issues = new Set<string>();
  for (const item of result.assessment?.cases ?? [result]) {
    if (item.status !== "failed" || !item.message.includes("AI Studio Web")) continue;
    const code = item.message.match(/\((aistudio_http_[a-z_]+)\)$/)?.[1];
    if (code) issues.add(code);
  }
  return <>{[...issues].map((code) => {
    const label = studioIssueLabel(code, t);
    return label ? <Notice key={code} tone="danger">{label}（{code}）</Notice> : null;
  })}</>;
}

function studioIssueLabel(code: string, t: TranslateFn) {
  switch (code) {
    case "aistudio_http_waa_helper_missing":
      return t("Gateway 找不到内置的 AI Studio Web 组件 aistudio-proof.exe。请检查是否使用了包含 AI Studio Web 的完整 Gateway 包。请求未发往 Google，无需重新登录。", "Gateway could not find the built-in AI Studio Web component aistudio-proof.exe. Check that the complete Gateway package includes AI Studio Web. No request reached Google; no new sign-in is needed.");
    case "aistudio_http_waa_api_key_missing":
    case "aistudio_http_waa_api_key_invalid":
      return t("AI Studio Web 的部署授权缺失或格式无效。请联系部署方检查授权，无需重新导入账号。", "AI Studio Web deployment authorization is missing or malformed. Contact the operator; no account reimport is needed.");
    case "aistudio_http_worker_failed":
    case "aistudio_http_worker_output_invalid":
      return t("AI Studio Web 工作进程异常，请检查 Gateway 运行组件和 Node.js。", "AI Studio Web worker failed. Check the Gateway runtime and Node.js.");
    case "aistudio_http_login_required":
      return t("Google 要求重新登录。请重新登录 AI Studio Web 并导入该账号。", "Google requires a new sign-in. Sign in to AI Studio Web and reimport this account.");
    case "aistudio_http_cookie_import_required":
    case "aistudio_http_cookie_material_invalid":
    case "aistudio_http_signing_cookie_missing":
      return t("AI Studio Web 登录资料缺失或无效，请重新导入该账号。", "AI Studio Web session data is missing or invalid. Reimport this account.");
    case "aistudio_http_state_unavailable":
      return t("无法读取 AI Studio Web 的登录资料，请检查 Gateway 数据目录。", "AI Studio Web session data could not be read. Check the Gateway data directory.");
    case "aistudio_http_permission_denied":
      return t("AI Studio Web 拒绝了请求，请检查账号权限。", "AI Studio Web denied the request. Check account permissions.");
    case "aistudio_http_model_unavailable":
      return t("当前 AI Studio Web 账号无法使用所选模型。", "The selected model is unavailable for this AI Studio Web account.");
    case "aistudio_http_deadline_exceeded":
      return t("AI Studio Web 请求超时，未自动重试。", "AI Studio Web timed out. No automatic retry was made.");
  }
}

export function CredentialTestResults({ response, responses, accounts, busy, error, t, planId }: {
  response: ConsoleProviderProbeResponse | null; responses: ConsoleProviderProbeResponse[]; accounts: TestSelectionAccount[]; busy: boolean; error: string | null; t: TranslateFn;
  planId?: string | null;
}) {
  const names = new Map(accounts.map((account) => [account.key, account.name]));
  const entries = (responses.length ? responses : response ? [response] : []).flatMap((entry) => entry.result.results.map((result) => ({
    result, key: testScopeKey({ kind: "account", providerId: entry.result.providerId, id: result.credentialId })
  })));
  // Undefined permits the manager's already-filtered collection; null selects legacy results only.
  const results = [...new Map(entries.filter((entry) => names.has(entry.key)
    && (planId === undefined || (entry.result.assessment?.planId ?? null) === planId))
    .map((entry) => [JSON.stringify([entry.key, entry.result.assessment?.planId]), entry])).values()];
  return <section className="nt-test-results" aria-label={t("测试结果", "Test results")} aria-live="polite">
    <h3>{t("测试结果", "Test results")}</h3>
    {busy ? <Notice>{t("测试中…", "Testing…")}</Notice> : null}
    {error ? <Notice tone="danger">{error}</Notice> : null}
    {!results.length && !busy ? <EmptyState title={t("暂无结果", "No results")} /> : null}
    {results.length > 0 ? <div className="u-track-list">
      {results.map(({ result, key }) => <div className="nt-test-result u-track-item" key={JSON.stringify([key, result.assessment?.planId])}>
        <h4>{names.get(key)}</h4><small>{result.checkedAt} · {result.assessment?.mode === "automatic" ? t("自动", "Auto") : t("手动", "Manual")}</small>
        <StudioTestIssues result={result} t={t} />
        {result.status !== "passed" ? <p>{result.message}</p> : null}
        <ModelHealthRecoveryNotice outcome={result.healthRecovery} t={t} />
        {result.assessment ? <>
          {result.assessment.models.map((model) => {
            const level = LEVELS[model.capabilityLevel] ?? LEVELS.unrated;
            return <div className="nt-test-model-result" key={model.model}><strong>{model.model}</strong>
              <span>{model.callable ? t("可联通调用", "Callable") : t("未证明可调用", "Not proven callable")}</span>
              <span>{t(...level)} · {model.score == null ? "—" : `${model.score}%`} ({model.correctCount}/{model.gradedCount})</span>
            </div>;
          })}
          <Disclosure title={t("答案详情", "Answers")}>
            {result.assessment.cases.map((item) => <div className="nt-test-case-result" key={`${item.model}:${item.caseId}`}>
              <strong>{item.model} · {item.name}</strong>
              <p>{t("调用：", "Call: ")}{item.status} · {item.correct === null ? t("未评分", "Not graded") : item.correct ? t("答案正确", "Correct answer") : t("答案不符合标准", "Answer differs from expected")}</p>
              <p>{t("实际回复：", "Answer: ")}{item.answer ?? "—"}</p><p>{t("标准答案：", "Expected: ")}{item.expectedAnswer ?? "—"}</p>
              {item.status !== "passed" ? <p>{item.message}</p> : null}
              <ModelHealthRecoveryNotice outcome={item.healthRecovery} t={t} />
            </div>)}
          </Disclosure>
        </> : <p>{result.probePoint}</p>}
      </div>)}
    </div> : null}
  </section>;
}
