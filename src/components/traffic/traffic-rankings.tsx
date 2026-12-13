import { useEffect, useRef, useState } from 'react'

export type Usage = { upload: number; download: number }
export type Day = Record<string, Usage>
export type Hosts = Record<string, Day>
type Dimension = '应用' | '访问地址'
type Sort = 'upload' | 'download' | 'total'
type Selection = { kind: Dimension; name: string }

export function bytes(value: number) {
  const units = ['B', 'KiB', 'MiB', 'GiB', 'TiB']
  const index = Math.min(
    4,
    Math.floor(Math.log(Math.max(1, value)) / Math.log(1024)),
  )
  return `${(value / 1024 ** index).toFixed(index ? 2 : 0)} ${units[index]}`
}

export function add(target: Day, name: string, usage: Usage) {
  target[name] ??= { upload: 0, download: 0 }
  const item = target[name]
  item.upload += usage.upload
  item.download += usage.download
}

function rank(items: Day) {
  return Object.entries(items)
    .map(([name, usage]) => ({
      name,
      ...usage,
      total: usage.upload + usage.download,
    }))
    .sort((a, b) => b.total - a.total)
}

function percent(value: number, total: number) {
  const ratio = total ? (value / total) * 100 : 0
  return ratio > 0 && ratio < 0.1 ? '<0.1%' : `${Number(ratio.toFixed(1))}%`
}

function title(name: string, usage: Usage) {
  return (
    name +
    '　↑ 上传 ' +
    bytes(usage.upload) +
    '　↓ 下载 ' +
    bytes(usage.download)
  )
}

// Search terms and linked names stay in memory for this window only.
type ListFilters = {
  scope: string
  selection?: Selection
  detail: Dimension
  query: string
  sort: Sort
}
let lastList: ListFilters | undefined

