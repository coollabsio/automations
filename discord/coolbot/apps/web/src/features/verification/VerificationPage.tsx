import { useState } from 'react'
import { Activity, List, Settings, ShieldCheck } from 'reicon-react'
import { ConfigurationRow } from '../../components/settings/ConfigurationRow'
import { TablePagination } from '../../components/tables/TablePagination'
import { TableToolbar } from '../../components/tables/TableToolbar'
import { usePagination } from '../../components/tables/usePagination'
import { DashboardChart } from '../stats/DashboardChart'
import { type VerificationAttempt, useVerification } from './useVerification'

type VerificationPageProps = { path: string; onNavigate: (path: string) => void }
type VerificationView = 'overview' | 'attempts' | 'configuration'
type Range = 1 | 7 | 30

const views: { id: VerificationView; path: string; label: string; icon: typeof ShieldCheck }[] = [
  { id: 'overview', path: '/verification', label: 'Overview', icon: Activity },
  { id: 'attempts', path: '/verification/attempts', label: 'Attempts', icon: List },
  { id: 'configuration', path: '/verification/configuration', label: 'Configuration', icon: Settings },
]

export function VerificationPage({ path, onNavigate }: VerificationPageProps) {
  const activeView = views.find((view) => view.path === path)?.id ?? 'overview'
  const [range, setRange] = useState<Range>(30)
  const [query, setQuery] = useState('')
  const snapshot = useVerification()
  const verificationAttempts = snapshot?.attempts ?? []
  const normalizedQuery = query.trim().toLowerCase()
  const visibleAttempts = verificationAttempts.filter((attempt) => !normalizedQuery || `${attempt.user} ${attempt.userId} ${attempt.result}`.toLowerCase().includes(normalizedQuery))
  const attempts = usePagination(visibleAttempts)
  const title = activeView === 'overview' ? 'Verification overview' : activeView === 'attempts' ? 'Verification attempts' : 'Verification configuration'

  return <div className="secondary-workspace"><aside className="secondary-navigation"><nav className="secondary-menu" aria-label="Verification pages"><div className="secondary-menu-title">Verification</div>{views.map((view) => { const Icon = view.icon; return <a key={view.id} className={`secondary-menu-item${activeView === view.id ? ' active' : ''}`} href={view.path} aria-current={activeView === view.id ? 'page' : undefined} onClick={(event) => { event.preventDefault(); setQuery(''); onNavigate(view.path) }}><Icon size={18} /><span>{view.label}</span></a> })}</nav></aside><section className="secondary-page"><header className="page-header"><div><h1 className="page-title">{title}</h1><p className="page-description">{description(activeView)}</p></div>{activeView === 'overview' ? <div className="range-selector">{([1, 7, 30] as Range[]).map((days) => <button key={days} className={range === days ? 'active' : ''} type="button" onClick={() => setRange(days)}>{days}d</button>)}</div> : null}</header>{activeView === 'overview' ? <Overview snapshot={snapshot} range={range} /> : activeView === 'attempts' ? <><TableToolbar placeholder="Search verification attempts" query={query} onQueryChange={setQuery} filters={['All attempts', 'Verified', 'Failed']} sorts={['Newest first', 'Oldest first', 'Member']} /><Attempts rows={attempts.items} pagination={attempts.pagination} /></> : <Configuration snapshot={snapshot} />}</section></div>
}

