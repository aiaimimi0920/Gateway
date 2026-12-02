import { ToastViewport, type ToastEntry } from "@neuro/ui";
import { useCallback, useEffect, useState } from "react";

export type AppToastLevel = "error" | "warning" | "info" | "success";

type AppToastEntry = {
  id: number;
  level: AppToastLevel;
  message: string;
};

type AppToastListener = (entry: AppToastEntry) => void;

type AppToastDismissListener = (id: number) => void;

const listeners = new Set<AppToastListener>();
const dismissListeners = new Set<AppToastDismissListener>();
let nextToastId = 1;

export function pushAppToast(level: AppToastLevel, message: string): number | null {
  const normalizedMessage = message.trim();
  if (!normalizedMessage) {
    return null;
  }
  const entry = { id: nextToastId, level, message: normalizedMessage };
  nextToastId += 1;
  for (const listener of listeners) {
    listener(entry);
  }
  return entry.id;
}

export function dismissAppToast(id: number): void {
  for (const listener of dismissListeners) {
    listener(id);
  }
}

export function AppToastViewport() {
  const [entries, setEntries] = useState<AppToastEntry[]>([]);

  useEffect(() => {
    const listener: AppToastListener = (entry) => {
      setEntries((current) => [...current, entry]);
    };
    const onDismiss: AppToastDismissListener = (id) => {
      setEntries((current) => current.filter((entry) => entry.id !== id));
    };
    listeners.add(listener);
    dismissListeners.add(onDismiss);
    return () => {
      listeners.delete(listener);
      dismissListeners.delete(onDismiss);
    };
  }, []);

  const remove = useCallback((id: number) => {
    setEntries((current) => current.filter((entry) => entry.id !== id));
  }, []);

  const notifications: ToastEntry[] = entries.map(entry => ({
    id: entry.id, message: entry.message, tone: entry.level === "error" ? "danger" : entry.level,
  }));
  return <ToastViewport entries={notifications} onRemove={remove} label="Gateway notifications" closeLabel="点击关闭" />;
}
