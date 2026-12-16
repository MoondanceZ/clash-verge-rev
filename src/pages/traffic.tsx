import { TrafficDashboard } from '@/components/traffic/traffic-dashboard'
import { readTrafficHistory } from '@/services/cmds'

export default function TrafficPage() {
  return <TrafficDashboard read={readTrafficHistory} />
}