export function TrafficRankings({
  scope,
  apps,
  hosts,
  empty,
}: {
  scope: string
  apps: Day
  hosts: Hosts
  empty: string
}) {
  const [initial] = useState(() =>
    lastList?.scope === scope ? lastList : undefined,
  )
  const [selection, setSelection] = useState<Selection | undefined>(
    initial?.selection,
  )
  const [detail, setDetail] = useState<Dimension>(initial?.detail ?? '应用')
  const [query, setQuery] = useState(initial?.query ?? '')
  const [sort, setSort] = useState<Sort>(initial?.sort ?? 'total')
  useEffect(() => {
    lastList = { scope, selection, detail, query, sort }
  }, [scope, selection, detail, query, sort])
  const table = useRef<HTMLDivElement>(null)
  const byAddress: Day = Object.create(null)
  const byApp: Day = Object.create(null)
  for (const [app, destinations] of Object.entries(hosts)) {
    for (const [address, usage] of Object.entries(destinations)) {
      if (selection?.kind !== '应用' || selection.name === app)
        add(byAddress, address, usage)
      if (selection?.kind === '访问地址' && selection.name === address)
        add(byApp, app, usage)
    }
  }
  const rankings = {
    应用: rank(selection?.kind === '访问地址' ? byApp : apps),
    访问地址: rank(byAddress),
  }
  const totalOf = (kind: Dimension) =>
    rankings[kind].reduce((acc, row) => acc + row.total, 0)
  const selectedApp =
    selection?.kind === '应用' ? apps[selection.name] : undefined
  const missing =
    selection?.kind === '访问地址'
      ? 0
      : Math.max(
          0,
          (selectedApp
            ? selectedApp.upload + selectedApp.download
            : totalOf('应用')) - totalOf('访问地址'),
        )
  const choose = (kind: Dimension, name: string) => {
    const same = selection?.kind === kind && selection.name === name
    setSelection(same ? undefined : { kind, name })
    setDetail(kind === '应用' ? '访问地址' : '应用')
    setQuery('')
    setSort('total')
  }
  const show = (kind: Dimension) => {
    setDetail(kind)
    setQuery('')
    setSort('total')
    table.current?.scrollIntoView({ block: 'start', behavior: 'smooth' })
  }
  const rows = rankings[detail]
    .filter((row) =>
      row.name.toLowerCase().includes(query.trim().toLowerCase()),
    )
    .sort((a, b) => b[sort] - a[sort])
  const detailTotal = totalOf(detail)
  const labels = { total: '合计', upload: '上传', download: '下载' }

  return (
    <>
      <div className="vt-rank-head">
        {selection ? (
          <button
            type="button"
            className="vt-clear"
            title="清除筛选"
            onClick={() => {
              setSelection(undefined)
              setQuery('')
            }}
          >
            {selection.kind} · {selection.name}　×
          </button>
        ) : (
          <small>点击应用或地址查看关联用量</small>
        )}
        <small className="vt-key">
          <i />
          上传
          <i />
          下载
        </small>
      </div>
      <div className="vt-rankings">
        {(['应用', '访问地址'] as const).map((kind) => {
          const list = rankings[kind]
          const total = totalOf(kind)
          const peak = list[0]?.total || 1
          return (
            <section key={kind} className="vt-panel vt-rank">
              <header>
                <h2>{kind}</h2>
                <button
                  type="button"
                  onClick={() => show(kind)}
                  aria-label={`查看全部${kind}`}
                >
                  全部 {list.length} 个 ›
                </button>
              </header>
              {list.slice(0, 8).map((row) => (
                <button
                  type="button"
                  key={row.name}
                  className="vt-entry"
                  onClick={() => choose(kind, row.name)}
                  title={title(row.name, row)}
                  aria-pressed={
                    selection?.kind === kind && selection.name === row.name
                  }
                >
                  <span>{row.name}</span>
                  <strong>{bytes(row.total)}</strong>
                  <small>{percent(row.total, total)}</small>
                  <span
                    className="vt-track"
                    style={{ width: `${(row.total / peak) * 100}%` }}
                  >
                    <i style={{ flexGrow: row.upload }} />
                    <i style={{ flexGrow: row.download }} />
                  </span>
                </button>
              ))}
              {!list.length && (
                <p>
                  {kind === '访问地址' && missing > 0
                    ? '这部分流量没有地址明细'
                    : empty}
                </p>
              )}
              {kind === '访问地址' && missing > 0 && (
                <small className="vt-history">
                  历史未记录地址 {bytes(missing)}
                  ，占比仅按有地址记录的用量计算。
                </small>
              )}
            </section>
          )
        })}
      </div>
      <div ref={table} className="vt-panel vt-list">
        <header>
          <fieldset className="vt-filters" aria-label="明细类型">
            {(['应用', '访问地址'] as const).map((kind) => (
              <button
                type="button"
                key={kind}
                aria-pressed={kind === detail}
                onClick={() => {
                  setDetail(kind)
                  setQuery('')
                }}
              >
                {kind}明细
              </button>
            ))}
          </fieldset>
          <input
            type="search"
            placeholder={`搜索${detail}`}
            aria-label={`搜索${detail}`}
            value={query}
            onChange={(e) => setQuery(e.target.value)}
          />
        </header>
        <table>
          <thead>
            <tr>
              <th>
                {detail} · {rows.length}
              </th>
              {(['upload', 'download', 'total'] as const).map((key) => (
                <th key={key}>
                  <button
                    type="button"
                    className={key === sort ? 'sorted' : ''}
                    onClick={() => setSort(key)}
                  >
                    {labels[key]}
                    {key === sort ? ' ↓' : ''}
                  </button>
                </th>
              ))}
              <th>占比</th>
            </tr>
          </thead>
          <tbody>
            {rows.map((row) => (
              <tr key={row.name}>
                <td>
                  <button
                    type="button"
                    className="vt-detail-name"
                    title={title(row.name, row)}
                    onClick={() => choose(detail, row.name)}
                  >
                    {row.name}
                  </button>
                </td>
                <td>{bytes(row.upload)}</td>
                <td>{bytes(row.download)}</td>
                <td>{bytes(row.total)}</td>
                <td>{percent(row.total, detailTotal)}</td>
              </tr>
            ))}
          </tbody>
        </table>
        {!rows.length && <p>{query ? '没有匹配的记录' : empty}</p>}
      </div>
    </>
  )
}
