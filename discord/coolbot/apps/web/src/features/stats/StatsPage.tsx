import { useState } from 'react'
import { Refresh } from 'reicon-react'
import { DashboardChart } from './DashboardChart'
import { clientLatency, gatewayLatency, restLatency } from './statsData'

type Range = 1 | 6 | 24

export function StatsPage() {
  const [range, setRange] = useState<Range>(24)
  const [hoverTimestamp, setHoverTimestamp] = useState<number | null>(null)
  const windowEnd = gatewayLatency.at(-1)?.timestamp ?? Date.now()
  const windowStart = windowEnd - range * 60 * 60 * 1000

  return <><header className="page-header"><div><h1 className="page-title">Bot stats</h1><p className="page-description">Interaction processing, gateway, and Discord REST latency</p></div><button className="button" type="button"><Refresh size={15} />Refresh</button></header><div className="stats-toolbar"><div><span className="health-indicator" />Operational</div><div className="range-selector">{([1, 6, 24] as Range[]).map((hours) => <button key={hours} className={range === hours ? 'active' : ''} type="button" onClick={() => setRange(hours)}>{hours}h</button>)}</div></div><div className="stats-summary"><Metric label="Client latency" value="73 ms" /><Metric label="Gateway latency" value="42 ms" /><Metric label="Discord REST latency" value="118 ms" /><Metric label="Uptime" value="4d 7h" /><Metric label="Session age" value="18h 24m" /><Metric label="Gateway reconnects" value="2" /></div><div className="stats-charts"><DashboardChart title="Client latency" data={clientLatency} color="#3cb371" windowStart={windowStart} windowEnd={windowEnd} hoverTimestamp={hoverTimestamp} onHoverChange={setHoverTimestamp} /><DashboardChart title="Gateway latency" data={gatewayLatency} color="#3cb371" windowStart={windowStart} windowEnd={windowEnd} hoverTimestamp={hoverTimestamp} onHoverChange={setHoverTimestamp} /><DashboardChart title="Discord REST latency" data={restLatency} color="#3cb371" windowStart={windowStart} windowEnd={windowEnd} hoverTimestamp={hoverTimestamp} onHoverChange={setHoverTimestamp} /></div></>
}

function Metric({ label, value }: { label: string; value: string }) {
  return <div><span>{label}</span><strong>{value}</strong></div>
}
