import { Checkbox, Input, Select, Switch, Textarea } from "@neuro/ui";
import { Trash2 } from "lucide-react";
import { useState } from "react";
import type { CredentialTestPolicy } from "../../api/contracts";
import { CatalogField, type CatalogFieldsProps } from "./ProviderCatalogFields";

export function ProviderCatalogTestFields({ t, workflow, update, locked }: CatalogFieldsProps) {
  const [editingId, setEditingId] = useState<string | null>(null);
  const policy = workflow.testPolicy;
  const change = (patch: Partial<CredentialTestPolicy>) =>
    update({ testPolicy: { ...policy, ...patch } });
  const editCase = (
    id: string,
    patch: Partial<CredentialTestPolicy["cases"][number]>,
  ) =>
    change({
      cases: policy.cases.map((item) => (item.id === id ? { ...item, ...patch } : item)),
    });

  const enabledCount = policy.cases.filter((item) => item.enabled).length;

  return (
    <div className="nt-stack">
      <div className="nt-dlg-sheet">
        <CatalogField name={t("自动测试", "Automatic tests")}>
          <Switch
            disabled={locked}
            checked={policy.automaticEnabled}
            onChange={(event) => change({ automaticEnabled: event.target.checked })}
          />
        </CatalogField>
        {policy.automaticEnabled && (
          <CatalogField name={t("间隔（分钟）", "Interval (minutes)")} sub branch="└─">
            <Input
              compact
              type="number"
              min={1}
              max={10080}
              className="nt-dlg-num-input"
              disabled={locked}
              value={policy.intervalMinutes}
              onChange={(event) => change({ intervalMinutes: Number(event.target.value) })}
            />
          </CatalogField>
        )}
        <CatalogField
          name={t("测试模型", "Test models")}
        >
          <Select
            compact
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
        {policy.modelSelection === "selected" && (
          <CatalogField name={t("指定模型", "Selected model names")} sub branch="└─" mono>
            <Input
              compact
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
        )}
      </div>

      <div className="nt-dlg-sheet">
        <div className="nt-tag-editor-head">
          <span>
            <strong>{t("测试集", "Test cases")}</strong>{" "}
            <span className="n-muted">
              {enabledCount}/{policy.cases.length}
            </span>
          </span>
          <div className="nt-tag-editor-actions">
            <button
              type="button"
              className="nt-mp-quiet-btn"
              onClick={() => setEditingId(editingId ? null : (policy.cases[0]?.id ?? null))}
            >
              {editingId ? t("收起", "Collapse") : t("配置测试集", "Configure test set")}
            </button>
            <button
              type="button"
              className="nt-mp-quiet-btn"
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
              {t("+ 新增用例", "+ New case")}
            </button>
          </div>
        </div>

        {policy.cases.map((item) => {
          const isEditing = editingId === item.id;
          return (
            <div key={item.id}>
              <div className="nt-case-row">
                <div style={{ display: "flex", alignItems: "center", gap: 8, minWidth: 0 }}>
                  <Checkbox
                    aria-label={t(`选用 ${item.name}`, `Use ${item.name}`)}
                    disabled={locked}
                    checked={item.enabled}
                    onChange={(event) => editCase(item.id, { enabled: event.target.checked })}
                  />
                  <span className="nt-ep-truncate">{item.name}</span>
                  <span className="nt-cp-pill nt-cp-pill--muted">L{item.difficulty}</span>
                </div>
                <div style={{ display: "flex", alignItems: "center", gap: 4 }}>
                  <button
                    type="button"
                    className="nt-mp-quiet-btn"
                    onClick={() => setEditingId(isEditing ? null : item.id)}
                  >
                    {isEditing ? t("收起", "Done") : t("编辑", "Edit")}
                  </button>
                  {policy.cases.length > 1 && (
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
                  )}
                </div>
              </div>
              {isEditing && (
                <div className="nt-case-drawer">
                  <div style={{ display: "flex", gap: 8 }}>
                    <Input
                      compact
                      aria-label={t("名称", "Name")}
                      value={item.name}
                      maxLength={256}
                      disabled={locked}
                      onChange={(event) => editCase(item.id, { name: event.target.value })}
                    />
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
                  <Input
                    compact
                    aria-label={t("标准答案", "Expected answer")}
                    placeholder={t("标准答案（选填）", "Expected answer (optional)")}
                    value={item.expectedAnswer ?? ""}
                    maxLength={4096}
                    disabled={locked}
                    onChange={(event) =>
                      editCase(item.id, { expectedAnswer: event.target.value || null })
                    }
                  />
                </div>
              )}
            </div>
          );
        })}
      </div>
    </div>
  );
}
