import { PopupSelect, SegmentedControl } from "@neuro/ui";
import { ArrowDownWideNarrow } from "lucide-react";
import {
  ConsoleTitlebarPortal,
  TitlebarSearchInput,
} from "./ConsoleTitlebarSlots";
import type {
  AccessKeySort,
  AccessKeyStatusCounts,
} from "./accessKeyPresentation";
import "./ProviderPoolToolbar.css";

export function AccessKeyTopbar({
  status,
  counts,
  query,
  onStatus,
  onQuery,
  t,
}: {
  status: string;
  counts?: AccessKeyStatusCounts;
  query: string;
  onStatus: (value: string) => void;
  onQuery: (value: string) => void;
  t: (zh: string, en: string) => string;
}) {
  const countSuffix = (key: keyof AccessKeyStatusCounts) =>
    counts ? ` ${counts[key]}` : "";

  return (
    <ConsoleTitlebarPortal
      leading={
        <SegmentedControl
          name="access-key-status"
          hideLabel
          label={t("密钥状态", "Key status")}
          value={status}
          onValueChange={onStatus}
          options={[
            { value: "all", label: `${t("全部", "All")}${countSuffix("all")}` },
            {
              value: "active",
              label: `${t("生效", "Active")}${countSuffix("active")}`,
            },
            {
              value: "inactive",
              label: `${t("停用", "Disabled")}${countSuffix("inactive")}`,
            },
            {
              value: "expired",
              label: `${t("已过期", "Expired")}${countSuffix("expired")}`,
            },
            {
              value: "revoked",
              label: `${t("已吊销", "Revoked")}${countSuffix("revoked")}`,
            },
          ]}
        />
      }
      search={
        <TitlebarSearchInput
          value={query}
          onChange={onQuery}
          ariaLabel={t("搜索密钥", "Search keys")}
          clearLabel={t("清除密钥搜索", "Clear key search")}
          placeholder={t("搜索密钥…", "Search keys…")}
          className="nt-key-search-box"
        />
      }
    />
  );
}

export function AccessKeySortSelect({
  sort,
  onSort,
  t,
}: {
  sort: AccessKeySort;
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
  return (
    <PopupSelect
      compact
      value={sort}
      onValueChange={onSort}
      options={options.map(([value, label]) => ({ value, label }))}
      leading={<ArrowDownWideNarrow size={14} aria-hidden="true" />}
      className="nt-provider-pool-toolbar__sort"
      aria-label={t("密钥排序", "Sort keys")}
    />
  );
}
