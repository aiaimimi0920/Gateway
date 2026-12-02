import * as Tooltip from "@radix-ui/react-tooltip";
import { Button, DropdownMenu, IconButton } from "@neuro/ui";
import { Ellipsis } from "lucide-react";
import { useMemo, useRef } from "react";
import type {
  ConsoleAccessCatalog,
  ConsoleAccessKey,
} from "../../api/contracts";
import type { PendingKeyAction } from "./AccessKeyDialogs";
import {
  AccessKeyGroupsCell,
  AccessKeyNameCell,
  AccessKeyUsageCell,
} from "./AccessKeyHoverCells";
import { keyGroupIds } from "./accessKeyGroups";
import {
  accessKeyBalanceLabel,
  accessKeyStatus,
  accessKeyStatusLabel,
} from "./accessKeyPresentation";
import type { TranslateFn } from "./accessKeysTypes";

export const KEY_TABLE_HEADER_HEIGHT = 34;
export const KEY_BASE_ROW_HEIGHT = 41;

export function AccessKeyLedger({
  keys,
  catalog,
  locked,
  selectedIds,
  rowHeightPx = KEY_BASE_ROW_HEIGHT,
  isFullPage = false,
  onToggleRow,
  onTogglePage,
  onAction,
  onEdit,
  onBills,
  onCopy,
  t,
}: {
  keys: ConsoleAccessKey[];
  catalog: ConsoleAccessCatalog;
  locked: boolean;
  selectedIds: ReadonlySet<string>;
  rowHeightPx?: number;
  isFullPage?: boolean;
  onToggleRow: (id: string, checked: boolean, shiftKey: boolean) => void;
  onTogglePage: (checked: boolean) => void;
  onAction(action: PendingKeyAction): void;
  onEdit(key: ConsoleAccessKey): void;
  onBills(key: ConsoleAccessKey): void;
  onCopy(id: string): Promise<boolean>;
  t: TranslateFn;
}) {
  const shiftKeyRef = useRef(false);
  const balances = useMemo(
    () =>
      new Map(
        catalog.balances.map((balance) => [balance.accessKeyId, balance]),
      ),
    [catalog.balances],
  );
  const bundlesByKey = useMemo(() => {
    const names = new Map(
      catalog.bundles.map((bundle) => [
        bundle.id,
        bundle.displayName || bundle.slug,
      ]),
    );
    const result = new Map<string, string[]>();
    for (const binding of catalog.keyBundleBindings) {
      const labels = result.get(binding.accessKeyId) ?? [];
      labels.push(names.get(binding.bundleId) ?? binding.bundleId);
      result.set(binding.accessKeyId, labels);
    }
    return result;
  }, [catalog.bundles, catalog.keyBundleBindings]);
  const accountGroupsById = useMemo(
    () =>
      new Map(
        (catalog.accountGroups ?? []).map((group) => [group.id, group]),
      ),
    [catalog.accountGroups],
  );

  const allPageSelected =
    keys.length > 0 && keys.every((item) => selectedIds.has(item.id));
  const somePageSelected =
    !allPageSelected && keys.some((item) => selectedIds.has(item.id));

  return (
    <Tooltip.Provider delayDuration={160} skipDelayDuration={100}>
      <table
        className={`n-table nt-key-table${isFullPage ? " is-full-page" : ""}`}
        aria-label={t("API Key 列表", "API Key list")}
      >
        <colgroup>
          <col style={{ width: "38px" }} />
          <col style={{ width: "28%" }} />
          <col style={{ width: "20%" }} />
          <col style={{ width: "12%" }} />
          <col style={{ width: "16%" }} />
          <col style={{ width: "11%" }} />
          <col style={{ width: "13%" }} />
        </colgroup>
        <thead>
          <tr>
            <th className="nt-key-col-check" scope="col">
              <input
                type="checkbox"
                className="nt-key-checkbox"
                aria-label={t("全选本页密钥", "Select all keys on this page")}
                disabled={locked || keys.length === 0}
                checked={allPageSelected}
                ref={(node) => {
                  if (node) node.indeterminate = somePageSelected;
                }}
                onChange={(event) => onTogglePage(event.target.checked)}
              />
            </th>
            <th scope="col">{t("密钥", "Key")}</th>
            <th scope="col">{t("权益组", "Entitlement groups")}</th>
            <th scope="col" className="nt-key-col-num">
              {t("剩余额度", "Remaining quota")}
            </th>
            <th scope="col">{t("最近使用", "Last used")}</th>
            <th scope="col">{t("状态", "Status")}</th>
            <th scope="col" className="nt-key-col-actions">
              {t("操作", "Actions")}
            </th>
          </tr>
        </thead>
        <tbody>
          {keys.map((key) => {
            const status = accessKeyStatus(key);
            const checked = selectedIds.has(key.id);
            const ids = keyGroupIds(key);
            const groupLabel =
              ids === null
                ? t("未绑定", "Unbound")
                : ids.length === 0
                  ? t("无可用权限", "No access")
                  : ids
                      .map((id) => {
                        const group = accountGroupsById.get(id);
                        return group
                          ? `${group.name || id}${group.enabled ? "" : t("（已停用）", " (disabled)")}`
                          : `${id}${t("（已移除）", " (removed)")}`;
                      })
                      .join(" · ");

            const billItem = catalog.cashQuotaSupported
              ? [
                  {
                    id: "bills",
                    label: t("账单", "Bills"),
                    onSelect: () => onBills(key),
                  },
                ]
              : [];

            return (
              <tr
                key={key.id}
                data-row-key={key.id}
                data-status={status}
                data-selected={checked ? "true" : undefined}
                style={{ height: `${rowHeightPx}px` }}
              >
                <td className="nt-key-col-check">
                  <input
                    type="checkbox"
                    className="nt-key-checkbox"
                    aria-label={t(
                      `选择密钥 ${key.displayName}`,
                      `Select key ${key.displayName}`,
                    )}
                    disabled={locked}
                    checked={checked}
                    onClickCapture={(event) => {
                      shiftKeyRef.current = event.shiftKey;
                    }}
                    onChange={(event) => {
                      const withShift = shiftKeyRef.current;
                      shiftKeyRef.current = false;
                      onToggleRow(key.id, event.target.checked, withShift);
                    }}
                  />
                </td>
                <td>
                  <AccessKeyNameCell
                    accessKey={key}
                    status={status}
                    bundles={bundlesByKey.get(key.id)}
                    locked={locked}
                    onCopy={() => onCopy(key.id)}
                    t={t}
                  />
                </td>
                <td>
                  <AccessKeyGroupsCell
                    unboundLegacy={ids === null}
                    label={groupLabel}
                    t={t}
                  />
                </td>
                <td className="nt-key-col-num">
                  <span className="nt-key-balance">
                    {accessKeyBalanceLabel(balances.get(key.id), t)}
                  </span>
                </td>
                <td>
                  <AccessKeyUsageCell accessKey={key} status={status} t={t} />
                </td>
                <td>
                  <span className="nt-key-status-dot" data-status={status}>
                    <i aria-hidden="true" />
                    {accessKeyStatusLabel(status, t)}
                  </span>
                </td>
                <td className="nt-key-col-actions">
                  <div className="nt-key-row-actions nt-key-row-actions--end">
                    {status === "active" ? (
                      <>
                        <Button
                          compact
                          disabled={locked || !catalog.accountGroups}
                          onClick={() => onEdit(key)}
                        >
                          {t("编辑", "Edit")}
                        </Button>
                        <DropdownMenu
                          label={t("密钥操作", "Key actions")}
                          trigger={
                            <IconButton
                              compact
                              variant="quiet"
                              disabled={locked}
                              label={t("更多操作", "More actions")}
                            >
                              <Ellipsis size={16} />
                            </IconButton>
                          }
                          items={[
                            ...billItem,
                            {
                              id: "rotate",
                              label: t("轮转", "Rotate"),
                              disabled: locked,
                              onSelect: () => onAction({ kind: "rotate", key }),
                            },
                            {
                              id: "toggle",
                              label: t("停用", "Disable"),
                              disabled: locked,
                              onSelect: () =>
                                onAction({ kind: "disable", key }),
                            },
                            {
                              id: "delete",
                              label: t("删除", "Delete"),
                              danger: true,
                              disabled: locked,
                              onSelect: () => onAction({ kind: "delete", key }),
                            },
                          ]}
                        />
                      </>
                    ) : status === "inactive" ? (
                      <>
                        <Button
                          compact
                          disabled={locked}
                          onClick={() => onAction({ kind: "enable", key })}
                        >
                          {t("启用", "Enable")}
                        </Button>
                        <DropdownMenu
                          label={t("密钥操作", "Key actions")}
                          trigger={
                            <IconButton
                              compact
                              variant="quiet"
                              disabled={locked}
                              label={t("更多操作", "More actions")}
                            >
                              <Ellipsis size={16} />
                            </IconButton>
                          }
                          items={[
                            ...(catalog.accountGroups
                              ? [
                                  {
                                    id: "edit",
                                    label: t("编辑", "Edit"),
                                    disabled: locked,
                                    onSelect: () => onEdit(key),
                                  },
                                ]
                              : []),
                            ...billItem,
                            {
                              id: "delete",
                              label: t("删除", "Delete"),
                              danger: true,
                              disabled: locked,
                              onSelect: () => onAction({ kind: "delete", key }),
                            },
                          ]}
                        />
                      </>
                    ) : status === "expired" ? (
                      <>
                        {catalog.accountGroups ? (
                          <Button
                            compact
                            disabled={locked}
                            onClick={() => onEdit(key)}
                          >
                            {t("编辑", "Edit")}
                          </Button>
                        ) : null}
                        <Button
                          compact
                          disabled={locked}
                          onClick={() => onAction({ kind: "delete", key })}
                        >
                          {t("删除", "Delete")}
                        </Button>
                        {billItem.length > 0 ? (
                          <DropdownMenu
                            label={t("密钥操作", "Key actions")}
                            trigger={
                              <IconButton
                                compact
                                variant="quiet"
                                disabled={locked}
                                label={t("更多操作", "More actions")}
                              >
                                <Ellipsis size={16} />
                              </IconButton>
                            }
                            items={billItem}
                          />
                        ) : null}
                      </>
                    ) : (
                      <>
                        <Button
                          compact
                          disabled={locked}
                          onClick={() => onAction({ kind: "delete", key })}
                        >
                          {t("删除", "Delete")}
                        </Button>
                        {billItem.length > 0 ? (
                          <DropdownMenu
                            label={t("密钥操作", "Key actions")}
                            trigger={
                              <IconButton
                                compact
                                variant="quiet"
                                disabled={locked}
                                label={t("更多操作", "More actions")}
                              >
                                <Ellipsis size={16} />
                              </IconButton>
                            }
                            items={billItem}
                          />
                        ) : null}
                      </>
                    )}
                  </div>
                </td>
              </tr>
            );
          })}
        </tbody>
      </table>
    </Tooltip.Provider>
  );
}
