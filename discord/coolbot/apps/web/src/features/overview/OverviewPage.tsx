import { useState } from 'react'
import { ArrowRight } from 'reicon-react'
import { TablePagination } from '../../components/tables/TablePagination'
import { DashboardChart } from '../stats/DashboardChart'
import { recentActivity, supportPostHistory } from './overviewData'

type OverviewPageProps = { onNavigate: (path: string) => void }
type Range = 1 | 7 | 30

export function OverviewPage({ onNavigate }: OverviewPageProps) {
  const [range, setRange] = useState<Range>(7)
  const [hoverTimestamp, setHoverTimestamp] = useState<number | null>(null)
  const windowEnd = supportPostHistory.at(-1)?.timestamp ?? Date.now()
  const windowStart = windowEnd - range * 24 * 60 * 60 * 1000
  const totals = range === 1 ? [18, 13, 2, 184] : range === 7 ? [126, 94, 8, 184] : [548, 421, 31, 184]

  return <><header className="page-header"><div><h1 className="page-title">Support overview</h1><p className="page-description">Overview of Discord community support activity</p></div><div className="range-selector overview-range">{([1, 7, 30] as Range[]).map((days) => <button key={days} className={range === days ? 'active' : ''} type="button" onClick={() => setRange(days)}>{days === 1 ? '24h' : `${days}d`}</button>)}</div></header><section className="overview-totals"><Stat title="Total support posts" value={totals[0]} /><Stat title="Total solved posts" value={totals[1]} /><Stat title="Developer reviews" value={totals[2]} /><Stat title="Documentation entries" value={totals[3]} /></section><div className="overview-support-chart"><DashboardChart title="Support posts over time" data={supportPostHistory} color="#22c55e" unit="count" gapThresholdMs={7 * 60 * 60 * 1000} windowStart={windowStart} windowEnd={windowEnd} hoverTimestamp={hoverTimestamp} onHoverChange={setHoverTimestamp} /></div><section className="overview-activity"><div className="overview-section-heading"><div>Recent support activity</div><a href="/posts" onClick={(event) => { event.preventDefault(); onNavigate('/posts') }}>View all posts<ArrowRight size={14} /></a></div><div className="table-shell"><table className="posts-table"><thead><tr><th>Event</th><th>Product</th><th>State</th><th>Occurred</th><th>Actions</th></tr></thead><tbody>{recentActivity.map((item) => <tr key={`${item.event}-${item.time}`}><td><div className="post-title">{item.event}</div></td><td><span className="product"><span className="product-dot" style={{ background: productColor(item.product) }} />{item.product}</span></td><td><span className={`status ${item.tone}`}>{item.status}</span></td><td>{item.time}</td><td><a className="table-action" href={item.path} aria-label="Open related support activity" title="Open activity" onClick={(event) => { event.preventDefault(); onNavigate(item.path) }}><ArrowRight size={14} /></a></td></tr>)}</tbody></table><TablePagination total={recentActivity.length} /></div></section></>
}

function Stat({ title, value }: { title: string; value: number }) {
  return <div className="overview-total"><span>{title}</span><strong>{value.toLocaleString()}</strong><small>Current total</small></div>
}

function productColor(product: string) {
  if (product === 'Shoutrrr') return '#38bdf8'
  if (product === 'Jean') return '#f97316'
  return '#6b16ed'
}
