import { EmptyState } from "@neuro/ui";
import type { ConsoleCredentialProbeResult } from "../../api/contracts";
import type { TranslateFn } from "./accountsLedgerTypes";
import { testIqRows } from "./credentialIqSummary";
import "./CredentialTestV2.css";

export function CredentialTestModelSummary({
  results,
  t,
}: {
  results: ConsoleCredentialProbeResult[];
  t: TranslateFn;
}) {
  const rows = testIqRows(results);
  const number = (value: number | null) =>
    value === null
      ? "—"
      : new Intl.NumberFormat(undefined, { maximumFractionDigits: 4 }).format(value);
  const duration = (ms: number | null) =>
    ms === null ? "—" : ms < 1000 ? `${ms} ms` : `${number(ms / 1000)} s`;
  const noteText = t(
    "IQ 为选定题集的难度加权测试指数（0–100），不是人类 IQ；额度为供应商账户前后观测差额，不是请求级账单，观测比值仅供参考。",
    "IQ is a difficulty-weighted test index (0–100), not human IQ; quota is the provider account's observed delta, not request-level billing.",
  );

  return (
    <section className="nt-iq-board" aria-label={t("模型 IQ 看板", "Model IQ dashboard")}>
      <span className="nt-visually-hidden">{noteText}</span>
      {!rows.length ? (
        <EmptyState title={t("暂无模型测试结果", "No model test results")} />
      ) : (
        <div className="nt-ep-surface">
          <table className="nt-ep-table nt-cp-table">
            <colgroup>
              <col style={{ width: "34%" }} />
              <col style={{ width: "16%" }} />
              <col style={{ width: "14%" }} />
              <col style={{ width: "16%" }} />
              <col style={{ width: "20%" }} />
            </colgroup>
            <thead>
              <tr>
                <th>{t("模型 / 账号", "Model / Account")}</th>
                <th>{t("测试 IQ", "Test IQ")}</th>
                <th>{t("答对题", "Correct")}</th>
                <th>{t("耗时", "Time")}</th>
                <th>
                  <span title={noteText} style={{ cursor: "help" }}>
                    <span>{t("IQ / 额度", "IQ / quota")}</span>{" "}
                    <span aria-hidden="true">ⓘ</span>
                  </span>
                </th>
              </tr>
            </thead>
            <tbody>
              {rows.map((row) => (
                <tr key={row.key} aria-label={`${row.model} · ${row.account}`}>
                  <td>
                    <h3
                      style={{
                        margin: 0,
                        fontSize: 12,
                        fontWeight: 600,
                        fontFamily: "var(--nt-font-mono)",
                      }}
                    >
                      {row.model}
                    </h3>
                    <div className="n-muted" style={{ fontSize: 11, fontFamily: "var(--nt-font-mono)" }}>
                      {row.provider ? `${row.provider} / ${row.account}` : row.account}
                    </div>
                  </td>
                  <td className="nt-cp-num-cell">
                    <strong className={row.iq !== null ? "nt-iq-ok" : undefined}>
                      {number(row.iq)}
                    </strong>
                  </td>
                  <td className="nt-cp-num-cell">
                    {row.correct} / {row.scored}
                  </td>
                  <td className="nt-cp-num-cell">{duration(row.elapsedMs)}</td>
                  <td>
                    <div className="nt-iq-cell-meta">
                      <span className={row.iqPerQuota !== null ? "nt-iq-ok" : "nt-cp-num-cell"}>
                        {number(row.iqPerQuota)}
                      </span>
                      <details className="nt-iq-row-details">
                        <summary title={t("测量明细", "Measurement details")}>
                          {t("明细", "Details")}
                        </summary>
                        <p>
                          <span>{t("额度消耗（账户观测）", "Quota consumed (account observation)")}</span>:{" "}
                          {number(row.observed)} {row.quota?.unit ?? ""}
                        </p>
                        <p>
                          <span>{t("额度 / IQ · 越低越好", "Quota / IQ · lower is better")}</span>:{" "}
                          {number(row.quotaPerIq)}
                        </p>
                        <p>
                          {t("计划：", "Plan: ")}
                          {row.plan} · {row.attempted}/{row.total} {t("题已执行", "attempted")}
                        </p>
                        <p className="nt-iq-fingerprint">
                          {t("题集：", "Test set: ")}
                          {row.testSetId ?? "—"}
                        </p>
                        <p>
                          {t("额度前 / 后：", "Quota before / after: ")}
                          {number(row.quota?.before ?? null)} / {number(row.quota?.after ?? null)}{" "}
                          {row.quota?.unit}
                        </p>
                        <p>
                          {t("来源：", "Source: ")}
                          {row.quota?.source ?? "—"}
                        </p>
                        <time>{row.latest}</time>
                      </details>
                    </div>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
    </section>
  );
}
