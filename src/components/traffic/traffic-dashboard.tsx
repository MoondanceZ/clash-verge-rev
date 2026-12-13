import { useEffect, useState } from 'react'

import {
  TrafficRankings,
  add,
  bytes,
  type Day,
  type Hosts,
  type Usage,
} from './traffic-rankings'
import './traffic.css'

type RecordDay = {
  proxy: Day
  direct: Day
  proxyHosts?: Hosts
  directHosts?: Hosts
  unclassified?: Usage
}
type Status = {
  dates?: string[]
  existing?: boolean
  at: number
  active: number
  message: string
}
export type ReadUsage = (name: string) => Promise<unknown>

const dateKey = (time: number) => new Date(time).toISOString().slice(0, 10)
const today = () => dateKey(Date.now() + 8 * 3600000)
const shift = (date: string, days: number) =>
  dateKey(Date.parse(date) + days * 86400000)

// Keep only UI choices across route unmounts. Relative dates are recalculated on return.
let lastFilters:
  | { range: string; route: string; from: string; to: string }
  | undefined

function sum(day: Day, extra?: Usage) {
  let upload = extra?.upload ?? 0
  let download = extra?.download ?? 0
  for (const item of Object.values(day)) {
    upload += item.upload
    download += item.download
  }
  return { upload, download, total: upload + download }
}

