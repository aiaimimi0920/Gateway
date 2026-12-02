import { Button, EmptyState, Notice } from "@neuro/ui";
import { Plus } from "lucide-react";
import { useEffect, useMemo, useRef, useState } from "react";
import type { ConsoleAccessKey } from "../../api/contracts";
import { useGatewayHost } from "../../platform/HostProvider";
import {
  AccessKeyBatchDeleteDialog,
  AccessKeyBatchEditDialog,
} from "./AccessKeyBatchDialogs";
import { AccessKeyCashDialog } from "./AccessKeyCashDialog";
import {
  AccessKeyConfirmDialog,
  AccessKeyDialog,
  type PendingKeyAction,
} from "./AccessKeyDialogs";
import { AccessKeyEditDialog } from "./AccessKeyEditDialog";
import {
  AccessKeyHeaderContent,
  AccessKeyToolbar,
  compareAccessKeys,
  type AccessKeySort,
} from "./AccessKeyHeader";
import {
  AccessKeyLedger,
  KEY_BASE_ROW_HEIGHT,
  KEY_TABLE_HEADER_HEIGHT,
} from "./AccessKeyLedger";
import { AccessKeySummaryBar } from "./AccessKeySummaryBar";
import { OperationsPaginationBar } from "./OperationsPaginationBar";
import { accessKeyStatus, newAccessKeyDraft } from "./accessKeyPresentation";
import type {
  AccessKeyBatchPatch,
  AccessKeysWorkspaceProps,
} from "./accessKeysTypes";
import "../../styles/access-keys.css";

export type AccessKeysSectionProps = Pick<
  AccessKeysWorkspaceProps,
  | "t"
  | "catalog"
  | "editorLocked"
  | "refreshing"
  | "onRefresh"
  | "keyDraft"
  | "onKeyDraftChange"
  | "onCreateKey"
  | "creatingKey"
  | "keyBusyId"
  | "onRotateKey"
  | "onKeyLifecycle"
  | "onUpdateKey"
  | "onCopyKey"
  | "onBatchDeleteKeys"
  | "onBatchLifecycleKeys"
  | "onBatchUpdateKeys"
  | "revealedSecret"
  | "onDismissSecret"
>;

const FALLBACK_PAGE_SIZE = 15;
const MIN_DYNAMIC_PAGE_SIZE = 6;

