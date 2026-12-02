import { Field } from "@neuro/ui";
import type { ComponentProps } from "react";
import type { CatalogWorkflow } from "./providerCatalogWorkflow";

export type CatalogFieldsProps = {
  t(zh: string, en: string): string;
  workflow: CatalogWorkflow;
  update(patch: Partial<CatalogWorkflow>): void;
  locked: boolean;
};

export function CatalogField({
  name,
  children,
  wide = false,
  sub = false,
  branch,
  mono = false,
}: {
  name: string;
  children: ComponentProps<typeof Field>["children"];
  wide?: boolean;
  sub?: boolean;
  branch?: "├─" | "└─";
  mono?: boolean;
}) {
  const classes = [
    "nt-catalog-sheet-row",
    wide ? "nt-catalog-field--wide" : "",
    sub ? "nt-catalog-sheet-row--sub" : "",
    mono ? "nt-dlg-ctrl--mono" : "",
  ]
    .filter(Boolean)
    .join(" ");

  return (
    <div className={classes} data-branch={branch}>
      <Field label={name}>{children}</Field>
    </div>
  );
}
