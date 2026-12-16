export type Usage = { upload: number; download: number }
export type Day = Record<string, Usage>
export type Hosts = Record<string, Day>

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
