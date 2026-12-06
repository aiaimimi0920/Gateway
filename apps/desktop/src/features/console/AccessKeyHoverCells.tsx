import * as Tooltip from "@radix-ui/react-tooltip";
import { useState, type ReactNode } from "react";
import type { ConsoleAccessKey } from "../../api/contracts";
import { AccessKeyCopyButton } from "./AccessKeyCopyButton";
import type { AccessKeyStatus } from "./accessKeyPresentation";
import type { TranslateFn } from "./accessKeysTypes";
import { formatRecentKeyUse, formatTimestamp } from "./accessWorkspaceFormatting";

function portalContainer(): HTMLElement | undefined {
  if (typeof document === "undefined") return undefined;
  return (
    document.querySelector<HTMLElement>(".neuro-root > .n-portal-host") ??
    document.querySelector<HTMLElement>(".neuro-root") ??
    undefined
  );
}

/** Lazy-mounts Radix portal content only while hovered/focused to keep full-page tables fast. */
function KeyHoverTip({
  trigger,
  renderDetail,
}: {
  trigger: ReactNode;
  renderDetail: () => ReactNode;
}) {
  const [open, setOpen] = useState(false);
  return (
    <Tooltip.Root open={open} onOpenChange={setOpen}>
      <Tooltip.Trigger asChild>{trigger}</Tooltip.Trigger>
      {open && (
        <Tooltip.Portal container={portalContainer()}>
          <Tooltip.Content
            className="nt-key-hover-card"
            side="top"
            align="start"
            sideOffset={6}
            collisionPadding={12}
          >
            {renderDetail()}
            <Tooltip.Arrow className="nt-key-hover-arrow" width={10} height={5} />
          </Tooltip.Content>
        </Tooltip.Portal>
      )}
    </Tooltip.Root>
  );
}

export function AccessKeyNameCell({
  accessKey,
  status,
  bundles,
  locked,
  onCopy,
  t,
}: {
  accessKey: ConsoleAccessKey;
  status: AccessKeyStatus;
  bundles: string[] | undefined;
  locked: boolean;
  onCopy: () => Promise<boolean>;
  t: TranslateFn;
}) {
  return (
    <div className="nt-key-inline-name">
      <KeyHoverTip
        trigger={
          <strong className="nt-key-name-trigger" tabIndex={0}>
            {accessKey.displayName}
          </strong>
        }
        renderDetail={() => (
          <div className="nt-key-hover-body">
            <strong>{accessKey.displayName}</strong>
            <dl className="nt-key-hover-dl">
              <div>
                <dt>{t("密钥前缀", "Prefix")}</dt>
                <dd>
                  <code>{accessKey.publicKeyPrefix}••••••</code>
                </dd>
              </div>
              <div>
                <dt>{t("密钥 ID", "Key ID")}</dt>
                <dd>
                  <code>{accessKey.id}</code>
                </dd>
              </div>
              <div>
                <dt>{t("创建时间", "Created")}</dt>
                <dd>{formatTimestamp(accessKey.createdAt)}</dd>
              </div>
              {bundles && bundles.length > 0 ? (
                <div>
                  <dt>{t("权益包", "Bundles")}</dt>
                  <dd>{bundles.join(" · ")}</dd>
                </div>
              ) : null}
            </dl>
          </div>
        )}
      />
      <span className="nt-key-prefix-inline">
        {accessKey.publicKeyPrefix}…
      </span>
      {status === "active" ? (
        <AccessKeyCopyButton t={t} disabled={locked} onCopy={onCopy} />
      ) : null}
    </div>
  );
}

function shortExpiryBadge(expiresAt: string): string | null {
  const date = new Date(expiresAt);
  if (Number.isNaN(date.getTime())) return null;
  const pad = (part: number) => String(part).padStart(2, "0");
  return `${pad(date.getMonth() + 1)}/${pad(date.getDate())}`;
}

export function AccessKeyUsageCell({
  accessKey,
  status,
  t,
}: {
  accessKey: ConsoleAccessKey;
  status: AccessKeyStatus;
  t: TranslateFn;
}) {
  const recentLabel = accessKey.lastUsedAt
    ? formatRecentKeyUse(accessKey.lastUsedAt)
    : t("未使用", "Unused");
  const expShort =
    status === "active" && accessKey.expiresAt
      ? shortExpiryBadge(accessKey.expiresAt)
      : null;

  return (
    <KeyHoverTip
      trigger={
        <span
          className={`nt-key-usage-inline${accessKey.lastUsedAt ? "" : " is-unused"}`}
          tabIndex={0}
        >
          <span>{recentLabel}</span>
          {expShort ? (
            <small className="nt-key-exp-pill">
              {t(`${expShort} 到期`, `exp ${expShort}`)}
            </small>
          ) : null}
        </span>
      }
      renderDetail={() => (
        <div className="nt-key-hover-body">
          <dl className="nt-key-hover-dl">
            <div>
              <dt>{t("最近调用", "Last used")}</dt>
              <dd>
                {accessKey.lastUsedAt
                  ? formatTimestamp(accessKey.lastUsedAt)
                  : t("从未调用", "Never used")}
              </dd>
            </div>
            <div>
              <dt>{t("有效期", "Expires")}</dt>
              <dd>
                {accessKey.expiresAt
                  ? formatTimestamp(accessKey.expiresAt)
                  : t("永久", "Never")}
              </dd>
            </div>
            <div>
              <dt>{t("创建时间", "Created")}</dt>
              <dd>{formatTimestamp(accessKey.createdAt)}</dd>
            </div>
            {accessKey.revokedAt ? (
              <div className="is-danger">
                <dt>{t("吊销时间", "Revoked")}</dt>
                <dd>{formatTimestamp(accessKey.revokedAt)}</dd>
              </div>
            ) : null}
          </dl>
        </div>
      )}
    />
  );
}

export function AccessKeyGroupsCell({
  unboundLegacy,
  label,
  t,
}: {
  unboundLegacy: boolean;
  label: string;
  t: TranslateFn;
}) {
  if (!unboundLegacy) {
    return (
      <span className="nt-key-group-label" title={label}>
        {label}
      </span>
    );
  }
  return (
    <KeyHoverTip
      trigger={
        <span className="nt-key-group-label is-unbound" tabIndex={0}>
          {label}
        </span>
      }
      renderDetail={() => (
        <div className="nt-key-hover-body">
          <span>
            {t(
              "历史旧版密钥尚未绑定具体权益组；可点击编辑或勾选后使用「批量编辑」统一绑定。",
              "Legacy key without bound entitlement groups; use Edit or Batch Edit to bind groups.",
            )}
          </span>
        </div>
      )}
    />
  );
}
