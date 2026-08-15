import { useState } from 'react'
import { Activity, List, Radar, Refresh, Settings } from 'reicon-react'
import { ConfigurationRow } from '../../components/settings/ConfigurationRow'
import { TablePagination } from '../../components/tables/TablePagination'
import { TableToolbar } from '../../components/tables/TableToolbar'
import { usePagination } from '../../components/tables/usePagination'
import { DashboardChart } from '../stats/DashboardChart'
import { honeypotEvents, honeypotHistory, type HoneypotEvent } from './honeypotData'

type HoneypotPageProps = { path: string; onNavigate: (path: string) => void }
type HoneypotView = 'overview' | 'events' | 'configuration'

const views: { id: HoneypotView; path: string; label: string; icon: typeof Radar }[] = [
  { id: 'overview', path: '/honeypot', label: 'Overview', icon: Activity },
  { id: 'events', path: '/honeypot/events', label: 'Events', icon: List },
  { id: 'configuration', path: '/honeypot/configuration', label: 'Configuration', icon: Settings },
]

export function HoneypotPage({ path, onNavigate }: HoneypotPageProps) {
  const activeView = views.find((view) => view.path === path)?.id ?? 'overview'
  const [query, setQuery] = useState('')
  const normalizedQuery = query.trim().toLowerCase()
  const visibleEvents = honeypotEvents.filter((event) => !normalizedQuery || `${event.member} ${event.userId} ${event.action} ${event.dm} ${event.trigger}`.toLowerCase().includes(normalizedQuery))
  const events = usePagination(visibleEvents)
  const title = activeView === 'overview' ? 'Honeypot overview' : activeView === 'events' ? 'Honeypot events' : 'Honeypot configuration'

  return <div className="secondary-workspace"><aside className="secondary-navigation"><nav className="secondary-menu" aria-label="Honeypot pages"><div className="secondary-menu-title">Honeypot</div>{views.map((view) => { const Icon = view.icon; return <a key={view.id} className={`secondary-menu-item${activeView === view.id ? ' active' : ''}`} href={view.path} aria-current={activeView === view.id ? 'page' : undefined} onClick={(event) => { event.preventDefault(); setQuery(''); onNavigate(view.path) }}><Icon size={18} /><span>{view.label}</span></a> })}</nav></aside><section className="secondary-page"><header className="page-header"><div><h1 className="page-title">{title}</h1><p className="page-description">{description(activeView)}</p></div>{activeView === 'overview' ? <button className="button" type="button"><Refresh size={15} />Refresh</button> : null}</header>{activeView === 'overview' ? <Overview /> : activeView === 'events' ? <><TableToolbar placeholder="Search honeypot events" query={query} onQueryChange={setQuery} filters={['All events', 'Kick', 'Ban', 'Skipped', 'DM sent', 'DM not sent']} sorts={['Newest first', 'Oldest first', 'Member']} /><Events rows={events.items} pagination={events.pagination} /></> : <Configuration />}</section></div>
}

function Overview() {
  const [hoverTimestamp, setHoverTimestamp] = useState<number | null>(null)
  return <><section className="stats-summary honeypot-summary"><Summary label="State" value="Enabled" /><Summary label="Default action" value="Kick" /><Summary label="Triggers" value="47" /><Summary label="Removed" value="46" /><Summary label="Last trigger" value="18 min ago" /></section><DashboardChart title="Honeypot triggers" data={honeypotHistory} color="#f59e0b" unit="count" gapThresholdMs={36 * 60 * 60 * 1000} windowStart={honeypotHistory[0].timestamp} windowEnd={honeypotHistory.at(-1)!.timestamp} hoverTimestamp={hoverTimestamp} onHoverChange={setHoverTimestamp} /><section className="honeypot-recent"><h2 className="section-title">Recent events</h2><Events rows={honeypotEvents.slice(0, 5)} /></section></>
}

function Events({ rows, pagination }: { rows: HoneypotEvent[]; pagination?: ReturnType<typeof usePagination<HoneypotEvent>>['pagination'] }) {
  return <div className="table-shell"><table className="posts-table honeypot-events-table"><thead><tr><th>User</th><th>User ID</th><th>Action</th><th>DM</th><th>Trigger</th><th>Triggered</th></tr></thead><tbody>{rows.map((event) => <tr key={event.id}><td><div className="owner"><img loading="lazy" className="owner-avatar" src={event.avatarUrl} alt="" />{event.member}</div></td><td><code className="database-object-name">{event.userId}</code></td><td><span className="metadata-badge">{event.action}</span></td><td><span className={`status ${event.dm === 'Sent' ? 'solved' : ''}`}>{event.dm}</span></td><td>{event.trigger}</td><td>{event.triggeredAt}</td></tr>)}</tbody></table>{pagination ? <TablePagination {...pagination} /> : null}</div>
}

function Configuration() {
  return <div className="configuration-list"><ConfigurationRow label="Honeypot protection" description="Kicks non-bot members that send a message in the configured trap channel." value="Enabled" badge /><ConfigurationRow label="Honeypot channel" description="The single Discord channel monitored as a spam trap from the environment JSON configuration." value="#general-chat" /><ConfigurationRow label="Default action" description="Configured in the environment JSON and applied when a member triggers the honeypot." value="Kick" /><ConfigurationRow label="Log channel" description="Receives the result of each honeypot moderation action." value="#honeypot-logs" /><ConfigurationRow label="Direct message" description="Explains why the member was removed after triggering the honeypot." value="Enabled" badge /><ConfigurationRow label="Message deletion window" description="Deletes recent messages from the kicked member when the action runs." value="1 hour" /></div>
}

function Summary({ label, value }: { label: string; value: string }) {
  return <div><span>{label}</span><strong>{value}</strong></div>
}

function description(view: HoneypotView) {
  if (view === 'events') return 'Members detected and moderated through the configured honeypot channel'
  if (view === 'configuration') return 'Moderation behavior, messages, and deletion safeguards'
  return 'Spam traps that detect compromised accounts and automated spam'
}
