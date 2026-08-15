import { useState } from 'react'
import { Activity, List, Radar, Settings } from 'reicon-react'
import { ConfigurationRow } from '../../components/settings/ConfigurationRow'
import { TablePagination } from '../../components/tables/TablePagination'
import { TableToolbar } from '../../components/tables/TableToolbar'
import { DashboardChart } from '../stats/DashboardChart'
import { type HoneypotEvent, useHoneypot } from './useHoneypot'

type HoneypotPageProps = { path: string; onNavigate: (path: string) => void }
type HoneypotView = 'overview' | 'events' | 'configuration'
type Range = 1 | 7 | 30
const views: { id: HoneypotView; path: string; label: string; icon: typeof Radar }[] = [
  { id: 'overview', path: '/honeypot', label: 'Overview', icon: Activity },
  { id: 'events', path: '/honeypot/events', label: 'Events', icon: List },
  { id: 'configuration', path: '/honeypot/configuration', label: 'Configuration', icon: Settings },
]

export function HoneypotPage({ path, onNavigate }: HoneypotPageProps) {
  const activeView = views.find((view) => view.path === path)?.id ?? 'overview'
  const [range, setRange] = useState<Range>(30)
  const [query, setQuery] = useState(''); const [filter, setFilter] = useState('all'); const [sort, setSort] = useState('newest'); const [page, setPage] = useState(1); const [pageSize, setPageSize] = useState(10)
  const data = useHoneypot({ query, filter, sort, page, pageSize: activeView === 'overview' ? 5 : pageSize })
  const title = activeView === 'overview' ? 'Honeypot overview' : activeView === 'events' ? 'Honeypot events' : 'Honeypot configuration'
  return <div className="secondary-workspace"><aside className="secondary-navigation"><nav className="secondary-menu" aria-label="Honeypot pages"><div className="secondary-menu-title">Honeypot</div>{views.map((view) => { const Icon = view.icon; return <a key={view.id} className={`secondary-menu-item${activeView === view.id ? ' active' : ''}`} href={view.path} aria-current={activeView === view.id ? 'page' : undefined} onClick={(event) => { event.preventDefault(); setQuery(''); setFilter('all'); setSort('newest'); setPage(1); onNavigate(view.path) }}><Icon size={18} /><span>{view.label}</span></a> })}</nav></aside><section className="secondary-page"><header className="page-header"><div><h1 className="page-title">{title}</h1><p className="page-description">{description(activeView)}</p></div>{activeView === 'overview' ? <div className="range-selector">{([1, 7, 30] as Range[]).map((days) => <button key={days} className={range === days ? 'active' : ''} type="button" onClick={() => setRange(days)}>{days}d</button>)}</div> : null}</header>{activeView === 'overview' ? <Overview snapshot={data.snapshot} rows={data.events?.items ?? []} range={range} /> : activeView === 'events' ? <><TableToolbar placeholder="Search honeypot events" query={query} onQueryChange={(value) => { setQuery(value); setPage(1) }} filters={['All events', 'Softban', 'Failed action', 'DM sent', 'DM not sent']} sorts={['Newest first', 'Oldest first', 'Member']} onFilterChange={(value) => { setFilter(value === 'Softban' ? 'kick' : value === 'Failed action' ? 'failed' : value === 'DM sent' ? 'dm-sent' : value === 'DM not sent' ? 'dm-failed' : 'all'); setPage(1) }} onSortChange={(value) => { setSort(value === 'Oldest first' ? 'oldest' : value === 'Member' ? 'member' : 'newest'); setPage(1) }} /><Events rows={data.events?.items ?? []} total={data.events?.total ?? 0} page={page} pageSize={pageSize} setPage={setPage} setPageSize={setPageSize} /></> : <Configuration snapshot={data.snapshot} />}</section></div>
}

