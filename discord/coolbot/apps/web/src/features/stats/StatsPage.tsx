import { useState } from 'react'
import { DashboardChart } from './DashboardChart'
import type { DataPoint } from './statsTypes'
import { useStats } from './useStats'

type Range = 0.5 | 1 | 6 | 24

export function StatsPage() {
  const [range, setRange] = useState<Range>(24)
  const [hoverTimestamp, setHoverTimestamp] = useState<number | null>(null)
  const snapshot = useStats(range)
  const windowEnd = snapshot?.generatedAt ?? Date.now()
  const windowStart = windowEnd - range * 60 * 60 * 1000
  const bucketMinutes = range === 0.5 ? 1 : range === 1 ? 5 : range === 6 ? 30 : 60
  const eventsReceived = bucketCounts(snapshot?.eventsReceived ?? [], windowStart, windowEnd, 60_000)
  const eventProcessingTime = bucketAverages(snapshot?.eventProcessingTime ?? [], windowStart, windowEnd, 60_000)
  const errors = bucketCounts(snapshot?.errors ?? [], windowStart, windowEnd, bucketMinutes * 60_000)
  const rateLimitHits = bucketCounts(snapshot?.rateLimitHits ?? [], windowStart, windowEnd, bucketMinutes * 60_000)
  const errorTotal = total(errors)
  const rateLimitTotal = total(rateLimitHits)

  return <><header className="page-header"><div><h1 className="page-title">Bot stats</h1><p className="page-description">Discord activity, errors, rate limits, and latency history</p></div><div className="range-selector">{([0.5, 1, 6, 24] as Range[]).map((hours) => <button key={hours} className={range === hours ? 'active' : ''} type="button" onClick={() => setRange(hours)}>{hours === 0.5 ? '30m' : `${hours}h`}</button>)}</div></header><div className="stats-summary"><Metric label="Avg. event processing time" value={formatLatency(averageValue(eventProcessingTime))} /><Metric label="Gateway latency" value={formatLatency(snapshot?.summary.gatewayLatency)} /><Metric label="Discord REST latency" value={formatLatency(snapshot?.summary.restLatency)} /><Metric label="Uptime" value={formatDuration(snapshot?.summary.uptimeSeconds)} /><Metric label="Session age" value={formatDuration(snapshot?.summary.sessionAgeSeconds)} /><Metric label="Gateway reconnects" value={snapshot?.summary.gatewayReconnects.toLocaleString('en-US') ?? '—'} /></div><div className="stats-charts"><DashboardChart title="Gateway latency" data={snapshot?.gatewayLatency ?? []} color="#1e90ff" continuous gapThresholdMs={2 * 60 * 1000} summaryValue={formatLatency(snapshot?.summary.gatewayLatency)} windowStart={windowStart} windowEnd={windowEnd} hoverTimestamp={hoverTimestamp} onHoverChange={setHoverTimestamp} /><DashboardChart title="Discord REST latency" data={snapshot?.restLatency ?? []} color="#22d3ee" continuous gapThresholdMs={2 * 60 * 1000} summaryValue={formatLatency(snapshot?.summary.restLatency)} windowStart={windowStart} windowEnd={windowEnd} hoverTimestamp={hoverTimestamp} onHoverChange={setHoverTimestamp} /><DashboardChart title="Discord events received per minute" data={eventsReceived} color="#d4d4d8" unit="perMinute" summaryValue={`${average(eventsReceived).toLocaleString('en-US')} /min average`} windowStart={windowStart} windowEnd={windowEnd} hoverTimestamp={hoverTimestamp} onHoverChange={setHoverTimestamp} /><DashboardChart title="Average event processing time per minute" data={eventProcessingTime} color="#22c55e" continuous summaryValue={`${formatLatency(averageValue(eventProcessingTime))} average`} windowStart={windowStart} windowEnd={windowEnd} hoverTimestamp={hoverTimestamp} onHoverChange={setHoverTimestamp} /><DashboardChart title="Discord rate-limit hits" data={rateLimitHits} color="#f59e0b" unit="count" summaryValue={rateLimitTotal.toLocaleString('en-US')} windowStart={windowStart} windowEnd={windowEnd} hoverTimestamp={hoverTimestamp} onHoverChange={setHoverTimestamp} /><DashboardChart title="Errors" data={errors} color="#f87171" unit="count" summaryValue={`${errorTotal.toLocaleString('en-US')} ${errorTotal === 1 ? 'error' : 'errors'}`} windowStart={windowStart} windowEnd={windowEnd} hoverTimestamp={hoverTimestamp} onHoverChange={setHoverTimestamp} /></div></>
}

function Metric({ label, value }: { label: string; value: string }) {
  return <div><span>{label}</span><strong>{value}</strong></div>
}

function bucketCounts(data: DataPoint[], start: number, end: number, bucketMs: number) {
  const buckets = new Map<number, number>()
  for (let timestamp = start; timestamp <= end; timestamp += bucketMs) buckets.set(timestamp, 0)
  for (const point of data) {
    if (point.timestamp < start || point.timestamp > end) continue
    const timestamp = start + Math.floor((point.timestamp - start) / bucketMs) * bucketMs
    buckets.set(timestamp, (buckets.get(timestamp) ?? 0) + point.value)
  }
  return Array.from(buckets, ([timestamp, value]) => ({ timestamp, value }))
}

function bucketAverages(data: DataPoint[], start: number, end: number, bucketMs: number) {
  const buckets = new Map<number, { sum: number; count: number }>()
  for (const point of data) {
    if (point.timestamp < start || point.timestamp > end) continue
    const timestamp = start + Math.floor((point.timestamp - start) / bucketMs) * bucketMs
    const bucket = buckets.get(timestamp) ?? { sum: 0, count: 0 }
    bucket.sum += point.value
    bucket.count += 1
    buckets.set(timestamp, bucket)
  }
  return Array.from(buckets, ([timestamp, bucket]) => ({ timestamp, value: Math.round(bucket.sum / bucket.count) }))
}

function total(data: DataPoint[]) {
  return data.reduce((sum, point) => sum + point.value, 0)
}

function formatLatency(value: number | null | undefined) {
  return value === null || value === undefined ? '—' : `${value.toLocaleString('en-US')} ms`
}

function formatDuration(value: number | undefined) {
  if (value === undefined) return '—'
  const days = Math.floor(value / 86_400)
  const hours = Math.floor(value % 86_400 / 3_600)
  const minutes = Math.floor(value % 3_600 / 60)
  if (days > 0) return `${days}d ${hours}h`
  if (hours > 0) return `${hours}h ${minutes}m`
  return `${minutes}m`
}

function average(data: DataPoint[]) {
  return data.length === 0 ? 0 : Math.round(total(data) / data.length)
}

function averageValue(data: DataPoint[]) {
  return data.length === 0 ? undefined : average(data)
}
