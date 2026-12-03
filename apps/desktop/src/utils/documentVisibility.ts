export function isDocumentHidden(): boolean {
  return typeof document !== "undefined" && document.visibilityState === "hidden";
}

export function isDocumentVisible(): boolean {
  return !isDocumentHidden();
}

/** No timer or initial request while hidden. Resume immediately on visibility. */
export function pollWhileVisible(poll: () => void, interval: number, immediate = true): () => void {
  let timer: number | undefined;
  const sync = (run: boolean) => {
    if (timer !== undefined) window.clearInterval(timer);
    timer = undefined;
    if (isDocumentHidden()) return;
    if (run) poll();
    timer = window.setInterval(() => { if (isDocumentVisible()) poll(); }, interval);
  };
  const changed = () => sync(true);
  document.addEventListener("visibilitychange", changed);
  sync(immediate);
  return () => {
    document.removeEventListener("visibilitychange", changed);
    if (timer !== undefined) window.clearInterval(timer);
  };
}

export function subscribeDocumentVisible(onVisible: () => void): () => void {
  if (typeof document === "undefined" || typeof document.addEventListener !== "function") {
    return () => undefined;
  }
  const handleVisibilityChange = () => {
    if (document.visibilityState === "visible") {
      onVisible();
    }
  };
  document.addEventListener("visibilitychange", handleVisibilityChange);
  return () => document.removeEventListener("visibilitychange", handleVisibilityChange);
}
