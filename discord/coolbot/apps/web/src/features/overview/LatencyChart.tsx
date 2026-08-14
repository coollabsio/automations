export function LatencyChart({ values }: { values: number[] }) {
  const width = 640
  const height = 150
  const padding = 12
  const min = Math.min(...values) - 8
  const max = Math.max(...values) + 8
  const points = values.map((value, index) => ({ x: padding + (index / (values.length - 1)) * (width - padding * 2), y: padding + (1 - (value - min) / (max - min)) * (height - padding * 2) }))
  const line = points.map((point, index) => `${index === 0 ? 'M' : 'L'} ${point.x} ${point.y}`).join(' ')
  const area = `${line} L ${points.at(-1)?.x} ${height - padding} L ${points[0].x} ${height - padding} Z`

  return <div className="latency-chart"><svg viewBox={`0 0 ${width} ${height}`} role="img" aria-label="Gateway latency over the last 24 hours" preserveAspectRatio="none"><defs><linearGradient id="latency-fill" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stopColor="#6b16ed" stopOpacity="0.24" /><stop offset="1" stopColor="#6b16ed" stopOpacity="0" /></linearGradient></defs><path className="latency-area" d={area} /><path className="latency-line" d={line} /></svg><div className="chart-axis"><span>24 hours ago</span><span>Now</span></div></div>
}
