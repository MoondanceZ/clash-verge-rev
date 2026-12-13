import useSWR from 'swr'
import type { Traffic } from 'tauri-plugin-mihomo-api'

import { readTrafficHistory } from '@/services/traffic-history'

type Sample = { at: number; live: (Traffic & { inuse: number }) | null }

export function useObservedCore(enabled: boolean) {
  const { data } = useSWR(
    enabled && OS_PLATFORM === 'win32' ? 'traffic-observed-core' : null,
    async () => (await readTrafficHistory('status')) as Sample | undefined,
    { refreshInterval: 1000, dedupingInterval: 800, shouldRetryOnError: false },
  )
  return data && Date.now() - data.at < 6000 ? data.live : null
}
