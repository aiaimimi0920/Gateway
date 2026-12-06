import { ChevronDown, Search, X } from "lucide-react";
import { useEffect, useMemo, useRef, useState } from "react";
import "./ModelPoolVendorBar.css";

export type ModelVendorBucket = {
  id: string;
  label: string;
  count: number;
};

export type ModelPoolVendorBarProps = {
  buckets: readonly ModelVendorBucket[];
  value: string;
  onChange(nextVendor: string): void;
  t(zh: string, en: string): string;
};

/**
 * Adaptive single-row vendor filter bar for Model Pool.
 * Measures available toolbar width so inline vendor pills never wrap or trigger
 * horizontal scrollbars even when 20+ model vendors are present, overflowing
 * remaining vendors into a searchable 2-column V2 popover.
 */
export function ModelPoolVendorBar({
  buckets,
  value,
  onChange,
  t,
}: ModelPoolVendorBarProps) {
  const hostRef = useRef<HTMLDivElement>(null);
  const searchRef = useRef<HTMLInputElement>(null);
  const [availWidth, setAvailWidth] = useState(0);
  const [open, setOpen] = useState(false);
  const [query, setQuery] = useState("");

  useEffect(() => {
    const el = hostRef.current;
    if (!el || typeof ResizeObserver === "undefined") return;
    const update = () => setAvailWidth(el.clientWidth);
    update();
    const observer = new ResizeObserver(update);
    observer.observe(el);
    return () => observer.disconnect();
  }, []);

  useEffect(() => {
    if (!open) {
      setQuery("");
      return;
    }
    searchRef.current?.focus();
    const onPointerDown = (event: MouseEvent) => {
      if (hostRef.current && event.target instanceof Node && !hostRef.current.contains(event.target)) {
        setOpen(false);
      }
    };
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        event.stopPropagation();
        setOpen(false);
      }
    };
    document.addEventListener("mousedown", onPointerDown);
    document.addEventListener("keydown", onKeyDown);
    return () => {
      document.removeEventListener("mousedown", onPointerDown);
      document.removeEventListener("keydown", onKeyDown);
    };
  }, [open]);

  // Estimate inline capacity from measured container width (default 5 in SSR/tests).
  const maxInline = useMemo(() => {
    if (availWidth <= 0) return 5;
    // Reserve ~76px for "全部厂商" and ~96px for "更多 +N" trigger when overflow exists.
    const usable = Math.max(0, availWidth - 176);
    return Math.max(2, Math.min(8, Math.floor(usable / 96)));
  }, [availWidth]);

  const { inlineBuckets, overflowCount } = useMemo(() => {
    if (buckets.length <= maxInline) {
      return { inlineBuckets: buckets, overflowCount: 0 };
    }
    const visibleCount = Math.max(1, maxInline - 1);
    const top = buckets.slice(0, visibleCount);
    const selectedBucket =
      value !== "all" ? buckets.find((item) => item.id === value) ?? null : null;
    if (selectedBucket && !top.some((item) => item.id === selectedBucket.id)) {
      return {
        inlineBuckets: [...top.slice(0, Math.max(0, visibleCount - 1)), selectedBucket],
        overflowCount: buckets.length - visibleCount,
      };
    }
    return {
      inlineBuckets: top,
      overflowCount: buckets.length - visibleCount,
    };
  }, [buckets, maxInline, value]);

  const filteredPopoverBuckets = useMemo(() => {
    const q = query.trim().toLowerCase();
    if (!q) return buckets;
    return buckets.filter((item) => `${item.label} ${item.id}`.toLowerCase().includes(q));
  }, [buckets, query]);

  return (
    <div ref={hostRef} className="nt-mp-vendor-host">
      <div
        className="u-segments nt-mp-vendor-segments"
        role="group"
        aria-label={t("厂商筛选", "Filter by vendor")}
      >
        <button
          type="button"
          aria-pressed={value === "all"}
          onClick={() => {
            onChange("all");
            setOpen(false);
          }}
        >
          <span>{t("全部厂商", "All vendors")}</span>
        </button>

        {inlineBuckets.map((bucket) => (
          <button
            key={bucket.id}
            type="button"
            aria-pressed={value === bucket.id}
            onClick={() => {
              onChange(bucket.id);
              setOpen(false);
            }}
          >
            <span>{bucket.label}</span>
            <span className="u-segments__count">{bucket.count}</span>
          </button>
        ))}
      </div>

      {overflowCount > 0 ? (
        <div className="nt-mp-vendor-more-wrap">
          <button
            type="button"
            className="nt-mp-vendor-more-btn"
            aria-label={t("更多厂商筛选", "More vendors")}
            aria-expanded={open}
            aria-haspopup="listbox"
            data-open={open ? "true" : undefined}
            onClick={() => setOpen((prev) => !prev)}
          >
            <span>{t(`更多 +${overflowCount}`, `More +${overflowCount}`)}</span>
            <ChevronDown size={12} aria-hidden="true" />
          </button>

          {open ? (
            <div
              className="nt-mp-vendor-popover"
              role="dialog"
              aria-label={t("全部厂商列表", "All model vendors")}
            >
              <div className="nt-mp-vendor-popover__head">
                <div className="nt-mp-vendor-popover__search">
                  <Search size={12} aria-hidden="true" />
                  <input
                    ref={searchRef}
                    type="search"
                    aria-label={t("搜索厂商", "Search vendors")}
                    placeholder={t(`搜索厂商 (${buckets.length})…`, `Filter vendors (${buckets.length})…`)}
                    value={query}
                    onChange={(event) => setQuery(event.target.value)}
                    onKeyDown={(event) => {
                      if (event.key === "Enter" && filteredPopoverBuckets.length > 0) {
                        event.preventDefault();
                        onChange(filteredPopoverBuckets[0].id);
                        setOpen(false);
                      }
                    }}
                  />
                  {query ? (
                    <button
                      type="button"
                      className="nt-mp-vendor-popover__clear"
                      aria-label={t("清除厂商搜索", "Clear vendor search")}
                      onClick={() => setQuery("")}
                    >
                      <X size={11} aria-hidden="true" />
                    </button>
                  ) : null}
                </div>
              </div>

              <div
                className="nt-mp-vendor-popover__grid"
                role="listbox"
                aria-label={t("选择厂商", "Select vendor")}
              >
                <button
                  type="button"
                  role="option"
                  aria-selected={value === "all"}
                  className="nt-mp-vendor-popover__item"
                  onClick={() => {
                    onChange("all");
                    setOpen(false);
                  }}
                >
                  <span className="nt-ep-truncate">{t("全部厂商", "All vendors")}</span>
                </button>
                {filteredPopoverBuckets.map((bucket) => (
                  <button
                    key={bucket.id}
                    type="button"
                    role="option"
                    aria-selected={value === bucket.id}
                    className="nt-mp-vendor-popover__item"
                    onClick={() => {
                      onChange(bucket.id);
                      setOpen(false);
                    }}
                  >
                    <span className="nt-ep-truncate">{bucket.label}</span>
                    <span className="nt-mp-vendor-popover__count">{bucket.count}</span>
                  </button>
                ))}
                {filteredPopoverBuckets.length === 0 ? (
                  <div className="nt-mp-vendor-popover__empty">
                    {t("无匹配厂商", "No matching vendors")}
                  </div>
                ) : null}
              </div>
            </div>
          ) : null}
        </div>
      ) : null}
    </div>
  );
}
