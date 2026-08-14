import { useState } from 'react'
import { ArrowRight } from 'reicon-react'
import { TablePagination } from '../../components/tables/TablePagination'
import { DashboardChart } from '../stats/DashboardChart'
import { memberJoins, memberLeaves } from '../members/memberData'
import { recentActivity, supportPostHistory } from './overviewData'

type OverviewPageProps = { onNavigate: (path: string) => void }
type Range = 1 | 7 | 30

export function OverviewPage({ onNavigate }: OverviewPageProps) {
  const [range, setRange] = useState<Range>(7)
  const [hoverTimestamp, setHoverTimestamp] = useState<number | null>(null)
  const windowEnd = supportPostHistory.at(-1)?.timestamp ?? Date.now()
  const windowStart = windowEnd - range * 24 * 60 * 60 * 1000
  const supportTotals = range === 1 ? [18, 13] : range === 7 ? [126, 94] : [548, 421]
  const joins = totalSince(memberJoins, windowStart)
  const leaves = totalSince(memberLeaves, windowStart)

  return <><header className="page-header"><div><h1 className="page-title">Welcome back, ShadowArcanist</h1><p className="page-description">Overview of Discord community support activity</p></div><div className="range-selector overview-range">{([1, 7, 30] as Range[]).map((days) => <button key={days} className={range === days ? 'active' : ''} type="button" onClick={() => setRange(days)}>{days === 1 ? '24h' : `${days}d`}</button>)}</div></header><section className="stats-summary overview-summary"><Stat title="Total support posts" value={supportTotals[0]} /><Stat title="Total solved posts" value={supportTotals[1]} /><Stat title="Member joins" value={joins} /><Stat title="Member leaves" value={leaves} /></section><div className="overview-support-chart"><DashboardChart title="Support posts over time" data={supportPostHistory} color="#1e90ff" unit="count" gapThresholdMs={7 * 60 * 60 * 1000} windowStart={windowStart} windowEnd={windowEnd} hoverTimestamp={hoverTimestamp} onHoverChange={setHoverTimestamp} /></div><section className="overview-activity"><div className="overview-section-heading"><div>Recent support activity</div><a href="/posts" onClick={(event) => { event.preventDefault(); onNavigate('/posts') }}>View all posts<ArrowRight size={14} /></a></div><div className="table-shell"><table className="posts-table"><thead><tr><th>Event</th><th>Product</th><th>State</th><th>Occurred</th><th>Actions</th></tr></thead><tbody>{recentActivity.map((item) => <tr key={`${item.event}-${item.time}`}><td><div className="post-title">{item.event}</div></td><td><span className="product"><span className="product-dot" style={{ background: productColor(item.product) }} />{item.product}</span></td><td><span className={`status ${item.tone}`}>{item.status}</span></td><td>{item.time}</td><td><a className="table-action" href={item.path} aria-label="Open related support activity" title="Open activity" onClick={(event) => { event.preventDefault(); onNavigate(item.path) }}><ArrowRight size={14} /></a></td></tr>)}</tbody></table><TablePagination total={recentActivity.length} /></div></section></>
}

function Stat({ title, value }: { title: string; value: number }) {
  return <div><span>{title}</span><strong>{value.toLocaleString('en-US')}</strong></div>
}

function productColor(product: string) {
  if (product === 'Shoutrrr') return '#38bdf8'
  if (product === 'Jean') return '#f97316'
  return '#6b16ed'
}

function totalSince(data: { value: number; timestamp: number }[], start: number) {
  return data.filter((point) => point.timestamp >= start).reduce((total, point) => total + point.value, 0)
}
