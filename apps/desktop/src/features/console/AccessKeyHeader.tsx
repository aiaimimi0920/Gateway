import { createContext, useContext, useState, type ReactNode } from "react";
import { createPortal } from "react-dom";

export {
  compareAccessKeys,
  type AccessKeySort,
  type AccessKeyStatusCounts,
} from "./accessKeyPresentation";
export { AccessKeySortSelect, AccessKeyTopbar } from "./AccessKeyTopbar";

type Slot = "leading" | "actions";
type Slots = Record<Slot, HTMLDivElement | null>;
const HeaderContext = createContext<{
  targets: Slots;
  setLeading: (node: HTMLDivElement | null) => void;
  setActions: (node: HTMLDivElement | null) => void;
} | null>(null);

/** Legacy slot provider retained for compatibility; V2 portals into AppShell topbar via AccessKeyTopbar. */
export function AccessKeyHeaderProvider({ children }: { children: ReactNode }) {
  const [leading, setLeading] = useState<HTMLDivElement | null>(null);
  const [actions, setActions] = useState<HTMLDivElement | null>(null);
  return (
    <HeaderContext.Provider
      value={{ targets: { leading, actions }, setLeading, setActions }}
    >
      {children}
    </HeaderContext.Provider>
  );
}

export function AccessKeyHeaderSlot({ slot }: { slot: Slot }) {
  const context = useContext(HeaderContext);
  return (
    <div
      className={`nt-key-header-slot nt-key-header-slot--${slot}`}
      ref={slot === "leading" ? context?.setLeading : context?.setActions}
    />
  );
}

export function AccessKeyHeaderContent({
  slot,
  children,
}: {
  slot: Slot;
  children: ReactNode;
}) {
  const context = useContext(HeaderContext);
  if (!context) return <>{children}</>;
  const target = context.targets[slot];
  return target ? createPortal(children, target) : null;
}
