import { IconButton, Input, PopupSelect, SegmentedControl } from "@neuro/ui";
import { ArrowDownWideNarrow, Search, X } from "lucide-react";
import { createContext, useContext, useState, type ReactNode } from "react";
import { createPortal } from "react-dom";
import type { ConsoleAccessKey } from "../../api/contracts";
import { accessKeyStatus, type AccessKeyStatus } from "./accessKeyPresentation";
import "./ProviderPoolToolbar.css";
import "./AccessKeyHeader.css";

type Slot = "leading" | "actions";
type Slots = Record<Slot, HTMLDivElement | null>;
const HeaderContext = createContext<{
  targets: Slots;
  setLeading: (node: HTMLDivElement | null) => void;
  setActions: (node: HTMLDivElement | null) => void;
} | null>(null);

/** Portals keep key dialog/filter state in its owner while placing controls in the shell. */
export function AccessKeyHeaderProvider({ children }: { children: ReactNode }) {
  const [leading, setLeading] = useState<HTMLDivElement | null>(null);
  const [actions, setActions] = useState<HTMLDivElement | null>(null);
  return <HeaderContext.Provider value={{ targets: { leading, actions }, setLeading, setActions }}>
    {children}
  </HeaderContext.Provider>;
}

export function AccessKeyHeaderSlot({ slot }: { slot: Slot }) {
  const context = useContext(HeaderContext);
  return <div className={`nt-key-header-slot nt-key-header-slot--${slot}`}
    ref={slot === "leading" ? context?.setLeading : context?.setActions} />;
}

export function AccessKeyHeaderContent({ slot, children }: { slot: Slot; children: ReactNode }) {
  const context = useContext(HeaderContext);
  if (!context) return <>{children}</>;
  const target = context.targets[slot];
  return target ? createPortal(children, target) : null;
}

export type AccessKeySort = "active-first" | "newest" | "oldest" | "name" | "name-desc";

function statusOrder(status: AccessKeyStatus): number {
  if (status === "active") return 0;
  if (status === "inactive") return 1;
  if (status === "expired") return 2;
  return 3;
}

/** Sort public metadata only; never read or expose a key's secret. */
export function compareAccessKeys(left: ConsoleAccessKey, right: ConsoleAccessKey, sort: AccessKeySort) {
  if (sort === "active-first") {
    const rankDiff = statusOrder(accessKeyStatus(left)) - statusOrder(accessKeyStatus(right));
    if (rankDiff !== 0) return rankDiff;
    return right.createdAt.localeCompare(left.createdAt);
  }
  if (sort === "oldest") return left.createdAt.localeCompare(right.createdAt);
  if (sort === "newest") return right.createdAt.localeCompare(left.createdAt);
  const order = left.displayName.localeCompare(right.displayName, undefined, { numeric: true, sensitivity: "base" });
  return sort === "name-desc" ? -order : order;
}

export type AccessKeyStatusCounts = {
  all: number;
  active: number;
  inactive: number;
  expired: number;
  revoked: number;
};

export function AccessKeyToolbar({ query, sort, status, counts, onStatus, onQuery, onSort, t }: {
  status: string;
  counts?: AccessKeyStatusCounts;
  onStatus: (value: string) => void;
  query: string;
  sort: AccessKeySort;
  onQuery: (value: string) => void;
  onSort: (value: AccessKeySort) => void;
  t: (zh: string, en: string) => string;
}) {
  const options: [AccessKeySort, string][] = [
    ["active-first", t("生效优先", "Active first")],
    ["newest", t("最新创建", "Newest first")],
    ["oldest", t("最早创建", "Oldest first")],
    ["name", t("名称升序", "Name ascending")],
    ["name-desc", t("名称降序", "Name descending")],
  ];
  const countSuffix = (key: keyof AccessKeyStatusCounts) =>
    counts ? ` ${counts[key]}` : "";
  return <div className="nt-provider-pool-toolbar nt-key-toolbar" role="search" aria-label={t("搜索密钥", "Search keys")}>
    <div className="nt-provider-pool-toolbar__search">
      <Search size={15} aria-hidden="true" />
      <Input type="search" className="nt-key-search-input" compact maxLength={256} value={query}
        aria-label={t("搜索密钥", "Search keys")} placeholder={t("搜索名称、归属或 ID", "Search name, owner or ID")}
        onChange={(event) => onQuery(event.target.value)} />
      {query && <IconButton className="nt-key-search-clear" compact variant="quiet" label={t("清除密钥搜索", "Clear key search")}
        onClick={() => onQuery("")}><X size={14} aria-hidden="true" /></IconButton>}
    </div>
    <SegmentedControl
      name="access-key-status"
      hideLabel
      label={t("密钥状态", "Key status")}
      value={status}
      onValueChange={onStatus}
      options={[
        { value: "all", label: `${t("全部", "All")}${countSuffix("all")}` },
        { value: "active", label: `${t("生效", "Active")}${countSuffix("active")}` },
        { value: "inactive", label: `${t("停用", "Disabled")}${countSuffix("inactive")}` },
        { value: "expired", label: `${t("已过期", "Expired")}${countSuffix("expired")}` },
        { value: "revoked", label: `${t("已吊销", "Revoked")}${countSuffix("revoked")}` },
      ]}
    />
    <PopupSelect compact value={sort} onValueChange={onSort} options={options.map(([value, label]) => ({ value, label }))}
      leading={<ArrowDownWideNarrow size={15} aria-hidden="true" />}
      className="nt-provider-pool-toolbar__sort" aria-label={t("密钥排序", "Sort keys")} />
  </div>;
}
