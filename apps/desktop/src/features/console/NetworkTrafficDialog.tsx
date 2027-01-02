import { useEffect, useMemo, useState } from "react";
import { Button, Dialog, Notice, PopupSelect, SegmentedControl } from "@neuro/ui";
import type { TranslateFn } from "./operations-contracts";
import {
  bytes, clientRatio, label, percent, ratio, selectTraffic, useTraffic,
  type Dimension, type Filters, type Summary, type Totals,
} from "./networkTraffic";
import "./NetworkTrafficDialog.css";

type Props = { t: TranslateFn };
const empty: Filters = { provider: "", model: "", protocol: "" };

export function NetworkTrafficDialog({ t }: Props) {
  const [open, setOpen] = useState(false);
  if (new URLSearchParams(window.location.search).get("operationsDemo") === "1") return null;
  const title = t("网络流量", "Network traffic");
  return <Dialog open={open} onOpenChange={setOpen} title={title} closeLabel={t("关闭", "Close")}
    className="nt-operations-drawer nt-traffic-drawer"
    trigger={<button type="button" className="u-dot-btn u-dot-btn--bar">{title}</button>}>
    {open && <Report t={t} />}
  </Dialog>;
}

function Report({ t }: Props) {
  const [hours, setHours] = useState("24");
  const [revision, refresh] = useState(0);
  const { viewer, data, loading } = useTraffic(hours, revision);
  return <section className="nt-traffic" aria-label={t("网络流量统计", "Network traffic report")}>
    <div className="nt-traffic-tools">
      <SegmentedControl name="traffic-window" hideLabel label={t("最近", "Last")}
        value={hours} onValueChange={setHours} options={[
          { value: "1", label: t("1 小时", "1 hour") },
          { value: "24", label: t("24 小时", "24 hours") },
          { value: "168", label: t("7 天", "7 days") },
          { value: "720", label: t("30 天", "30 days") },
        ]} />
      <Button compact disabled={loading} onClick={() => refresh(v => v + 1)}>{t("刷新", "Refresh")}</Button>
    </div>
    {loading && <span role="status">{t("正在汇总流量…", "Loading traffic…")}</span>}
    {!loading && !data && <Notice tone="danger">{t("无法读取流量统计，请检查管理权限和网关版本。", "Cannot read traffic. Check management access and the gateway version.")}</Notice>}
    <Breakdown t={t} data={data} viewer={viewer} />
    <p>{t("按请求开始时间汇总已结束的审计。仅计 HTTP 实体和 WebSocket 数据帧载荷，不含请求头、握手、TCP 或 TLS 开销。账单请以云服务商为准。",
      "Settled audits are grouped by request start. Counts cover HTTP bodies and WebSocket data payloads. Headers, handshakes, TCP and TLS are excluded. Use provider billing for charges.")}</p>
  </section>;
}

