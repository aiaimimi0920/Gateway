import { Checkbox, Input, Select, Switch, Textarea } from "@neuro/ui";
import { Trash2 } from "lucide-react";
import { useState } from "react";
import type { CredentialTestCase, CredentialTestPolicy } from "../../api/contracts";
import { toggleOrLoadIqBank } from "./CredentialTestV2Cases";
import { CatalogField, type CatalogFieldsProps } from "./ProviderCatalogFields";

export function ProviderCatalogTestFields({ t, workflow, update, locked }: CatalogFieldsProps) {
  const [editingId, setEditingId] = useState<string | null>(null);
  const policy = workflow.testPolicy;
  const change = (patch: Partial<CredentialTestPolicy>) =>
    update({ testPolicy: { ...policy, ...patch } });
  const editCase = (id: string, patch: Partial<CredentialTestCase>) =>
    change({
      cases: policy.cases.map((item) => (item.id === id ? { ...item, ...patch } : item)),
    });

  const enabledCount = policy.cases.filter((item) => item.enabled).length;

  return (
    <div className="nt-stack" style={{ gap: 6 }}>
      <div className="nt-catalog-grid-2">
        <CatalogField name={t("自动测试", "Auto test")}>
          <Switch
            aria-label={t("自动测试", "Automatic tests")}
            disabled={locked}
            checked={policy.automaticEnabled}
            onChange={(event) => change({ automaticEnabled: event.target.checked })}
          />
        </CatalogField>
        <CatalogField name={t("间隔", "Interval")} mono>
          <Input
            compact
            type="number"
            min={1}
            max={10080}
            aria-label={t("间隔（分钟）", "Interval (minutes)")}
            disabled={locked || !policy.automaticEnabled}
            value={policy.intervalMinutes}
            onChange={(event) => change({ intervalMinutes: Number(event.target.value) })}
          />
        </CatalogField>
      </div>

      <div className={policy.modelSelection === "selected" ? "nt-catalog-grid-2" : undefined}>
        <CatalogField name={t("测试模型", "Models")}>
          <Select
            compact
            aria-label={t("测试模型", "Test models")}
            disabled={locked}
            value={policy.modelSelection}
            onChange={(event) =>
              change({
                modelSelection: event.target.value as CredentialTestPolicy["modelSelection"],
              })
            }
          >
            <option value="all">{t("全部模型", "All models")}</option>
            <option value="selected">{t("指定模型", "Selected models")}</option>
          </Select>
        </CatalogField>
        {policy.modelSelection === "selected" ? (
          <CatalogField name={t("指定模型", "Selected model names")} mono>
            <Input
              compact
              aria-label={t("指定模型", "Selected model names")}
              disabled={locked}
              placeholder="gpt-5.4, claude-sonnet-4-6"
              value={policy.models.join(", ")}
              onChange={(event) =>
                change({
                  models: event.target.value.split(",").map((value) => value.trim()),
                })
              }
            />
          </CatalogField>
        ) : null}
      </div>

      <div className="nt-catalog-test-track">
        <div className="nt-catalog-test-head">
          <span>
            <strong>{t("测试集", "Test cases")}</strong>{" "}
            <span className="n-muted">
              {enabledCount}/{policy.cases.length}
            </span>
          </span>
          <div className="nt-catalog-test-actions">
            <button
              type="button"
              className="nt-catalog-mini-btn nt-catalog-mini-btn--accent"
              disabled={locked}
              onClick={() => change({ cases: toggleOrLoadIqBank(policy) })}
            >
              {t("+ IQ题库", "+ IQ Bank")}
            </button>
            <button
              type="button"
              className="nt-catalog-mini-btn"
              disabled={locked || policy.cases.length >= 16}
              onClick={() => {
                const id = `temporary-${crypto.randomUUID()}`;
                change({
                  cases: [
                    ...policy.cases,
                    {
                      id,
                      name: t("新用例", "New case"),
                      prompt: "Reply with only OK.",
                      expectedAnswer: "OK",
                      difficulty: 1,
                      enabled: true,
                    },
                  ],
                });
                setEditingId(id);
              }}
            >
              {t("+ 用例", "+ Case")}
            </button>
          </div>
        </div>

        <div className="nt-catalog-case-list">
          {policy.cases.map((item) => {
            const isEditing = editingId === item.id;
            return (
              <div key={item.id} className="nt-catalog-case-card">
                <div className="nt-catalog-case-row">
                  <div style={{ display: "flex", alignItems: "center", gap: 8, minWidth: 0 }}>
                    <Checkbox
                      aria-label={t(`选用 ${item.name}`, `Use ${item.name}`)}
                      disabled={locked}
                      checked={item.enabled}
                      onChange={(event) => editCase(item.id, { enabled: event.target.checked })}
                    />
                    <span className="nt-ep-truncate">{item.name}</span>
                    <span className="nt-cp-pill nt-cp-pill--muted">
                      L{item.difficulty} · {item.expectedAnswer ? t("评分", "Scored") : t("连通", "Conn")}
                    </span>
                  </div>
                  <div style={{ display: "flex", alignItems: "center", gap: 4 }}>
                    <button
                      type="button"
                      className="nt-mp-quiet-btn"
                      onClick={() => setEditingId(isEditing ? null : item.id)}
                    >
                      {isEditing ? t("收起", "Done") : t("编辑", "Edit")}
                    </button>
                    {policy.cases.length > 1 ? (
                      <button
                        type="button"
                        className="nt-ep-icon-btn nt-ep-icon-btn--danger"
                        style={{ width: 22, height: 22 }}
                        disabled={locked}
                        aria-label={t(`删除 ${item.name}`, `Delete ${item.name}`)}
                        onClick={() => {
                          change({ cases: policy.cases.filter((entry) => entry.id !== item.id) });
                          if (editingId === item.id) setEditingId(null);
                        }}
                      >
                        <Trash2 size={12} aria-hidden="true" />
                      </button>
                    ) : null}
                  </div>
                </div>

                {isEditing ? (
                  <div className="nt-catalog-case-editor">
                    <div className="nt-catalog-grid-2">
                      <CatalogField name={t("名称", "Name")}>
                        <Input
                          compact
                          aria-label={t("名称", "Name")}
                          value={item.name}
                          maxLength={256}
                          disabled={locked}
                          onChange={(event) => editCase(item.id, { name: event.target.value })}
                        />
                      </CatalogField>
                      <CatalogField name={t("难度", "Difficulty")}>
                        <Select
                          compact
                          aria-label={t("难度", "Difficulty")}
                          value={item.difficulty}
                          disabled={locked}
                          onChange={(event) =>
                            editCase(item.id, { difficulty: Number(event.target.value) })
                          }
                        >
                          {[1, 2, 3].map((value) => (
                            <option key={value} value={value}>
                              L{value}
                            </option>
                          ))}
                        </Select>
                      </CatalogField>
                    </div>
                    <Textarea
                      compact
                      rows={2}
                      aria-label={t("提示词", "Prompt")}
                      value={item.prompt}
                      maxLength={8192}
                      disabled={locked}
                      onChange={(event) => editCase(item.id, { prompt: event.target.value })}
                    />
                    <CatalogField name={t("标准答案", "Expected answer")}>
                      <Input
                        compact
                        aria-label={t("标准答案", "Expected answer")}
                        placeholder={t("选填", "Optional")}
                        value={item.expectedAnswer ?? ""}
                        maxLength={4096}
                        disabled={locked}
                        onChange={(event) =>
                          editCase(item.id, { expectedAnswer: event.target.value || null })
                        }
                      />
                    </CatalogField>
                  </div>
                ) : null}
              </div>
            );
          })}
        </div>
      </div>
    </div>
  );
}
