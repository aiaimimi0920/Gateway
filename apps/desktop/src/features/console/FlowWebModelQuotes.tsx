import { Badge, Button, Field, Notice, Select } from "@neuro/ui";
import { useState } from "react";
import type { FlowModelCatalog, FlowVideoSpec } from "../../api/contracts/credentials";

type Translate = (zh: string, en: string) => string;
type Filters = { mode: string; seconds: string; resolution: string; orientation: string };
const empty: Filters = { mode: "", seconds: "", resolution: "", orientation: "" };

function modeLabel(mode: FlowVideoSpec["mode"], t: Translate) {
  return {
    text: t("文生视频", "Text to video"),
    first_frame: t("首帧", "First frame"),
    first_last_frame: t("首尾帧", "First and last frames"),
    reference: t("参考图", "Reference images"),
    extend: t("延长", "Extend"),
    edit: t("编辑", "Edit"),
    upscale: t("放大", "Upscale"),
  }[mode];
}

function orientationLabel(value: string, t: Translate) {
  return value === "portrait" ? t("竖屏", "Portrait") : t("横屏", "Landscape");
}

function matches(spec: FlowVideoSpec | undefined, filter: Filters) {
  return (!filter.mode || filter.mode === spec?.mode)
    && (!filter.seconds || filter.seconds === String(spec?.durationSeconds))
    && (!filter.resolution || filter.resolution === spec?.resolution)
    && (!filter.orientation || spec?.orientations.some(value => value === filter.orientation));
}

function VideoFilters({ specs, filter, change, t }: {
  specs: FlowVideoSpec[];
  filter: Filters;
  change: (next: Filters) => void;
  t: Translate;
}) {
  const modes = [...new Set(specs.map(s => s.mode))];
  const durations = [...new Set(specs.flatMap(s => s.durationSeconds === undefined ? [] : [s.durationSeconds]))]
    .sort((a, b) => a - b);
  const resolutions = ["360p", "720p", "1080p", "4K"].filter(value => specs.some(s => s.resolution === value));
  const orientations = [...new Set(specs.flatMap(s => s.orientations))];
  const field = (key: keyof Filters, label: string, options: [string, string][]) =>
    <Field label={label}>
      <Select compact aria-label={label} value={filter[key]}
        onChange={e => change({ ...filter, [key]: e.target.value })}>
        <option value="">{t("不限", "Any")}</option>
        {options.map(([value, name]) => <option key={value} value={value}>{name}</option>)}
      </Select>
    </Field>;
  return <div className="nt-flow-filter-grid">
    {field("mode", t("模式", "Mode"), modes.map(m => [m, modeLabel(m, t)]))}
    {durations.length ? field("seconds", t("时长", "Duration"),
      durations.map(s => [String(s), s + t(" 秒", " s")])) : null}
    {field("resolution", t("分辨率", "Resolution"), resolutions.map(r => [r, r]))}
    {field("orientation", t("方向", "Orientation"), orientations.map(o => [o, orientationLabel(o, t)]))}
  </div>;
}

function specLabel(spec: FlowVideoSpec, t: Translate) {
  return [
    modeLabel(spec.mode, t),
    spec.durationSeconds && spec.durationSeconds + t(" 秒", " s"),
    spec.resolution,
    spec.orientations.map(o => orientationLabel(o, t)).join(" / "),
  ].filter(Boolean).join(" · ");
}

export function FlowWebModelQuotes({ data, t }: { data: FlowModelCatalog; t: Translate }) {
  const [familyIndex, setFamilyIndex] = useState(0);
  const [filter, change] = useState(empty);
  const family = data.families[familyIndex];
  const specs = family.kind === "video" ? family.variants.flatMap(v => v.videoSpec ? [v.videoSpec] : []) : [];
  const variants = family.variants.filter(v => matches(v.videoSpec, filter));
  const label = t("模型系列", "Model family");
  return <>
    <div className="nt-flow-quotes-head">
      <Field label={label}>
        <Select compact aria-label={label} value={String(familyIndex)} onChange={event => {
          setFamilyIndex(Number(event.target.value));
          change(empty);
        }}>
          {data.families.map((row, i) => <option key={i} value={String(i)}>
            {row.kind === "image" ? t("图片", "Image") : t("视频", "Video")} · {row.title}
          </option>)}
        </Select>
      </Field>
      <Badge>{t("可用积分", "Available credits")} · {data.available}</Badge>
    </div>
    {family.enabled !== true ? <Notice>{family.enabled === false
      ? t("官网目录标记为未启用。", "Disabled in the catalog.")
      : t("官网未标明是否启用。", "Availability not specified.")}</Notice> : null}
    {specs.length ? <VideoFilters specs={specs} filter={filter} change={change} t={t} /> : null}
    <div className="nt-flow-quote-table">
      <div className="nt-test-case-heading">
        <strong>{specs.length
          ? `${t("匹配规格", "Matching variants")} · ${variants.length} / ${family.variants.length}`
          : `${t("包含规格", "Variants")} · ${family.variants.length}`}</strong>
        {specs.length && Object.values(filter).some(Boolean) ? (
          <Button compact variant="quiet" onClick={() => change(empty)}>{t("清空筛选", "Clear filters")}</Button>
        ) : null}
        <small>{t("目录估算报价", "Catalog estimates")}</small>
      </div>
      {!variants.length ? <Notice>{t("没有完全匹配的规格，请调整筛选条件。", "No exact match. Adjust the filters.")}</Notice> : null}
      {variants.map(variant => (
        <div key={variant.id} className="nt-flow-quote-row">
          <div>
            <strong style={{ fontFamily: "var(--nt-font-mono)" }}>{variant.id}</strong>
            {variant.videoSpec ? <small>{specLabel(variant.videoSpec, t)}</small> : family.kind === "video"
              ? <small>{t("此规格没有可确认的视频参数。", "Video parameters unavailable for this variant.")}</small> : null}
          </div>
          <span className="nt-flow-quote-badge" data-missing={variant.credits === undefined}>
            {variant.credits !== undefined ? `${variant.credits} ${t("积分", "credits")}` : t("未提供", "Not listed")}
          </span>
        </div>
      ))}
    </div>
  </>;
}
