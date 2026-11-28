export function isDocumentHidden(): boolean {
  return typeof document !== "undefined" && document.visibilityState === "hidden";
}

export function isDocumentVisible(): boolean {
  return !isDocumentHidden();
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
