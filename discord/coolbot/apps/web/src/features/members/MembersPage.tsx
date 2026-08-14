import { useState } from 'react'
import { Refresh } from 'reicon-react'
import { DashboardChart } from '../stats/DashboardChart'
import { memberCount, memberGrowth, memberJoins, memberLeaves } from './memberData'

type Range = 7 | 30 | 90

export function MembersPage() {
  const [range, setRange] = useState<Range>(30)
  const [hoverTimestamp, setHoverTimestamp] = useState<number | null>(null)
  const windowEnd = memberCount.at(-1)?.timestamp ?? Date.now()
  const windowStart = windowEnd - (range - 1) * 24 * 60 * 60 * 1000
  const currentMembers = memberCount.at(-1)?.value ?? 0
  const joinsToday = memberJoins.at(-1)?.value ?? 0
  const leavesToday = memberLeaves.at(-1)?.value ?? 0
  const growthToday = joinsToday - leavesToday
  const firstInRange = memberCount.find((point) => point.timestamp >= windowStart)?.value ?? currentMembers
  const rangeGrowth = currentMembers - firstInRange
  const peakMembers = Math.max(...memberCount.filter((point) => point.timestamp >= windowStart).map((point) => point.value), currentMembers)

  return <><header className="page-header"><div><h1 className="page-title">Member insights</h1><p className="page-description">Aggregate Discord member growth without storing individual member activity</p></div><button className="button" type="button"><Refresh size={15} />Refresh</button></header><div className="stats-toolbar member-toolbar"><div className="range-selector">{([7, 30, 90] as Range[]).map((days) => <button key={days} className={range === days ? 'active' : ''} type="button" onClick={() => setRange(days)}>{days}d</button>)}</div></div><section className="stats-summary"><Metric label="Current members" value={currentMembers.toLocaleString('en-US')} /><Metric label="Joined today" value={joinsToday.toLocaleString('en-US')} /><Metric label="Left today" value={leavesToday.toLocaleString('en-US')} /><Metric label="Net growth today" value={signed(growthToday)} /><Metric label={`${range}-day growth`} value={signed(rangeGrowth)} /><Metric label={`${range}-day peak`} value={peakMembers.toLocaleString('en-US')} /></section><div className="stats-charts"><DashboardChart title="Total members" data={memberCount} color="#22c55e" unit="count" gapThresholdMs={36 * 60 * 60 * 1000} windowStart={windowStart} windowEnd={windowEnd} hoverTimestamp={hoverTimestamp} onHoverChange={setHoverTimestamp} /><DashboardChart title="Net member growth" data={memberGrowth} color="#1e90ff" unit="count" gapThresholdMs={36 * 60 * 60 * 1000} windowStart={windowStart} windowEnd={windowEnd} hoverTimestamp={hoverTimestamp} onHoverChange={setHoverTimestamp} /><DashboardChart title="Member joins" data={memberJoins} color="#22c55e" unit="count" gapThresholdMs={36 * 60 * 60 * 1000} windowStart={windowStart} windowEnd={windowEnd} hoverTimestamp={hoverTimestamp} onHoverChange={setHoverTimestamp} /><DashboardChart title="Member leaves" data={memberLeaves} color="#f59e0b" unit="count" gapThresholdMs={36 * 60 * 60 * 1000} windowStart={windowStart} windowEnd={windowEnd} hoverTimestamp={hoverTimestamp} onHoverChange={setHoverTimestamp} /></div></>
}

function Metric({ label, value }: { label: string; value: string }) {
  return <div><span>{label}</span><strong>{value}</strong></div>
}

function signed(value: number) {
  return `${value >= 0 ? '+' : ''}${value.toLocaleString('en-US')}`
}