function Breakdown({ t, data, viewer }: Props & { data?: Summary; viewer: symbol }) {
  const [filters, setFilters] = useState(empty);
  const [group, setGroup] = useState<Dimension | "time">("time");
  // Keep the comparison across refreshes and time windows only within this session.
  useEffect(() => {
    setFilters(empty);
    setGroup("time");
  }, [viewer]);
  const { sum, breakdown } = useMemo(() => selectTraffic(data?.rows ?? [], filters, group), [data, filters, group]);
  if (!data) return null;
  const dimensions: [Dimension, string, string][] = [
    ["provider", t("服务商", "Provider"), t("全部服务商", "All providers")],
    ["model", t("模型", "Model"), t("全部模型", "All models")],
    ["protocol", t("客户端 → 上游", "Client → upstream"), t("全部传输方式", "All transports")],
  ];
  const byTime = group === "time";
  const bucket = data.bucketSeconds === 300 ? t("每 5 分钟", "5 min")
    : data.bucketSeconds === 3600 ? t("每小时", "Hourly") : t("每日", "Daily");
  const heading = byTime ? bucket + " · UTC" : dimensions.find(([d]) => d === group)?.[1];
  const peak = Math.max(1, ...breakdown.map(row => row.upstreamRequestWireBytes));
  const stamp = (name: string) => new Date(Number(name) * 1000).toISOString()
    .slice(5, data.bucketSeconds === 86400 ? 10 : 16).replace("T", " ");
  if (!data.rows.length) return <p>{t("此时间段没有已结束的请求。", "No settled requests in this window.")}</p>;
  return <>
    {data.truncated && <Notice tone="danger">{t("分组超过 2,048 条，仅显示部分数据。请缩短时间范围。", "More than 2,048 groups. Totals are partial. Select a shorter window.")}</Notice>}
    <div className="nt-traffic-filters">
      {dimensions.map(([key, title, all]) => {
        const values = Array.from(new Set(data.rows.map(row => label(row, key)).filter(Boolean))).sort();
        const current = filters[key];
        // The popup reserves "" for its placeholder. Prefix every key, including
        // the unfiltered choice, so a real provider or model can be named "all".
        return <PopupSelect key={key} aria-label={title} title={current || all}
          value={"=" + current} displayValue={current || all}
          onValueChange={(value: string) => setFilters(prev => ({ ...prev, [key]: value.slice(1) }))}
          options={[{ value: "=", label: all }, ...values.map(value => ({
            value: "=" + value, textValue: value,
            label: <span className="nt-traffic-option">{value}</span>,
          }))]} />;
      })}
    </div>
    {!breakdown.length ? <div className="nt-traffic-tools">
      {t("没有符合条件的请求。", "No matching requests.")}
      <Button compact onClick={() => setFilters(empty)}>{t("清除筛选", "Clear filters")}</Button>
    </div> : <>
      <TotalsStrip t={t} sum={sum} />
      <div className="nt-traffic-tools">
        <SegmentedControl name="traffic-group" hideLabel label={t("分组", "Group by")}
          value={group} onValueChange={setGroup} options={[
            { value: "time", label: t("时间", "Time") },
            ...dimensions.map(([value, name]) => ({ value, label: value === "protocol" ? t("传输", "Transport") : name })),
          ]} />
        {Object.values(filters).some(Boolean) &&
          <Button compact onClick={() => setFilters(empty)}>{t("清除筛选", "Clear filters")}</Button>}
      </div>
      <div className="nt-traffic-scroll" tabIndex={0} role="region" aria-label={t("分组明细", "Breakdown")}>
        <table>
          <thead><tr>
            <th scope="col">{heading}</th>
            <th scope="col">{t("请求", "Requests")}</th>
            <th scope="col">{t("客户端上传", "Client upload")}</th>
            <th scope="col">{t("客户端下载", "Client download")}</th>
            <th scope="col">{t("上游发送", "To origin")}</th>
            <th scope="col">{t("上游接收", "From origin")}</th>
            <th scope="col">{t("压缩节省", "Compression")}</th>
            <th scope="col">{t("续接率", "Continued")}</th>
          </tr></thead>
          <tbody>{breakdown.map(row => <tr key={row.name}>
            <th scope="row">{byTime ? stamp(row.name) : row.name}</th>
            <td>{row.requests.toLocaleString()}</td>
            <td title={row.clientRequestWireBytes.toLocaleString() + " B"}>{bytes(row.clientRequestWireBytes)}</td>
            <td title={row.clientResponseWireBytes.toLocaleString() + " B"}>{bytes(row.clientResponseWireBytes)}</td>
            <td title={row.upstreamRequestWireBytes.toLocaleString() + " B"}>
              {bytes(row.upstreamRequestWireBytes)}
              <span className="nt-traffic-bar" style={{ width: (100 * row.upstreamRequestWireBytes / peak) + "%" }} />
            </td>
            <td title={row.upstreamResponseWireBytes.toLocaleString() + " B"}>{bytes(row.upstreamResponseWireBytes)}</td>
            <td>{ratio(row)}</td>
            <td>{percent(row.incremental, row.responses)}</td>
          </tr>)}</tbody>
        </table>
      </div>
      <p>{t("压缩节省按上游请求压缩前后总字节计算。续接率为已向上游发送的 Responses 创建请求中携带上一轮 ID 的比例。每次尝试分别计入上游，客户端流量只归入最后一次尝试。",
        "Compression compares total request bytes before and after encoding. Continuation counts forwarded Responses creates with a previous ID. All attempts count upstream. Client bytes belong to the last attempt.")}</p>
    </>}
  </>;
}

