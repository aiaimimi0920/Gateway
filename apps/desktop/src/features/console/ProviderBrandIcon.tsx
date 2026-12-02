import type { ReactNode } from "react";
import { NvidiaBrandIcon } from "./NvidiaBrandIcon";
import { providerBrandAssets } from "./providerBrandAssets";
import "./ProviderBrandIcon.css";

type Props = {
  iconKey: string;
  fallback: string;
  title?: string;
  size?: "xs" | "sm" | "md";
  /** Render fallback monogram via CSS ::before so parent button textContent stays pure. */
  cssFallback?: boolean;
};

function renderVectorMark(iconKey: string): ReactNode | null {
  switch (iconKey) {
    case "nvidia":
      return <NvidiaBrandIcon />;
    case "antigravity":
      return (
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.1">
          <path d="M12 3 4 19h4.5l3.5-7.5L15.5 19H20L12 3Z" />
        </svg>
      );
    case "aws":
      return (
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2">
          <path d="M12 2 3 7v10l9 5 9-5V7l-9-5Z" />
          <path d="M3 7l9 5 9-5M12 12v10" />
        </svg>
      );
    case "cloudflare":
      return (
        <svg viewBox="0 0 24 24" fill="currentColor">
          <path d="M17.5 18H6.8a4.3 4.3 0 0 1-.5-8.57A6 6 0 0 1 18 10.5a3.75 3.75 0 0 1-.5 7.5Z" />
        </svg>
      );
    case "sap":
      return (
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.2">
          <rect x="3" y="5" width="18" height="14" rx="3" />
          <path d="M8 15l4-6 4 6" />
        </svg>
      );
    case "custom-api":
      return (
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2">
          <path d="m7 8-4 4 4 4M17 8l4 4-4 4M14 4l-4 16" />
        </svg>
      );
    default:
      return null;
  }
}

/** Decorative beside the provider name; no remote URLs or user-supplied SVG. */
export function ProviderBrandIcon({
  iconKey,
  fallback,
  title,
  size = "md",
  cssFallback = false,
}: Props) {
  const asset = providerBrandAssets.get(iconKey);
  const vectorMark = asset ? null : renderVectorMark(iconKey);
  const sizeClass = size === "md" ? "" : ` nt-provider-card__icon--size-${size}`;
  const px = size === "xs" ? 12 : size === "sm" ? 14 : 28;
  const showMonogramAttr = !asset && !vectorMark && cssFallback ? fallback : undefined;

  return (
    <span
      className={`nt-provider-card__icon nt-provider-card__icon--${iconKey}${asset ? " nt-provider-card__icon--trademark" : ""}${vectorMark ? " nt-provider-card__icon--vector" : ""}${sizeClass}`}
      data-provider-icon={iconKey}
      data-monogram={showMonogramAttr}
      title={title}
      aria-hidden="true"
    >
      {asset ? (
        <img
          className="nt-provider-brand-icon"
          src={asset}
          alt=""
          width={px}
          height={px}
          draggable={false}
        />
      ) : (
        vectorMark ?? (cssFallback ? null : fallback)
      )}
    </span>
  );
}
