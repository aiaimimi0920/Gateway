import { useEffect, useState, type ReactNode } from "react";
import type { TranslateFn } from "./operations-contracts";

export const REQUEST_PAGE_SIZE = 25;

function buildVisiblePages(currentPage: number, pageCount: number): number[] {
  const safeCount = Math.max(1, pageCount);
  const windowSize = 3;
  const start = Math.max(
    1,
    Math.min(currentPage - 1, safeCount - windowSize + 1),
  );
  const end = Math.min(safeCount, start + windowSize - 1);
  const pages: number[] = [];
  for (let page = start; page <= end; page += 1) {
    pages.push(page);
  }
  return pages;
}

/**
 * V2 unified Pager A (`[ ‹ | 1 | 2 | 3 | › ] + [ 1 | 跳转 ]`) shared across
 * all 5 workspace stage toolbars and paginated dialogs without verbose labels.
 */
export function PagerA({
  currentPage,
  pageCount,
  navLabel,
  loading = false,
  onPageChange,
  t,
}: {
  currentPage: number;
  pageCount: number;
  navLabel?: string;
  loading?: boolean;
  onPageChange: (nextPage: number) => void;
  t: TranslateFn;
}) {
  const safePageCount = Math.max(1, pageCount);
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
    const target = Math.max(1, Math.min(safePageCount, parsed));
    setDraft(String(target));
    if (target !== currentPage) {
      onPageChange(target);
    }
  };

  const pages = buildVisiblePages(currentPage, safePageCount);

  return (
    <nav
      className="u-pager-a nt-operations-pagination"
      aria-label={navLabel ?? t("请求分页", "Requests pagination")}
    >
      <div className="u-pager-a__steps">
        <button
          type="button"
          className="u-pager-a__step"
          aria-label={t("上一页", "Previous page")}
          disabled={loading || currentPage <= 1}
          onClick={() => onPageChange(currentPage - 1)}
        >
          ‹
        </button>
        {pages.map((page) => (
          <button
            key={page}
            type="button"
            className="u-pager-a__step"
            aria-current={page === currentPage ? "page" : undefined}
            disabled={loading}
            onClick={() => {
              if (page !== currentPage) onPageChange(page);
            }}
          >
            {page}
          </button>
        ))}
        <button
          type="button"
          className="u-pager-a__step"
          aria-label={t("下一页", "Next page")}
          disabled={loading || currentPage >= safePageCount}
          onClick={() => onPageChange(currentPage + 1)}
        >
          ›
        </button>
      </div>
      <form
        className="u-pager-a__jump nt-operations-page-jump"
        onSubmit={(event) => {
          event.preventDefault();
          commitJump();
        }}
      >
        <input
          type="text"
          inputMode="numeric"
          pattern="[0-9]*"
          aria-label={t("跳转页码", "Jump to page")}
          className="u-pager-a__input nt-operations-page-input"
          disabled={loading || safePageCount <= 1}
          value={draft}
          onChange={(event) =>
            setDraft(event.target.value.replace(/[^\d]/g, ""))
          }
          onBlur={commitJump}
        />
        <span className="n-sr-only">
          {t(
            `第 ${currentPage} / ${safePageCount} 页`,
            `Page ${currentPage} of ${safePageCount}`,
          )}
        </span>
        <button
          type="submit"
          className="u-pager-a__go"
          disabled={loading || safePageCount <= 1}
        >
          {t("跳转", "Go")}
        </button>
      </form>
    </nav>
  );
}

/** Places optional summary and V2 Pager A on one horizontal row. */
export function OperationsPaginationBar({
  summary,
  currentPage,
  pageCount,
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
  return (
    <div className="nt-operations-ledger-bar">
      {summary ? (
        <div className="nt-operations-ledger-summary">{summary}</div>
      ) : null}
      {showPager ? (
        <PagerA
          currentPage={currentPage}
          pageCount={pageCount}
          navLabel={navLabel}
          loading={loading}
          onPageChange={onPageChange}
          t={t}
        />
      ) : null}
    </div>
  );
}