function TotalsStrip({ t, sum }: Props & { sum: Totals }) {
  const directions: [string, number][] = [
    [t("客户端 → 网关", "Client → gateway"), sum.clientRequestWireBytes],
    [t("网关 → 上游", "Gateway → origin"), sum.upstreamRequestWireBytes],
    [t("上游 → 网关", "Origin → gateway"), sum.upstreamResponseWireBytes],
    [t("网关 → 客户端", "Gateway → client"), sum.clientResponseWireBytes],
  ];
  return <>
    {(sum.incomplete > 0 || sum.unmeasured > 0) && <Notice tone="warning">
      {t("计量不完整", "Partial coverage")} {sum.incomplete} · {t("尚无计量", "Unmeasured")} {sum.unmeasured}
    </Notice>}
    <dl className="nt-traffic-directions">
      {directions.map(([name, value]) => <div key={name}>
        <dt>{name}</dt><dd title={value.toLocaleString() + " B"}>{bytes(value)}</dd>
      </div>)}
    </dl>
    <Egress t={t} sum={sum} />
    <div className="nt-traffic-totals">
      <span>{t("解码后输入", "Decoded input")} <b>{bytes(sum.clientRequestDecodedBytes)}</b></span>
      <span>{t("客户端压缩节省", "Client upload savings")} <b>{clientRatio(sum)}</b></span>
      <span>{t("上游压缩前", "Before encoding")} <b>{bytes(sum.upstreamRequestDecodedBytes)}</b></span>
      <span>{t("上游压缩节省", "Upload savings")} <b>{ratio(sum)}</b></span>
      <span>{t("增量续接", "Continued")} <b>{percent(sum.incremental, sum.responses)}</b> ({sum.incremental}/{sum.responses})</span>
      <span>{t("其中网关自动续接", "Automatic continuations")} <b>{sum.automatic.toLocaleString()}</b></span>
      <span>{t("上游尝试", "Attempts")} <b>{sum.attempts.toLocaleString()}</b></span>
      <span>Zstd <b>{sum.zstd.toLocaleString()}</b> · {(sum.compressionUs / 1000).toFixed(1)} ms</span>
    </div>
    <p>{t("已计量请求", "Measured requests")} {sum.requests.toLocaleString()} · {t("失败", "Failed")} {sum.failed}
      {" · "}{t("取消", "Cancelled")} {sum.cancelled} · {t("流中断", "Partial streams")} {sum.partial}</p>
  </>;
}

function Egress({ sum, t }: Props & { sum: Totals }) {
  const upstream = sum.upstreamRequestWireBytes;
  const client = sum.clientResponseWireBytes;
  const outbound = upstream + client;
  if (outbound === 0) return null;
  return <section className="nt-traffic-egress" aria-label={t("应用层出站构成", "Application egress breakdown")}>
    <div className="nt-traffic-tools">
      <strong title={outbound.toLocaleString() + " B"}>{t("应用层出站", "Application egress")} {bytes(outbound)}</strong>
      <span>{t("上游上传", "To origin")} {percent(upstream, outbound)}</span>
      <span>{t("客户端下载", "To client")} {percent(client, outbound)}</span>
    </div>
    <div className="nt-traffic-split" aria-hidden="true">
      <span style={{ width: (100 * upstream / outbound) + "%" }} />
    </div>
    <p>{t("仅加总网关向上游和客户端发送的载荷。未区分内外网，也未重复计入本机代理转发。",
      "Counts payloads sent to providers and clients. Includes private destinations. Local proxy forwarding is counted once.")}</p>
  </section>;
}
