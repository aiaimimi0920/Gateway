import { Search, X } from "lucide-react";
import { createContext, useContext, useState, type ReactNode } from "react";
import { createPortal } from "react-dom";

type TitlebarSlotKind = "leading" | "search";

type TitlebarContextValue = {
  leading: HTMLDivElement | null;
  search: HTMLDivElement | null;
  setLeading(node: HTMLDivElement | null): void;
  setSearch(node: HTMLDivElement | null): void;
};

const ConsoleTitlebarContext = createContext<TitlebarContextValue | null>(null);

/**
 * Portals workspace-owned filter segments and search inputs into the unified
 * 44px AppShell topbar while preserving inline rendering in standalone tests.
 */
export function ConsoleTitlebarProvider({ children }: { children: ReactNode }) {
  const [leading, setLeading] = useState<HTMLDivElement | null>(null);
  const [search, setSearch] = useState<HTMLDivElement | null>(null);
  return (
    <ConsoleTitlebarContext.Provider
      value={{ leading, search, setLeading, setSearch }}
    >
      {children}
    </ConsoleTitlebarContext.Provider>
  );
}

export function ConsoleTitlebarSlot({ slot }: { slot: TitlebarSlotKind }) {
  const ctx = useContext(ConsoleTitlebarContext);
  if (!ctx) return null;
  return (
    <div
      className={`nt-console-titlebar-slot nt-console-titlebar-slot--${slot}`}
      ref={slot === "leading" ? ctx.setLeading : ctx.setSearch}
    />
  );
}

export function ConsoleTitlebarPortal({
  leading,
  search,
}: {
  leading?: ReactNode;
  search?: ReactNode;
}) {
  const ctx = useContext(ConsoleTitlebarContext);
  if (!ctx) {
    if (!leading && !search) return null;
    return (
      <div className="u-standalone-topbar">
        {leading}
        {search}
      </div>
    );
  }
  return (
    <>
      {leading && ctx.leading ? createPortal(leading, ctx.leading) : null}
      {search && ctx.search ? createPortal(search, ctx.search) : null}
    </>
  );
}

export function TitlebarSearchInput({
  value,
  onChange,
  onClear,
  ariaLabel,
  clearLabel,
  placeholder,
  role,
  inputRole,
  className,
}: {
  value: string;
  onChange(next: string): void;
  onClear?(): void;
  ariaLabel: string;
  clearLabel: string;
  placeholder: string;
  role?: "search";
  inputRole?: "textbox" | "searchbox";
  className?: string;
}) {
  return (
    <div
      className={`u-topbar-search${className ? ` ${className}` : ""}`}
      role={role}
      aria-label={role === "search" ? ariaLabel : undefined}
    >
      <Search size={13} aria-hidden="true" />
      <input
        type={inputRole === "textbox" ? "text" : "search"}
        role={inputRole}
        maxLength={256}
        aria-label={ariaLabel}
        placeholder={placeholder}
        value={value}
        onChange={(event) => onChange(event.currentTarget.value)}
      />
      {value ? (
        <button
          type="button"
          className="u-topbar-search__clear"
          aria-label={clearLabel}
          onClick={() => (onClear ? onClear() : onChange(""))}
        >
          <X size={12} aria-hidden="true" />
        </button>
      ) : null}
    </div>
  );
}
