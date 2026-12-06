import { Checkbox, Notice } from "@neuro/ui";
import { useRef, useState } from "react";
import type { CredentialTestCase, CredentialTestPolicy } from "../../api/contracts";
import type { TranslateFn } from "./accountsLedgerTypes";
import { appendIqCases, iqExtraCases } from "./credentialIqBank";
import { defaultTestPolicy } from "./credentialTestPolicyDocument";

const IQ_PRESET_IDS = new Set([
  "arithmetic",
  "reasoning",
  ...iqExtraCases.map((item) => item.id),
]);

export function toggleOrLoadIqBank(policy: CredentialTestPolicy): CredentialTestCase[] {
  const existingIds = new Set(policy.cases.map((item) => item.id));
  const coreExtras = defaultTestPolicy().cases.filter(
    (item) => (item.id === "arithmetic" || item.id === "reasoning") && !existingIds.has(item.id),
  );
  const merged = appendIqCases([
    ...policy.cases,
    ...coreExtras.slice(0, Math.max(0, 16 - policy.cases.length)).map((item) => ({ ...item })),
  ]);
  const iqItems = merged.filter((item) => IQ_PRESET_IDS.has(item.id));
  const allIqEnabled = iqItems.length > 0 && iqItems.every((item) => item.enabled);
  if (allIqEnabled) {
    const disabled = merged.map((item) =>
      IQ_PRESET_IDS.has(item.id) ? { ...item, enabled: false } : item,
    );
    if (!disabled.some((item) => item.enabled) && disabled.length > 0) {
      disabled[0] = { ...disabled[0], enabled: true };
    }
    return disabled;
  }
  const maxEnabled =
    policy.modelSelection === "selected" && policy.models.length > 0
      ? Math.max(1, Math.floor(128 / policy.models.length))
      : 16;
  let enabledSoFar = merged.filter((item) => item.enabled && !IQ_PRESET_IDS.has(item.id)).length;
  return merged.map((item) => {
    if (!IQ_PRESET_IDS.has(item.id)) return item;
    if (enabledSoFar < maxEnabled) {
      enabledSoFar += 1;
      return { ...item, enabled: true };
    }
    return { ...item, enabled: false };
  });
}

type Props = {
  policy: CredentialTestPolicy;
  locked: boolean;
  t: TranslateFn;
  onChange(policy: CredentialTestPolicy): void;
};

