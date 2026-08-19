import { useState } from 'react'
import { ArrowRight } from 'reicon-react'
import { TablePagination } from '../../components/tables/TablePagination'
import { DashboardChart } from '../stats/DashboardChart'
import { useOverview } from './useOverview'

type OverviewPageProps = { userName?: string; onNavigate: (path: string) => void }
type Range = 1 | 7 | 30

export function OverviewPage({ userName, onNavigate }: OverviewPageProps) {
  const [range, setRange] = useState<Range>(7)
  const [hoverTimestamp, setHoverTimestamp] = useState<number | null>(null)
  const snapshot = useOverview(range)
  const supportPostHistory = snapshot?.supportPostHistory ?? []
  const windowEnd = Date.now()
  const windowStart = windowEnd - range * 24 * 60 * 60 * 1000
  const recentActivity = snapshot?.recentActivity ?? []

  return <><header className="page-header"><div><h1 className="page-title">Welcome back{userName ? `, ${userName}` : ''}</h1><p className="page-description">Overview of Discord community support activity</p></div><div className="range-selector overview-range">{([1, 7, 30] as Range[]).map((days) => <button key={days} className={range === days ? 'active' : ''} type="button" onClick={() => setRange(days)}>{days === 1 ? '24h' : `${days}d`}</button>)}</div></header><section className="stats-summary overview-summary"><Stat title="Total support posts" value={snapshot?.totalPosts ?? 0} /><Stat title="Total solved posts" value={snapshot?.solvedPosts ?? 0} /><Stat title="Member joins" value={snapshot?.memberJoins ?? 0} /><Stat title="Member leaves" value={snapshot?.memberLeaves ?? 0} /></section><div className="overview-support-chart"><DashboardChart title="Support posts over time" data={supportPostHistory} color="#1e90ff" unit="count" gapThresholdMs={36 * 60 * 60 * 1000} windowStart={windowStart} windowEnd={windowEnd} hoverTimestamp={hoverTimestamp} onHoverChange={setHoverTimestamp} /></div><section className="overview-activity"><div className="overview-section-heading"><div>Recent support activity</div><a href="/posts" onClick={(event) => { event.preventDefault(); onNavigate('/posts') }}>View all posts<ArrowRight size={14} /></a></div><div className="table-shell"><table className="posts-table"><thead><tr><th>Event</th><th>Product</th><th>State</th><th>Occurred</th><th>Actions</th></tr></thead><tbody>{recentActivity.map((item) => <tr key={item.id}><td><div className="post-title">{item.event}</div></td><td><span className="product"><span className="product-dot" style={{ background: productColor(item.product) }} />{displayName(item.product)}</span></td><td><span className={`status ${statusTone(item.status)}`}>{item.status}</span></td><td>{formatTime(item.occurredAt)}</td><td><a className="table-action" href={item.url} target="_blank" rel="noreferrer" aria-label="Open related support activity in Discord" title="Open in Discord"><ArrowRight size={14} /></a></td></tr>)}</tbody></table><TablePagination total={recentActivity.length} /></div></section></>
}

function Stat({ title, value }: { title: string; value: number }) {
  return <div><span>{title}</span><strong>{value.toLocaleString('en-US')}</strong></div>
}

function productColor(product: string) {
  if (product.toLowerCase() === 'shoutrrr') return '#38bdf8'
  if (product.toLowerCase() === 'jean') return '#f97316'
  return '#6b16ed'
}

function statusTone(status: string) { return status === 'Solved' ? 'solved' : status === 'Developer review' || status === 'Suggested' ? 'review' : status === 'Unanswered' || status === 'Waiting for reply' ? 'open' : '' }
function displayName(value: string) { return value.charAt(0).toUpperCase() + value.slice(1) }
function formatTime(timestamp: number) { return new Date(timestamp * 1_000).toLocaleString('en-US', { month: 'short', day: 'numeric', hour: 'numeric', minute: '2-digit' }) }