function Overview({ snapshot, rows, range }: { snapshot: ReturnType<typeof useHoneypot>['snapshot']; rows: HoneypotEvent[]; range: Range }) {
  const [hoverTimestamp, setHoverTimestamp] = useState<number | null>(null); const end = Date.now(); const start = end - range * 24 * 60 * 60 * 1_000
  return <><section className="stats-summary honeypot-summary"><Summary label="State" value={snapshot?.enabled ? 'Enabled' : 'Disabled'} /><Summary label="Default action" value={displayAction(snapshot?.action ?? 'kick')} /><Summary label="Triggers" value={snapshot?.total.toLocaleString('en-US') ?? '—'} /><Summary label="Removed" value={snapshot?.removed.toLocaleString('en-US') ?? '—'} /><Summary label="Last trigger" value={snapshot?.lastTriggeredAt ? relativeTime(snapshot.lastTriggeredAt) : 'Never'} /></section><DashboardChart title="Honeypot triggers" data={snapshot?.history ?? []} color="#f59e0b" unit="count" gapThresholdMs={2 * 60 * 60 * 1_000} windowStart={start} windowEnd={end} hoverTimestamp={hoverTimestamp} onHoverChange={setHoverTimestamp} /><section className="honeypot-recent"><h2 className="section-title">Recent events</h2><Events rows={rows} /></section></>
}

function Events({ rows, total, page, pageSize, setPage, setPageSize }: { rows: HoneypotEvent[]; total?: number; page?: number; pageSize?: number; setPage?: (value: number) => void; setPageSize?: (value: number) => void }) {
  return <div className="table-shell"><table className="posts-table honeypot-events-table"><thead><tr><th>User</th><th>User ID</th><th>Action</th><th>DM</th><th>Trigger</th><th>Triggered</th></tr></thead><tbody>{rows.map((event) => <tr key={event.id} title={event.error ?? undefined}><td><div className="owner"><img loading="lazy" className="owner-avatar" src={event.avatarUrl ?? 'https://cdn.discordapp.com/embed/avatars/0.png'} alt="" />{event.member}</div></td><td><code className="database-object-name">{event.userId}</code></td><td><span className="metadata-badge">{displayAction(event.action)}</span></td><td><span className={`status ${event.dm === 'Sent' ? 'solved' : event.dm === 'Not sent' ? 'danger' : ''}`}>{event.dm}</span></td><td>{event.trigger}</td><td>{formatTime(event.triggeredAt)}</td></tr>)}</tbody></table>{total !== undefined && page && pageSize && setPage && setPageSize ? <TablePagination total={total} page={page} pageSize={pageSize} onPageChange={setPage} onPageSizeChange={(size) => { setPageSize(size); setPage(1) }} /> : null}</div>
}

function Configuration({ snapshot }: { snapshot: ReturnType<typeof useHoneypot>['snapshot'] }) {
  return <div className="configuration-list"><ConfigurationRow label="Honeypot protection" description="Softbans non-bot members that send a message in the configured trap channel." value={snapshot?.enabled ? 'Enabled' : 'Disabled'} badge={snapshot?.enabled} /><ConfigurationRow label="Honeypot channel" description="The single Discord channel monitored as a spam trap from the active environment JSON." value={snapshot?.channelId ?? 'Not configured'} /><ConfigurationRow label="Default action" description="The moderation action applied after a member triggers the honeypot." value={displayAction(snapshot?.action ?? 'kick')} /><ConfigurationRow label="Direct message" description="Explains the removal and recommends securing the potentially compromised account." value={snapshot?.dmEnabled ? 'Enabled' : 'Disabled'} badge={snapshot?.dmEnabled} /></div>
}
function Summary({ label, value }: { label: string; value: string }) { return <div><span>{label}</span><strong>{value}</strong></div> }
function description(view: HoneypotView) { if (view === 'events') return 'Members detected and moderated through the configured honeypot channel'; if (view === 'configuration') return 'JSON-backed honeypot moderation behavior'; return 'Spam traps that detect compromised accounts and automated spam' }
function displayName(value: string) { return value.split(/[-_]/).map((part) => part.charAt(0).toUpperCase() + part.slice(1)).join(' ') }
function displayAction(value: string) { return value === 'kick' || value === 'softban' ? 'Softban' : displayName(value) }
function formatTime(timestamp: number) { return new Date(timestamp * 1_000).toLocaleString('en-US', { month: 'short', day: 'numeric', hour: 'numeric', minute: '2-digit' }) }
function relativeTime(timestamp: number) { const seconds = Math.max(0, Math.floor(Date.now() / 1_000 - timestamp)); if (seconds < 60) return 'Just now'; if (seconds < 3_600) return `${Math.floor(seconds / 60)} min ago`; if (seconds < 86_400) return `${Math.floor(seconds / 3_600)} hr ago`; return formatTime(timestamp) }