/** V2 L1–L3 test case track with [+ IQ题库], [+ 用例] and inline Prompt/Expected/Level editor. */
export function CredentialTestV2Cases({ policy, locked, t, onChange }: Props) {
  const [editingId, setEditingId] = useState<string | null>(null);
  const [addingCase, setAddingCase] = useState(false);
  const [prompt, setPrompt] = useState("");
  const [expected, setExpected] = useState("");
  const [difficulty, setDifficulty] = useState(1);
  const [temporaryError, setTemporaryError] = useState<string | null>(null);
  const newPromptRef = useRef<HTMLTextAreaElement | null>(null);

  const enabledCount = policy.cases.filter((item) => item.enabled).length;

  const updateCase = (id: string, patch: Partial<CredentialTestCase>) => {
    onChange({
      ...policy,
      cases: policy.cases.map((entry) => (entry.id === id ? { ...entry, ...patch } : entry)),
    });
  };

  const commitNewCase = () => {
    if (!prompt.trim() || policy.cases.length >= 16) return;
    if (
      new TextEncoder().encode(prompt).length > 8192 ||
      new TextEncoder().encode(expected).length > 4096
    ) {
      setTemporaryError(
        t(
          "提示词或标准答案超过字节限制。",
          "Prompt or expected answer exceeds the byte limit.",
        ),
      );
      return;
    }
    onChange({
      ...policy,
      cases: [
        ...policy.cases,
        {
          id: `temporary-${crypto.randomUUID()}`,
          name: prompt.trim().slice(0, 32),
          prompt,
          expectedAnswer: expected.trim() || null,
          difficulty,
          enabled: true,
        },
      ],
    });
    setPrompt("");
    setExpected("");
    setTemporaryError(null);
    setAddingCase(false);
  };

  return (
    <div className="nt-v2-test-track">
      <div className="nt-v2-test-track__head">
        <span className="nt-v2-test-track__title">
          {t("测试集", "Test set")}{" "}
          <span className="nt-mono">
            {enabledCount}/{policy.cases.length}
          </span>
        </span>
        <div className="nt-v2-test-track__actions">
          <button
            type="button"
            className="nt-v2-mini-btn nt-v2-mini-btn--ok"
            aria-label={t("补充 IQ 题库", "Add IQ questions")}
            disabled={locked}
            onClick={() => onChange({ ...policy, cases: toggleOrLoadIqBank(policy) })}
          >
            {t("+ IQ题库", "+ IQ bank")}
          </button>
          <button
            type="button"
            className="nt-v2-mini-btn"
            disabled={locked || policy.cases.length >= 16}
            onClick={() => {
              const nextOpen = !addingCase;
              setAddingCase(nextOpen);
              if (nextOpen) {
                setTimeout(() => newPromptRef.current?.focus(), 0);
              }
            }}
          >
            {t("+ 用例", "+ Case")}
          </button>
          <button
            type="button"
            className="nt-v2-mini-btn nt-v2-mini-btn--ghost"
            aria-label={t("全选测试集", "Select all cases")}
            disabled={locked}
            onClick={() =>
              onChange({
                ...policy,
                cases: policy.cases.map((item) => ({ ...item, enabled: true })),
              })
            }
          >
            {t("全选", "All")}
          </button>
          <button
            type="button"
            className="nt-v2-mini-btn nt-v2-mini-btn--ghost"
            aria-label={t("清空测试集", "Clear cases")}
            disabled={locked}
            onClick={() =>
              onChange({
                ...policy,
                cases: policy.cases.map((item) => ({ ...item, enabled: false })),
              })
            }
          >
            {t("清空", "Clear")}
          </button>
        </div>
      </div>

      <div className="nt-v2-case-list">
        {policy.cases.map((item) => {
          const isEditing = editingId === item.id;
          return (
            <div key={item.id} className="nt-v2-case-item">
              <div className="nt-v2-case-row">
                <div className="nt-v2-case-row__left">
                  <Checkbox
                    label={item.name}
                    checked={item.enabled}
                    disabled={locked}
                    onChange={(event) => updateCase(item.id, { enabled: event.target.checked })}
                  />
                  <span className="nt-v2-case-pill">
                    L{item.difficulty} · {item.expectedAnswer ? t("评分", "Scored") : t("连通", "Conn")}
                  </span>
                </div>
                <div className="nt-v2-case-row__right">
                  <button
                    type="button"
                    className="nt-v2-case-link"
                    disabled={locked}
                    onClick={() => setEditingId(isEditing ? null : item.id)}
                  >
                    {isEditing ? t("收起", "Done") : t("编辑", "Edit")}
                  </button>
                  {item.id.startsWith("temporary-") ? (
                    <button
                      type="button"
                      className="nt-v2-case-link nt-v2-case-link--danger"
                      aria-label={t("移除临时用例", "Remove temporary case")}
                      disabled={locked}
                      onClick={() => {
                        onChange({
                          ...policy,
                          cases: policy.cases.filter((entry) => entry.id !== item.id),
                        });
                        if (editingId === item.id) setEditingId(null);
                      }}
                    >
                      ✕
                    </button>
                  ) : null}
                </div>
              </div>

              {isEditing ? (
                <div className="nt-v2-case-editor">
                  <textarea
                    className="nt-v2-case-input"
                    rows={1}
                    aria-label={`Prompt · ${item.name}`}
                    maxLength={8192}
                    disabled={locked}
                    placeholder={t("测试提示词 Prompt…", "Test prompt…")}
                    value={item.prompt}
                    onChange={(event) => updateCase(item.id, { prompt: event.target.value })}
                  />
                  <div className="nt-v2-case-editor__row">
                    <input
                      className="nt-v2-case-input"
                      aria-label={`${t("标准答案", "Expected")} · ${item.name}`}
                      maxLength={4096}
                      disabled={locked}
                      placeholder={t("标准答案（留空仅测连通）", "Expected answer")}
                      value={item.expectedAnswer ?? ""}
                      onChange={(event) =>
                        updateCase(item.id, {
                          expectedAnswer: event.target.value.trim() ? event.target.value : null,
                        })
                      }
                    />
                    <select
                      className="nt-v2-case-select"
                      aria-label={`${t("难度", "Difficulty")} · ${item.name}`}
                      disabled={locked}
                      value={item.difficulty}
                      onChange={(event) =>
                        updateCase(item.id, { difficulty: Number(event.target.value) })
                      }
                    >
                      <option value={1}>L1</option>
                      <option value={2}>L2</option>
                      <option value={3}>L3</option>
                    </select>
                  </div>
                </div>
              ) : null}
            </div>
          );
        })}

        {addingCase ? (
          <div className="nt-v2-case-editor">
            <textarea
              ref={newPromptRef}
              className="nt-v2-case-input"
              rows={1}
              aria-label={t("临时提示词", "Temporary prompt")}
              placeholder={t("测试提示词 Prompt…", "Test prompt…")}
              value={prompt}
              disabled={locked}
              onChange={(event) => setPrompt(event.target.value)}
            />
            <div className="nt-v2-case-editor__add-row">
              <input
                className="nt-v2-case-input"
                aria-label={t("标准答案（可选）", "Expected answer (optional)")}
                placeholder={t("标准答案", "Expected answer")}
                value={expected}
                disabled={locked}
                onChange={(event) => setExpected(event.target.value)}
              />
              <select
                className="nt-v2-case-select"
                aria-label={t("用例难度", "Difficulty")}
                value={difficulty}
                disabled={locked}
                onChange={(event) => setDifficulty(Number(event.target.value))}
              >
                <option value={1}>L1</option>
                <option value={2}>L2</option>
                <option value={3}>L3</option>
              </select>
              <button
                type="button"
                className="nt-v2-mini-btn nt-v2-mini-btn--ok"
                disabled={locked || !prompt.trim() || policy.cases.length >= 16}
                onClick={commitNewCase}
              >
                {t("加入测试集", "Add to test set")}
              </button>
            </div>
            {temporaryError ? <Notice tone="danger">{temporaryError}</Notice> : null}
          </div>
        ) : null}
      </div>
    </div>
  );
}
