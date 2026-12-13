import { TrafficDashboard } from '@/components/traffic/traffic-dashboard'
import { readTrafficHistory } from '@/services/traffic-history'

export default function TrafficPage() {
  return <TrafficDashboard read={readTrafficHistory} />
}
