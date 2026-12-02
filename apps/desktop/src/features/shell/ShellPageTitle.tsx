// Keep the titlebar heading crisp and single-segment like Loom; category tabs live in the subheader bar.
export function ShellPageTitle({ title }: { title: string; settings?: boolean }) {
  return (
    <h1 className="nt-page-title">
      <span aria-current="page">{title}</span>
    </h1>
  );
}