function Overview({ snapshot, range }: { snapshot: ReturnType<typeof useVerification>; range: Range }) {
  const [hoverTimestamp, setHoverTimestamp] = useState<number | null>(null)
  const end = Date.now(); const start = end - range * 24 * 60 * 60 * 1_000
  const latest = snapshot?.attempts[0]?.completedAt
  return <><section className="stats-summary"><Summary label="State" value={snapshot?.summary.enabled ? 'Enabled' : 'Disabled'} /><Summary label="Verified today" value={String(snapshot?.summary.verifiedToday ?? 0)} /><Summary label="Failed today" value={String(snapshot?.summary.failedToday ?? 0)} /><Summary label="Completion rate" value={`${(snapshot?.summary.completionRate ?? 0).toFixed(1)}%`} /><Summary label="Recent verification" value={latest ? relativeTime(latest) : 'Never'} /></section><div className="stats-charts"><DashboardChart title="Successful verifications" data={snapshot?.successfulHistory ?? []} color="#22c55e" unit="count" gapThresholdMs={36 * 60 * 60 * 1000} windowStart={start} windowEnd={end} hoverTimestamp={hoverTimestamp} onHoverChange={setHoverTimestamp} /><DashboardChart title="Failed verifications" data={snapshot?.failedHistory ?? []} color="#f87171" unit="count" gapThresholdMs={36 * 60 * 60 * 1000} windowStart={start} windowEnd={end} hoverTimestamp={hoverTimestamp} onHoverChange={setHoverTimestamp} /></div><section className="verification-recent"><h2 className="section-title">Recent attempts</h2><Attempts rows={snapshot?.attempts.slice(0, 5) ?? []} /></section></>
}

function Attempts({ rows, pagination }: { rows: VerificationAttempt[]; pagination?: ReturnType<typeof usePagination<VerificationAttempt>>['pagination'] }) {
  return <div className="table-shell"><table className="posts-table verification-table"><thead><tr><th>User</th><th>User ID</th><th>Result</th><th>Joined</th><th>Completed</th></tr></thead><tbody>{rows.map((attempt) => <tr key={attempt.id} title={attempt.error ?? undefined}><td><div className="owner"><img loading="lazy" className="owner-avatar" src={attempt.avatarUrl ?? 'https://cdn.discordapp.com/embed/avatars/0.png'} alt="" />{attempt.user}</div></td><td><code className="database-object-name">{attempt.userId}</code></td><td><span className={`status ${resultTone(attempt.result)}`}>{attempt.result}</span></td><td>{attempt.joinedAt ? formatJoinedTime(attempt.joinedAt) : '—'}</td><td>{formatTime(attempt.completedAt)}</td></tr>)}</tbody></table>{pagination ? <TablePagination {...pagination} /> : null}</div>
}

function Configuration({ snapshot }: { snapshot: ReturnType<typeof useVerification> }) {
  return <div className="configuration-list"><ConfigurationRow label="Verification" description="Requires members to click the verification button before receiving community access." value={snapshot?.configuration.enabled ? 'Enabled' : 'Disabled'} badge={snapshot?.configuration.enabled} /><ConfigurationRow label="Verification channel" description="Channel containing the persistent Components V2 verification message." value={snapshot?.configuration.channelId ?? 'Not configured'} /><ConfigurationRow label="Member role" description="Role granted after a member clicks the verification button." value={snapshot?.configuration.roleId ?? 'Not configured'} /></div>
}

function Summary({ label, value }: { label: string; value: string }) {
  return <div><span>{label}</span><strong>{value}</strong></div>
}

function resultTone(result: VerificationAttempt['result']) {
  if (result === 'Verified') return 'solved'
  if (result === 'Failed') return 'danger'
  return ''
}
function formatTime(timestamp: number) { return new Date(timestamp * 1_000).toLocaleString('en-US', { month: 'short', day: 'numeric', hour: 'numeric', minute: '2-digit' }) }
function formatJoinedTime(timestamp: number) { return new Date(timestamp * 1_000).toLocaleString('en-US', { year: 'numeric', month: 'short', day: 'numeric', hour: 'numeric', minute: '2-digit' }) }
function relativeTime(timestamp: number) { const seconds = Math.max(0, Math.floor(Date.now() / 1_000 - timestamp)); if (seconds < 60) return 'Just now'; if (seconds < 3_600) return `${Math.floor(seconds / 60)} min ago`; if (seconds < 86_400) return `${Math.floor(seconds / 3_600)} hr ago`; return formatTime(timestamp) }

function description(view: VerificationView) {
  if (view === 'attempts') return 'New member verification results and completion history'
  if (view === 'configuration') return 'JSON-backed verification roles, timeout, and member notifications'
  return 'Verification activity and access readiness for new community members'
}