export function TrafficDashboard({
  read,
  diagnostics = false,
}: {
  read: ReadUsage
  diagnostics?: boolean
}) {
  const [now, setNow] = useState(Date.now)
  const [range, setRange] = useState(() => lastFilters?.range ?? '今天')
  const [route, setRoute] = useState(() => lastFilters?.route ?? '仅代理')
  const [from, setFrom] = useState(() => lastFilters?.from ?? today())
  const [to, setTo] = useState(() => lastFilters?.to ?? today())
  useEffect(() => {
    lastFilters = { range, route, from, to }
  }, [range, route, from, to])
  const [status, setStatus] = useState<Status>()
  const [data, setData] = useState<Record<string, RecordDay>>({})
  const [issue, setIssue] = useState('')
  const current = today()
  const end =
    range === '自定义' ? to : range === '昨天' ? shift(current, -1) : current
  const start =
    range === '自定义'
      ? from
      : range === '本月'
        ? `${current.slice(0, 8)}01`
        : range === '近 7 天'
          ? shift(end, -6)
          : range === '近 30 天'
            ? shift(end, -29)
            : end
  const valid =
    !!start && !!end && start <= end && end <= current && start >= '2000-01-01'
  const listScope = [route, start, end].join('/')
  const chartStart = valid && start === end ? shift(end, -6) : start

  useEffect(() => {
    let disposed = false
    let timer: number
    const days: Record<string, RecordDay> = {}
    async function refresh() {
      try {
        const state = (await read('status')) as Status | undefined
        const keys =
          state?.dates ??
          Array.from({ length: 7 }, (_, i) => shift(current, -i))
        for (const key of keys) {
          if (disposed) return
          if (
            !valid ||
            key < chartStart ||
            key > end ||
            (days[key] && key !== current)
          )
            continue
          const entry = (await read(key)) as RecordDay | Day | undefined
          if (entry)
            days[key] =
              'proxy' in entry && 'direct' in entry
                ? (entry as RecordDay)
                : { proxy: entry as Day, direct: {} }
        }
        if (disposed) return
        setStatus(state)
        setData({ ...days })
        setIssue('')
      } catch {
        if (!disposed) setIssue('无法读取本机统计文件')
      } finally {
        if (!disposed) {
          setNow(Date.now())
          timer = window.setTimeout(refresh, 2000)
        }
      }
    }
    void refresh()
    return () => {
      disposed = true
      window.clearTimeout(timer)
    }
  }, [read, current, chartStart, end, valid])

  const message =
    issue ||
    (!status || now - status.at > 9000 ? '等待后台采集' : status.message)
  const merge = (day: RecordDay, apps: Day, hosts?: Hosts) => {
    for (const kind of ['proxy', 'direct'] as const) {
      if (
        (route === '仅代理' && kind === 'direct') ||
        (route === '仅直连' && kind === 'proxy')
      )
        continue
      for (const [name, usage] of Object.entries(day[kind]))
        add(apps, name, usage)
      if (!hosts) continue
      const source = kind === 'proxy' ? day.proxyHosts : day.directHosts
      for (const [app, destinations] of Object.entries(source ?? {})) {
        hosts[app] ??= Object.create(null)
        const group = hosts[app]
        for (const [host, usage] of Object.entries(destinations))
          add(group, host, usage)
      }
    }
    return apps
  }
  const apps: Day = Object.create(null)
  const hosts: Hosts = Object.create(null)
  const keys = Object.keys(data).filter(
    (key) => valid && key >= start && key <= end,
  )
  for (const key of keys) merge(data[key], apps, hosts)
  const unclassified = { upload: 0, download: 0 }
  for (const key of keys) {
    const extra = data[key].unclassified
    if (!extra) continue
    unclassified.upload += extra.upload
    unclassified.download += extra.download
  }
  const all = route === '全部流量'
  const totals = sum(apps, all ? unclassified : undefined)
  const count = valid
    ? 1 + (Date.parse(end) - Date.parse(chartStart)) / 86400000
    : 0
  const dates =
    count > 62
      ? keys.sort()
      : Array.from({ length: count }, (_, i) => shift(chartStart, i))
  const week = dates.map((key) => ({
    key,
    ...sum(
      data[key] ? merge(data[key], Object.create(null)) : {},
      all ? data[key]?.unclassified : undefined,
    ),
  }))
  const compact = week.length > 8
  const peak = Math.max(1, ...week.map((item) => item.total))
  const select = (value: string) => {
    setFrom(value)
    setTo(value)
    setRange(
      value === current
        ? '今天'
        : value === shift(current, -1)
          ? '昨天'
          : '自定义',
    )
  }
  const scope =
    route === '仅代理' ? '代理' : route === '仅直连' ? '直连' : '流量'
  const labels = { total: '合计', upload: '上传', download: '下载' } as const
  const live = (
    <span
      title={
        status?.existing
          ? '只读取现用内核的流量，节点和规则仍由原客户端管理'
          : 'Windows 本机命名管道'
      }
      className={message ? 'vt-state warn' : 'vt-state'}
    >
      <i />
      {message || (status?.existing ? '采集中 · 现用内核（只读）' : '采集中')}
    </span>
  )

  if (diagnostics)
    return (
      <section className="vt-page">
        <header>
          <h1>采集状态</h1>
          {live}
        </header>
        <div className="vt-panel vt-info">
          <h2>Clash Verge · Mihomo</h2>
          <dl>
            <dt>连接方式</dt>
            <dd>Windows 本机命名管道 · 只读</dd>
            <dt>当前代理连接</dt>
            <dd>{message ? '—' : status?.active}</dd>
            <dt>最近更新（北京时间）</dt>
            <dd>
              {status
                ? new Date(status.at).toLocaleString('zh-CN', {
                    timeZone: 'Asia/Shanghai',
                  })
                : '—'}
            </dd>
            <dt>本机数据目录</dt>
            <dd>%LOCALAPPDATA%\\ClashVergeTrafficPreview</dd>
          </dl>
          <p>
            关闭或最小化窗口后继续采集。点击托盘图标可重新打开，右键可退出测试版。
          </p>
          <p>
            按内核累计值校准上传和下载。首次连接与重连从当前读数开始，离线用量不补算。
          </p>
          <p>
            按北京时间归入采样当天。本机保存软件名、域名或 IP
            和汇总字节数。未能匹配进程的连接归入“未识别”。
          </p>
        </div>
      </section>
    )

  return (
    <section className="vt-page">
      <header>
        <h1>流量统计</h1>
        {live}
      </header>
      <div className="vt-tools">
        <fieldset className="vt-filters" aria-label="统计时间">
          {['今天', '昨天', '近 7 天', '近 30 天', '本月', '自定义'].map(
            (item) => (
              <button
                type="button"
                key={item}
                aria-pressed={range === item}
                onClick={() => setRange(item)}
              >
                {item}
              </button>
            ),
          )}
        </fieldset>
        <fieldset className="vt-filters" aria-label="流量类型">
          {['全部流量', '仅代理', '仅直连'].map((item) => (
            <button
              type="button"
              key={item}
              aria-pressed={route === item}
              onClick={() => setRoute(item)}
            >
              {item}
            </button>
          ))}
        </fieldset>
      </div>
      <div className="vt-period">
        {range === '自定义' ? (
          <div className="vt-date">
            <input
              type="date"
              aria-label="开始日期"
              min="2000-01-01"
              max={current}
              value={from}
              onChange={(e) => setFrom(e.target.value)}
            />
            至
            <input
              type="date"
              aria-label="结束日期"
              min={from || '2000-01-01'}
              max={current}
              value={to}
              onChange={(e) => setTo(e.target.value)}
            />
          </div>
        ) : (
          <small>{start === end ? start : `${start} 至 ${end}`}</small>
        )}
        <small>
          {valid
            ? `北京时间 · ${keys.length} 天有记录`
            : '请选择有效的起止日期'}
        </small>
      </div>
      <div className="vt-metrics">
        {(['total', 'upload', 'download'] as const).map((key) => (
          <div key={key} className={`vt-panel vt-${key}`}>
            <span>
              <b>{key === 'total' ? '↕' : key === 'upload' ? '↑' : '↓'}</b>
              {scope}
              {labels[key]}
            </span>
            <strong>{keys.length ? bytes(totals[key]) : '—'}</strong>
          </div>
        ))}
      </div>
      {unclassified.upload + unclassified.download > 0 && (
        <div className="vt-reconciled">
          <span>
            未归类　↑ {bytes(unclassified.upload)}　↓{' '}
            {bytes(unclassified.download)}
          </span>
          <small>
            {all
              ? '已计入合计，未分配到应用或地址'
              : '仅计入全部流量，未分配到代理或直连'}
          </small>
        </div>
      )}
      <div className="vt-panel vt-chart">
        <header>
          <h2>{start === end ? '近七天用量' : '每日用量'}</h2>
          <small>
            <i />
            上传
            <i />
            下载
          </small>
        </header>
        <div
          className={compact ? 'vt-bars vt-compact' : 'vt-bars'}
          style={{
            gridTemplateColumns: `repeat(${Math.max(1, week.length)}, minmax(${compact ? 9 : 60}px, 1fr))`,
          }}
        >
          {week.map((item, index) => (
            <button
              type="button"
              key={item.key}
              className={start === end && item.key === end ? 'selected' : ''}
              aria-label={
                item.key +
                (data[item.key] ? ` ${bytes(item.total)}` : ' 无采集记录')
              }
              onClick={() => select(item.key)}
              title={
                data[item.key]
                  ? item.key +
                    '  ↑ ' +
                    bytes(item.upload) +
                    '  ↓ ' +
                    bytes(item.download)
                  : `${item.key} 无采集记录`
              }
            >
              {!compact && (
                <span>{data[item.key] ? bytes(item.total) : '—'}</span>
              )}
              <div>
                <i style={{ height: `${(item.upload / peak) * 100}%` }} />
                <i style={{ height: `${(item.download / peak) * 100}%` }} />
              </div>
              <span
                style={{
                  visibility:
                    compact &&
                    index !== week.length - 1 &&
                    (index % Math.ceil(week.length / 6) !== 0 ||
                      week.length - 1 - index < Math.ceil(week.length / 10))
                      ? 'hidden'
                      : 'visible',
                }}
              >
                {item.key === current
                  ? '今天'
                  : item.key.slice(5).replace('-', '/')}
              </span>
            </button>
          ))}
        </div>
      </div>
      <TrafficRankings
        key={listScope}
        scope={listScope}
        apps={apps}
        hosts={hosts}
        empty={
          issue ||
          (!valid
            ? '日期范围无效'
            : keys.length
              ? '所选时段暂无该类流量'
              : '所选时段没有采集记录')
        }
      />
      <footer>
        全部流量按内核增量校准。未能确定线路的短连接等用量列为“未归类”。仅在本机按域名或
        IP 汇总，不保存完整网址。未折算节点倍率。
      </footer>
    </section>
  )
}
