import { useEffect, useState, type ReactNode } from "react";
import { Button, Input } from "@neuro/ui";
import type { TranslateFn } from "./operations-contracts";

export const REQUEST_PAGE_SIZE = 25;

/** Places record count and page-jump controls on one horizontal row. */
export function OperationsPaginationBar({
  summary,
  currentPage,
  pageCount,
  pageSize = REQUEST_PAGE_SIZE,
  navLabel,
  loading = false,
  showPager = true,
  onPageChange,
  t,
}: {
  summary?: ReactNode;
  currentPage: number;
  pageCount: number;
  pageSize?: number;
  navLabel?: string;
  loading?: boolean;
  showPager?: boolean;
  onPageChange: (nextPage: number) => void;
  t: TranslateFn;
}) {
  const [draft, setDraft] = useState(String(currentPage));
  useEffect(() => {
    setDraft(String(currentPage));
  }, [currentPage]);

  const commitJump = () => {
    const parsed = Number.parseInt(draft.trim(), 10);
    if (!Number.isFinite(parsed)) {
      setDraft(String(currentPage));
      return;
    }
    const target = Math.max(1, Math.min(pageCount, parsed));
    setDraft(String(target));
    if (target !== currentPage) {
      onPageChange(target);
    }
  };

  return (
    <div className="nt-operations-ledger-bar">
      <div className="nt-operations-ledger-summary">{summary}</div>
      {showPager && (
        <nav
          className="nt-operations-pagination"
          aria-label={navLabel ?? t("请求分页", "Requests pagination")}
        >
          <small className="n-muted nt-operations-page-size">
            {t(`每页 ${pageSize} 条`, `${pageSize} / page`)}
          </small>
          <Button
            compact
            disabled={loading || currentPage <= 1}
            onClick={() => onPageChange(currentPage - 1)}
          >
            {t("上一页", "Previous page")}
          </Button>
          <form
            className="nt-operations-page-jump"
            onSubmit={(event) => {
              event.preventDefault();
              commitJump();
            }}
          >
            <small className="n-muted">{t("第", "Page")}</small>
            <Input
              compact
              type="text"
              inputMode="numeric"
              pattern="[0-9]*"
              aria-label={t("跳转页码", "Jump to page")}
              className="nt-operations-page-input"
              disabled={loading || pageCount <= 1}
              value={draft}
              onChange={(event) =>
                setDraft(event.target.value.replace(/[^\d]/g, ""))
              }
              onBlur={commitJump}
            />
            <small className="n-muted">
              / {pageCount}
              {t(" 页", "")}
            </small>
            <span className="n-sr-only">
              {t(
                `第 ${currentPage} / ${pageCount} 页`,
                `Page ${currentPage} of ${pageCount}`,
              )}
            </span>
            <Button
              compact
              type="submit"
              disabled={loading || pageCount <= 1}
            >
              {t("跳转", "Go")}
            </Button>
          </form>
          <Button
            compact
            disabled={loading || currentPage >= pageCount}
            onClick={() => onPageChange(currentPage + 1)}
          >
            {t("下一页", "Next page")}
          </Button>
        </nav>
      )}
    </div>
  );
}
