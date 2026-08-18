import { useState } from 'react'
import { Activity, List, Settings, UserTag } from 'reicon-react'
import { ConfigurationRow } from '../../components/settings/ConfigurationRow'
import { TablePagination } from '../../components/tables/TablePagination'
import { TableToolbar } from '../../components/tables/TableToolbar'
import { usePagination } from '../../components/tables/usePagination'
import { DashboardChart } from '../stats/DashboardChart'
import { type SelfRoleEvent, useSelfRoles } from './useSelfRoles'

type SelfRolesPageProps = { path: string; onNavigate: (path: string) => void }
type View = 'overview' | 'activity' | 'configuration'
type Range = 1 | 7 | 30

const views: { id: View; path: string; label: string; icon: typeof UserTag }[] = [
  { id: 'overview', path: '/self-roles', label: 'Overview', icon: Activity },
  { id: 'activity', path: '/self-roles/activity', label: 'Activity', icon: List },
  { id: 'configuration', path: '/self-roles/configuration', label: 'Configuration', icon: Settings },
]

export function SelfRolesPage({ path, onNavigate }: SelfRolesPageProps) {
  const activeView = views.find((view) => view.path === path)?.id ?? 'overview'
  const [range, setRange] = useState<Range>(30)
  const [query, setQuery] = useState('')
  const snapshot = useSelfRoles()
  const normalizedQuery = query.trim().toLowerCase()
  const visibleEvents = (snapshot?.events ?? []).filter((event) => !normalizedQuery || `${event.user} ${event.userId} ${event.group} ${event.role ?? ''} ${event.action}`.toLowerCase().includes(normalizedQuery))
  const events = usePagination(visibleEvents)
  const title = activeView === 'overview' ? 'Self roles overview' : activeView === 'activity' ? 'Self role activity' : 'Self role configuration'

  return <div className="secondary-workspace"><aside className="secondary-navigation"><nav className="secondary-menu" aria-label="Self role pages"><div className="secondary-menu-title">Self roles</div>{views.map((view) => { const Icon = view.icon; return <a key={view.id} className={`secondary-menu-item${activeView === view.id ? ' active' : ''}`} href={view.path} aria-current={activeView === view.id ? 'page' : undefined} onClick={(event) => { event.preventDefault(); setQuery(''); onNavigate(view.path) }}><Icon size={18} /><span>{view.label}</span></a> })}</nav></aside><section className="secondary-page"><header className="page-header"><div><h1 className="page-title">{title}</h1><p className="page-description">{description(activeView)}</p></div>{activeView === 'overview' ? <div className="range-selector">{([1, 7, 30] as Range[]).map((days) => <button key={days} className={range === days ? 'active' : ''} type="button" onClick={() => setRange(days)}>{days}d</button>)}</div> : null}</header>{activeView === 'overview' ? <Overview snapshot={snapshot} range={range} /> : activeView === 'activity' ? <><TableToolbar placeholder="Search self role activity" query={query} onQueryChange={setQuery} filters={['All activity', 'Added', 'Removed']} sorts={['Newest first', 'Oldest first', 'Member']} /><ActivityTable rows={events.items} pagination={events.pagination} /></> : <Configuration snapshot={snapshot} />}</section></div>
}

function Overview({ snapshot, range }: { snapshot: ReturnType<typeof useSelfRoles>; range: Range }) {
  const [hoverTimestamp, setHoverTimestamp] = useState<number | null>(null)
  const end = Date.now(); const start = end - range * 24 * 60 * 60 * 1_000
  return <><section className="stats-summary"><Metric label="State" value={snapshot?.summary.enabled ? 'Enabled' : 'Disabled'} /><Metric label="Added today" value={String(snapshot?.summary.additionsToday ?? 0)} /><Metric label="Removed today" value={String(snapshot?.summary.removalsToday ?? 0)} /><Metric label="Members" value={String(snapshot?.summary.uniqueMembers ?? 0)} /><Metric label="Groups" value={String(snapshot?.summary.groups ?? 0)} /><Metric label="Available roles" value={String(snapshot?.summary.roles ?? 0)} /></section><DashboardChart title="Self role changes" data={snapshot?.history ?? []} color="#915ef9" unit="count" gapThresholdMs={36 * 60 * 60 * 1_000} windowStart={start} windowEnd={end} hoverTimestamp={hoverTimestamp} onHoverChange={setHoverTimestamp} /><section className="contributors-recent"><h2 className="section-title">Recent activity</h2><ActivityTable rows={snapshot?.events.slice(0, 5) ?? []} /></section></>
}

function ActivityTable({ rows, pagination }: { rows: SelfRoleEvent[]; pagination?: ReturnType<typeof usePagination<SelfRoleEvent>>['pagination'] }) {
  return <div className="table-shell"><table className="posts-table"><thead><tr><th>Member</th><th>User ID</th><th>Group</th><th>Role</th><th>Action</th><th>Changed</th></tr></thead><tbody>{rows.map((event) => <tr key={event.id}><td><div className="owner"><img loading="lazy" className="owner-avatar" src={event.avatarUrl ?? 'https://cdn.discordapp.com/embed/avatars/0.png'} alt="" />{event.user}</div></td><td><code className="database-object-name">{event.userId}</code></td><td>{event.group}</td><td>{event.role ?? 'All roles'}</td><td><span className={`status ${event.action === 'Added' ? 'solved' : ''}`}>{event.action}</span></td><td>{formatTime(event.createdAt)}</td></tr>)}</tbody></table>{pagination ? <TablePagination {...pagination} /> : null}</div>
}

function Configuration({ snapshot }: { snapshot: ReturnType<typeof useSelfRoles> }) {
  const config = snapshot?.configuration
  return <div className="configuration-list"><ConfigurationRow label="Self roles" description="Lets members manage approved access and notification roles without moderator assistance." value={config?.enabled ? 'Enabled' : 'Disabled'} badge={config?.enabled} /><ConfigurationRow label="Roles channel" description="Channel containing the persistent access-management panel." value={config?.channelId ?? 'Not configured'} />{(config?.groups ?? []).map((group) => <ConfigurationRow key={group.key} label={group.label} description={group.roles.map((role) => role.description ? `${role.label} — ${role.description}` : role.label).join(', ')} value={`${group.roles.length} ${group.roles.length === 1 ? 'role' : 'roles'}`} />)}</div>
}

function Metric({ label, value }: { label: string; value: string }) { return <div><span>{label}</span><strong>{value}</strong></div> }
function formatTime(timestamp: number) { return new Date(timestamp * 1_000).toLocaleString('en-US', { month: 'short', day: 'numeric', hour: 'numeric', minute: '2-digit' }) }
function description(view: View) { if (view === 'activity') return 'Member role selections and removals from Discord'; if (view === 'configuration') return 'JSON-backed self-role groups, roles, and panel channel'; return 'Member-managed Discord role activity and availability' }
