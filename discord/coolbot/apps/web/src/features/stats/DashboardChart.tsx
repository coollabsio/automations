import { useEffect, useId, useRef, useState, type MouseEvent } from 'react'
import type { DataPoint } from './statsTypes'

type DashboardChartProps = {
  title: string
  data: DataPoint[]
  color: string
  windowStart: number
  windowEnd: number
  hoverTimestamp: number | null
  onHoverChange: (timestamp: number | null) => void
  unit?: 'ms' | 'count' | 'perMinute'
  gapThresholdMs?: number
  summaryValue?: string
  continuous?: boolean
}

const padding = { top: 20, bottom: 30, left: 45, right: 8 }
const height = 190

export function DashboardChart({ title, data, color, windowStart, windowEnd, hoverTimestamp, onHoverChange, unit = 'ms', gapThresholdMs = 90 * 60 * 1000, summaryValue, continuous = false }: DashboardChartProps) {
  const chartRef = useRef<HTMLDivElement>(null)
  const [width, setWidth] = useState(600)
  const fillId = `chart-${useId().replaceAll(':', '')}`

  useEffect(() => {
    if (!chartRef.current) return
    const observer = new ResizeObserver(([entry]) => setWidth(entry.contentRect.width))
    observer.observe(chartRef.current)
    return () => observer.disconnect()
  }, [])

  const visibleData = data.filter((point) => point.timestamp >= windowStart && point.timestamp <= windowEnd).sort((a, b) => a.timestamp - b.timestamp)
  const plotData = continuous ? extendContinuousData(visibleData, windowStart, windowEnd, gapThresholdMs) : fillMissingWithZero(visibleData, windowStart, windowEnd, gapThresholdMs)
  const chartWidth = Math.max(0, width - padding.left - padding.right)
  const chartHeight = height - padding.top - padding.bottom
  const lowestValue = Math.min(...plotData.map((point) => point.value), 0)
  const highestValue = Math.max(...plotData.map((point) => point.value), 0)
  const valueRange = Math.max(highestValue - lowestValue, 1)
  const yMin = unit === 'ms' ? (lowestValue < 0 ? lowestValue - valueRange * 0.15 : 0) : Math.floor(lowestValue < 0 ? lowestValue - valueRange * 0.15 : 0)
  const yMax = unit === 'ms' ? (highestValue > 0 ? highestValue + valueRange * 0.15 : lowestValue < 0 ? valueRange * 0.15 : 1) : Math.ceil(highestValue > 0 ? highestValue + valueRange * 0.15 : lowestValue < 0 ? valueRange * 0.15 : 1)
  const yRange = Math.max(yMax - yMin, 1)
  const timeSpan = Math.max(windowEnd - windowStart, 1)
  const points = plotData.map((point) => ({ ...point, x: padding.left + ((point.timestamp - windowStart) / timeSpan) * chartWidth, y: padding.top + ((yMax - point.value) / yRange) * chartHeight }))
  const segments = continuous ? splitAtGaps(points, gapThresholdMs) : [points]
  const hoveredPoint = closestPoint(points, hoverTimestamp)
  const hoverX = hoverTimestamp === null ? null : padding.left + ((Math.min(Math.max(hoverTimestamp, windowStart), windowEnd) - windowStart) / timeSpan) * chartWidth
  const yDivisions = unit === 'ms' ? 4 : Math.min(4, Math.max(1, Math.round(yRange)))
  const yTicks = Array.from({ length: yDivisions + 1 }, (_, index) => ({ value: yMax - index / yDivisions * yRange, y: padding.top + index / yDivisions * chartHeight }))
  const zeroY = padding.top + (yMax / yRange) * chartHeight
  const tickCount = width < 500 ? 3 : 5
  const xTicks = Array.from({ length: tickCount }, (_, index) => ({ timestamp: windowStart + index / (tickCount - 1) * timeSpan, x: padding.left + index / (tickCount - 1) * chartWidth }))

  function onMouseMove(event: MouseEvent<HTMLDivElement>) {
    if (!chartRef.current) return
    const rect = chartRef.current.getBoundingClientRect()
    const relativeX = Math.min(Math.max(event.clientX - rect.left - padding.left, 0), chartWidth)
    onHoverChange(windowStart + relativeX / Math.max(chartWidth, 1) * timeSpan)
  }

  return <section className="dashboard-chart"><header><span>{title}</span><strong style={{ color }}>{hoveredPoint ? `${formatValue(hoveredPoint.value, unit)} — ${formatTime(hoveredPoint.timestamp, timeSpan)}` : (summaryValue ?? formatValue(visibleData.at(-1)?.value ?? 0, unit))}</strong></header><div className="dashboard-chart-area" ref={chartRef} onMouseMove={onMouseMove} onMouseLeave={() => onHoverChange(null)}><svg width={width} height={height} role="img" aria-label={`${title} history`}><defs><linearGradient id={fillId} x1="0" y1="0" x2="0" y2="1"><stop offset="0%" stopColor={color} stopOpacity="0.25" /><stop offset="100%" stopColor={color} stopOpacity="0.02" /></linearGradient></defs>{yTicks.map((tick) => <g key={tick.y}><line x1={padding.left} y1={tick.y} x2={padding.left + chartWidth} y2={tick.y} className="chart-grid-line" /><text x={padding.left - 6} y={tick.y + 3} textAnchor="end" className="chart-label">{formatValue(tick.value, unit)}</text></g>)}{xTicks.map((tick, index) => <text key={tick.x} x={tick.x} y={padding.top + chartHeight + 18} textAnchor={index === 0 ? 'start' : index === xTicks.length - 1 ? 'end' : 'middle'} className="chart-label">{formatAxisTime(tick.timestamp, timeSpan)}</text>)}{segments.map((segment, index) => { const line = linePath(segment); const area = line ? `${line} L ${segment.at(-1)?.x} ${zeroY} L ${segment[0].x} ${zeroY} Z` : ''; return <g key={index}>{area ? <path d={area} fill={`url(#${fillId})`} /> : null}{line ? <path d={line} fill="none" stroke={color} strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round" /> : segment[0] ? <circle cx={segment[0].x} cy={segment[0].y} r="3" fill={color} /> : null}</g>})}{hoverX !== null ? <line x1={hoverX} y1={padding.top} x2={hoverX} y2={padding.top + chartHeight} stroke={color} strokeWidth="1" strokeDasharray="3,3" opacity="0.6" /> : null}{hoveredPoint ? <circle cx={hoveredPoint.x} cy={hoveredPoint.y} r="4" fill={color} stroke="var(--panel)" strokeWidth="2" /> : null}</svg></div></section>
}

type ChartPoint = DataPoint & { x: number; y: number }

function fillMissingWithZero(points: DataPoint[], start: number, end: number, gapThreshold: number) {
  if (points.length === 0) return [{ timestamp: start, value: 0 }, { timestamp: end, value: 0 }]
  const filled: DataPoint[] = []
  const first = points[0]
  if (first.timestamp > start) {
    filled.push({ timestamp: start, value: 0 })
    if (first.timestamp - start > gapThreshold) filled.push({ timestamp: first.timestamp - 1, value: 0 })
  }
  for (let index = 0; index < points.length; index += 1) {
    const point = points[index]
    filled.push(point)
    const next = points[index + 1]
    if (next && next.timestamp - point.timestamp > gapThreshold) {
      filled.push({ timestamp: point.timestamp + 1, value: 0 })
      filled.push({ timestamp: next.timestamp - 1, value: 0 })
    }
  }
  const last = points.at(-1)!
  if (last.timestamp < end) {
    if (end - last.timestamp > gapThreshold) filled.push({ timestamp: last.timestamp + 1, value: 0 })
    filled.push({ timestamp: end, value: 0 })
  }
  return filled
}

function extendContinuousData(points: DataPoint[], start: number, end: number, gapThreshold: number) {
  if (points.length === 0) return []
  const extended = [...points]
  const first = extended[0]
  if (first.timestamp > start && first.timestamp - start <= gapThreshold) extended.unshift({ timestamp: start, value: first.value })
  const last = extended.at(-1)!
  if (last.timestamp < end && end - last.timestamp <= gapThreshold) extended.push({ timestamp: end, value: last.value })
  return extended
}

function splitAtGaps(points: ChartPoint[], gapThreshold: number) {
  return points.reduce<ChartPoint[][]>((segments, point, index) => {
    const previous = points[index - 1]
    if (!previous || point.timestamp - previous.timestamp > gapThreshold) segments.push([])
    segments.at(-1)!.push(point)
    return segments
  }, [])
}

function closestPoint(points: ChartPoint[], timestamp: number | null) {
  if (timestamp === null || points.length === 0) return null
  return points.reduce((closest, point) => Math.abs(point.timestamp - timestamp) < Math.abs(closest.timestamp - timestamp) ? point : closest)
}

function linePath(points: ChartPoint[]) {
  if (points.length < 2) return ''
  return points.map((point, index) => `${index === 0 ? 'M' : 'L'} ${point.x} ${point.y}`).join(' ')
}

function formatValue(value: number, unit: 'ms' | 'count' | 'perMinute') {
  if (unit === 'count') return Math.round(value).toLocaleString('en-US')
  if (unit === 'perMinute') return `${Math.round(value).toLocaleString('en-US')}/min`
  return value < 1000 ? `${Math.round(value)}ms` : `${(value / 1000).toFixed(1)}s`
}

function formatTime(timestamp: number, timeSpan: number) {
  const date = new Date(timestamp)
  return timeSpan > 12 * 60 * 60 * 1000 ? date.toLocaleString([], { month: 'short', day: 'numeric', hour: 'numeric', minute: '2-digit' }) : date.toLocaleTimeString([], { hour: 'numeric', minute: '2-digit' })
}

function formatAxisTime(timestamp: number, timeSpan: number) {
  const date = new Date(timestamp)
  return timeSpan > 12 * 60 * 60 * 1000 ? date.toLocaleDateString([], { month: 'short', day: 'numeric' }) : date.toLocaleTimeString([], { hour: 'numeric', minute: '2-digit' })
}