// Only UI state lives here; issuance, revocation and secret lifetime remain in useAccessData.
export function AccessKeysSection(props: AccessKeysSectionProps) {
  const {
    t,
    catalog,
    editorLocked,
    creatingKey,
    keyBusyId,
    revealedSecret,
    onDismissSecret,
  } = props;
  const { apiOrigin } = useGatewayHost();
  const apiBaseUrl = apiOrigin.replace(/\/$/, "") + "/v1";
  const [query, setQuery] = useState("");
  const [status, setStatus] = useState("all");
  const [sort, setSort] = useState<AccessKeySort>("active-first");
  const [page, setPage] = useState(1);
  const [creating, setCreating] = useState(false);
  const [pending, setPending] = useState<PendingKeyAction | null>(null);
  const [editingKey, setEditingKey] = useState<ConsoleAccessKey | null>(null);
  const [billingKey, setBillingKey] = useState<ConsoleAccessKey | null>(null);
  const [selectedIds, setSelectedIds] = useState<Set<string>>(() => new Set());
  const [batchModal, setBatchModal] = useState<"edit" | "delete" | null>(null);
  const [viewportBodyHeight, setViewportBodyHeight] = useState<number | null>(
    null,
  );
  const lastClickedIdRef = useRef<string | null>(null);
  const ledgerFrameRef = useRef<HTMLDivElement>(null);
  const createButton = useRef<HTMLButtonElement>(null);

  const busy = creatingKey || keyBusyId !== null;
  const locked = editorLocked || busy || Boolean(revealedSecret);

  // Measure available card height so each page fills the screen without a scrollbar.
  useEffect(() => {
    const el = ledgerFrameRef.current;
    if (!el || typeof ResizeObserver === "undefined") return;
    const measure = () => {
      const inner = el.clientHeight - KEY_TABLE_HEADER_HEIGHT;
      if (inner >= KEY_BASE_ROW_HEIGHT * MIN_DYNAMIC_PAGE_SIZE) {
        setViewportBodyHeight(inner);
      }
    };
    measure();
    const observer = new ResizeObserver(measure);
    observer.observe(el);
    return () => observer.disconnect();
  }, [catalog.data, catalog.loading]);

  const allKeys = catalog.data?.accessKeys ?? [];
  const counts = useMemo(() => {
    const summary = {
      all: allKeys.length,
      active: 0,
      inactive: 0,
      expired: 0,
      revoked: 0,
    };
    for (const item of allKeys) {
      summary[accessKeyStatus(item)] += 1;
    }
    return summary;
  }, [allKeys]);

  // Prune deleted IDs when catalog refreshes.
  useEffect(() => {
    if (!catalog.data) return;
    const existing = new Set(catalog.data.accessKeys.map((item) => item.id));
    setSelectedIds((prev) => {
      if (prev.size === 0) return prev;
      let changed = false;
      const next = new Set<string>();
      for (const id of prev) {
        if (existing.has(id)) next.add(id);
        else changed = true;
      }
      return changed ? next : prev;
    });
  }, [catalog.data]);

  const rows = useMemo(() => {
    const needle = query.trim().toLocaleLowerCase();
    return allKeys
      .filter((key) => status === "all" || accessKeyStatus(key) === status)
      .filter((key) =>
        [key.displayName, key.id, key.ownerId, key.publicKeyPrefix].some(
          (value) => value.toLocaleLowerCase().includes(needle),
        ),
      )
      .sort((left, right) => compareAccessKeys(left, right, sort));
  }, [allKeys, query, sort, status]);

  const pageSize = viewportBodyHeight
    ? Math.max(
        MIN_DYNAMIC_PAGE_SIZE,
        Math.floor(viewportBodyHeight / KEY_BASE_ROW_HEIGHT),
      )
    : FALLBACK_PAGE_SIZE;
  const pageCount = Math.max(1, Math.ceil(rows.length / pageSize));
  const currentPage = Math.min(page, pageCount);
  const pageRows = rows.slice(
    (currentPage - 1) * pageSize,
    currentPage * pageSize,
  );
  const isFullPage =
    pageRows.length === pageSize &&
    viewportBodyHeight !== null &&
    pageRows.length > 0;
  const rowHeightPx = isFullPage
    ? viewportBodyHeight / pageSize
    : KEY_BASE_ROW_HEIGHT;

  const selectedKeys = useMemo(
    () => allKeys.filter((item) => selectedIds.has(item.id)),
    [allKeys, selectedIds],
  );
  const editableSelectedKeys = useMemo(
    () => selectedKeys.filter((item) => accessKeyStatus(item) !== "revoked"),
    [selectedKeys],
  );
  const activeSelectedIds = useMemo(
    () =>
      selectedKeys
        .filter((item) => accessKeyStatus(item) === "active")
        .map((item) => item.id),
    [selectedKeys],
  );
  const inactiveSelectedIds = useMemo(
    () =>
      selectedKeys
        .filter((item) => accessKeyStatus(item) === "inactive")
        .map((item) => item.id),
    [selectedKeys],
  );

  const toggleRow = (id: string, checked: boolean, shiftKey: boolean) => {
    setSelectedIds((prev) => {
      const next = new Set(prev);
      if (shiftKey && lastClickedIdRef.current) {
        const ids = rows.map((item) => item.id);
        const a = ids.indexOf(lastClickedIdRef.current);
        const b = ids.indexOf(id);
        if (a !== -1 && b !== -1) {
          const [lo, hi] = a < b ? [a, b] : [b, a];
          for (let i = lo; i <= hi; i += 1) {
            if (checked) next.add(ids[i]);
            else next.delete(ids[i]);
          }
          lastClickedIdRef.current = id;
          return next;
        }
      }
      if (checked) next.add(id);
      else next.delete(id);
      lastClickedIdRef.current = id;
      return next;
    });
  };

  const togglePage = (checked: boolean) => {
    setSelectedIds((prev) => {
      const next = new Set(prev);
      for (const item of pageRows) {
        if (checked) next.add(item.id);
        else next.delete(item.id);
      }
      return next;
    });
  };

  const runBatchDelete = async () => {
    const ids = selectedKeys.map((item) => item.id);
    if (ids.length === 0 || busy || editorLocked) return;
    const ok = props.onBatchDeleteKeys
      ? await props.onBatchDeleteKeys(ids)
      : (
          await Promise.all(
            ids.map((id) => props.onKeyLifecycle(id, "delete")),
          )
        ).every(Boolean);
    if (ok) {
      setSelectedIds(new Set());
      setBatchModal(null);
    }
  };

  const runBatchLifecycle = async (
    ids: string[],
    action: "enable" | "disable",
  ) => {
    if (ids.length === 0 || busy || editorLocked) return;
    const ok = props.onBatchLifecycleKeys
      ? await props.onBatchLifecycleKeys(ids, action)
      : (
          await Promise.all(ids.map((id) => props.onKeyLifecycle(id, action)))
        ).every(Boolean);
    if (ok) setSelectedIds(new Set());
  };

  const runBatchEdit = async (patch: AccessKeyBatchPatch) => {
    if (
      editableSelectedKeys.length === 0 ||
      busy ||
      editorLocked ||
      !props.onBatchUpdateKeys
    ) {
      return false;
    }
    const ok = await props.onBatchUpdateKeys(editableSelectedKeys, patch);
    if (ok) setSelectedIds(new Set());
    return ok;
  };

  return (
    <section className="nt-key-manager" aria-label="API Keys">
      <AccessKeyHeaderContent slot="leading">
        <AccessKeyToolbar
          query={query}
          sort={sort}
          status={status}
          counts={catalog.data ? counts : undefined}
          t={t}
          onStatus={(value) => {
            setStatus(value);
            setPage(1);
          }}
          onQuery={(value) => {
            setQuery(value);
            setPage(1);
          }}
          onSort={(value) => {
            setSort(value);
            setPage(1);
          }}
        />
      </AccessKeyHeaderContent>
      <AccessKeyHeaderContent slot="actions">
        <div className="nt-key-header-actions">
          <Button
            ref={createButton}
            variant="primary"
            compact
            type="button"
            disabled={locked || !catalog.data}
            onClick={() => {
              props.onKeyDraftChange(newAccessKeyDraft(catalog.data));
              setCreating(true);
            }}
          >
            <Plus size={16} aria-hidden="true" />
            {t("新建密钥", "New Key")}
          </Button>
        </div>
      </AccessKeyHeaderContent>

      {catalog.error ? <Notice tone="danger">{catalog.error}</Notice> : null}

      {(allKeys.length > 0 || selectedKeys.length > 0) && (
        <OperationsPaginationBar
          summary={
            <AccessKeySummaryBar
              counts={counts}
              filteredCount={rows.length}
              isFiltered={status !== "all" || query.trim() !== ""}
              hasUnselectedInFiltered={rows.some(
                (item) => !selectedIds.has(item.id),
              )}
              selectedCount={selectedKeys.length}
              editableSelectedCount={editableSelectedKeys.length}
              activeSelectedCount={activeSelectedIds.length}
              inactiveSelectedCount={inactiveSelectedIds.length}
              canBatchEdit={Boolean(
                catalog.data?.accountGroups && props.onBatchUpdateKeys,
              )}
              locked={locked}
              busy={busy}
              onSelectAllInvalid={() => {
                const next = new Set(selectedIds);
                for (const item of allKeys) {
                  const st = accessKeyStatus(item);
                  if (st === "expired" || st === "revoked") next.add(item.id);
                }
                setSelectedIds(next);
              }}
              onSelectAllFiltered={() => {
                const next = new Set(selectedIds);
                for (const item of rows) next.add(item.id);
                setSelectedIds(next);
              }}
              onClearSelection={() => setSelectedIds(new Set())}
              onOpenBatchEdit={() => setBatchModal("edit")}
              onBatchDisable={() =>
                void runBatchLifecycle(activeSelectedIds, "disable")
              }
              onBatchEnable={() =>
                void runBatchLifecycle(inactiveSelectedIds, "enable")
              }
              onOpenBatchDelete={() => setBatchModal("delete")}
              t={t}
            />
          }
          currentPage={currentPage}
          pageCount={pageCount}
          pageSize={pageSize}
          navLabel={t("密钥分页", "Keys pagination")}
          loading={busy}
          showPager={rows.length > 0}
          onPageChange={setPage}
          t={t}
        />
      )}

      {catalog.loading && !catalog.data ? (
        <div role="status">
          <EmptyState title={t("正在读取密钥…", "Loading keys…")} />
        </div>
      ) : rows.length === 0 ? (
        <div role="status">
          <EmptyState
            title={
              catalog.error && !catalog.data
                ? t("密钥列表不可用", "Key list unavailable")
                : query || status !== "all"
                  ? t("没有匹配的密钥", "No matching keys")
                  : t("暂无 API Key", "No API Keys yet")
            }
          />
        </div>
      ) : (
        <div ref={ledgerFrameRef} className="nt-key-ledger-scroll">
          <AccessKeyLedger
            keys={pageRows}
            catalog={catalog.data!}
            locked={locked}
            selectedIds={selectedIds}
            rowHeightPx={rowHeightPx}
            isFullPage={isFullPage}
            onToggleRow={toggleRow}
            onTogglePage={togglePage}
            onAction={setPending}
            onEdit={setEditingKey}
            onBills={setBillingKey}
            onCopy={props.onCopyKey}
            t={t}
          />
        </div>
      )}

      {billingKey ? (
        <AccessKeyCashDialog
          accessKey={billingKey}
          onClose={() => setBillingKey(null)}
          t={t}
        />
      ) : null}
      <AccessKeyDialog
        {...props}
        open={creating}
        onClose={() => {
          setCreating(false);
          onDismissSecret();
        }}
        returnFocusRef={createButton}
        apiBaseUrl={apiBaseUrl}
        revealedSecret={pending ? null : revealedSecret}
      />
      <AccessKeyConfirmDialog
        pending={pending}
        busy={busy || editorLocked}
        error={catalog.error}
        onClose={() => setPending(null)}
        onConfirm={() => {
          if (!pending || busy || editorLocked) return;
          void (
            pending.kind === "rotate"
              ? props.onRotateKey(pending.key.id)
              : props.onKeyLifecycle(pending.key.id, pending.kind)
          ).then((ok) => {
            if (ok) setPending(null);
          });
        }}
        t={t}
      />
      <AccessKeyBatchDeleteDialog
        open={batchModal === "delete"}
        keys={selectedKeys}
        busy={busy || editorLocked}
        error={catalog.error}
        onKeepInvalidOnly={() => {
          const invalidOnly = selectedKeys
            .filter((item) => {
              const st = accessKeyStatus(item);
              return st === "expired" || st === "revoked";
            })
            .map((item) => item.id);
          setSelectedIds(new Set(invalidOnly));
          if (invalidOnly.length === 0) setBatchModal(null);
        }}
        onClose={() => setBatchModal(null)}
        onConfirm={() => {
          void runBatchDelete();
        }}
        t={t}
      />
      {batchModal === "edit" && catalog.data ? (
        <AccessKeyBatchEditDialog
          open
          keys={editableSelectedKeys}
          skippedRevokedCount={selectedKeys.length - editableSelectedKeys.length}
          catalog={catalog.data}
          busy={busy || editorLocked}
          error={catalog.error}
          onClose={() => setBatchModal(null)}
          onSave={runBatchEdit}
          t={t}
        />
      ) : null}
      {editingKey && catalog.data ? (
        <AccessKeyEditDialog
          key={editingKey.id}
          accessKey={editingKey}
          catalog={catalog.data}
          busy={busy || editorLocked}
          error={catalog.error}
          onClose={() => setEditingKey(null)}
          onSave={props.onUpdateKey}
          t={t}
        />
      ) : null}
    </section>
  );
}
