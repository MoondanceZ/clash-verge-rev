import { appDataDir, join } from '@tauri-apps/api/path'
import { exists, readFile } from '@tauri-apps/plugin-fs'

export async function readTrafficHistory(name: string): Promise<unknown> {
  if (!/^(status|\d{4}-\d{2}-\d{2})$/.test(name))
    throw new Error('Invalid date')
  const path = await join(await appDataDir(), 'traffic', name + '.json')
  if (!(await exists(path))) return undefined
  return JSON.parse(new TextDecoder().decode(await readFile(path)))
}
