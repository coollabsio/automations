import { useState } from 'react'
import { Activity, List, Refresh, Settings, ShieldCheck } from 'reicon-react'
import { ConfigurationRow } from '../../components/settings/ConfigurationRow'
import { TablePagination } from '../../components/tables/TablePagination'
import { TableToolbar } from '../../components/tables/TableToolbar'
import { usePagination } from '../../components/tables/usePagination'
import { DashboardChart } from '../stats/DashboardChart'
import { verificationAttempts, verificationHistory, type VerificationAttempt } from './verificationData'

type VerificationPageProps = { path: string; onNavigate: (path: string) => void }
type VerificationView = 'overview' | 'attempts' | 'configuration'

const views: { id: VerificationView; path: string; label: string; icon: typeof ShieldCheck }[] = [
  { id: 'overview', path: '/verification', label: 'Overview', icon: Activity },
  { id: 'attempts', path: '/verification/attempts', label: 'Attempts', icon: List },
  { id: 'configuration', path: '/verification/configuration', label: 'Configuration', icon: Settings },
]

export function VerificationPage({ path, onNavigate }: VerificationPageProps) {
  const activeView = views.find((view) => view.path === path)?.id ?? 'overview'
  const [query, setQuery] = useState('')
  const normalizedQuery = query.trim().toLowerCase()
  const visibleAttempts = verificationAttempts.filter((attempt) => !normalizedQuery || `${attempt.user} ${attempt.userId} ${attempt.result} ${attempt.method}`.toLowerCase().includes(normalizedQuery))
  const attempts = usePagination(visibleAttempts)
  const title = activeView === 'overview' ? 'Verification overview' : activeView === 'attempts' ? 'Verification attempts' : 'Verification configuration'

  return <div className="secondary-workspace"><aside className="secondary-navigation"><nav className="secondary-menu" aria-label="Verification pages"><div className="secondary-menu-title">Verification</div>{views.map((view) => { const Icon = view.icon; return <a key={view.id} className={`secondary-menu-item${activeView === view.id ? ' active' : ''}`} href={view.path} aria-current={activeView === view.id ? 'page' : undefined} onClick={(event) => { event.preventDefault(); setQuery(''); onNavigate(view.path) }}><Icon size={18} /><span>{view.label}</span></a> })}</nav></aside><section className="secondary-page"><header className="page-header"><div><h1 className="page-title">{title}</h1><p className="page-description">{description(activeView)}</p></div>{activeView === 'overview' ? <button className="button" type="button"><Refresh size={15} />Refresh</button> : null}</header>{activeView === 'overview' ? <Overview /> : activeView === 'attempts' ? <><TableToolbar placeholder="Search verification attempts" query={query} onQueryChange={setQuery} filters={['All attempts', 'Verified', 'Pending', 'Failed', 'Expired', 'Bypassed']} sorts={['Newest first', 'Oldest first', 'Most attempts']} /><Attempts rows={attempts.items} pagination={attempts.pagination} /></> : <Configuration />}</section></div>
}

function Overview() {
  const [hoverTimestamp, setHoverTimestamp] = useState<number | null>(null)
  return <><section className="stats-summary"><Summary label="State" value="Enabled" /><Summary label="Verified today" value="137" /><Summary label="Pending" value="12" /><Summary label="Failed today" value="8" /><Summary label="Completion rate" value="94.5%" /><Summary label="Average time" value="2m 18s" /></section><DashboardChart title="Successful verifications" data={verificationHistory} color="#22c55e" unit="count" gapThresholdMs={36 * 60 * 60 * 1000} windowStart={verificationHistory[0].timestamp} windowEnd={verificationHistory.at(-1)!.timestamp} hoverTimestamp={hoverTimestamp} onHoverChange={setHoverTimestamp} /><section className="verification-recent"><h2 className="section-title">Recent attempts</h2><Attempts rows={verificationAttempts.slice(0, 5)} /></section></>
}

function Attempts({ rows, pagination }: { rows: VerificationAttempt[]; pagination?: ReturnType<typeof usePagination<VerificationAttempt>>['pagination'] }) {
  return <div className="table-shell"><table className="posts-table verification-table"><thead><tr><th>User</th><th>User ID</th><th>Result</th><th>Method</th><th>Attempts</th><th>Joined</th><th>Completed</th></tr></thead><tbody>{rows.map((attempt) => <tr key={attempt.id}><td><div className="owner"><img className="owner-avatar" src={attempt.avatarUrl} alt="" />{attempt.user}</div></td><td><code className="database-object-name">{attempt.userId}</code></td><td><span className={`status ${resultTone(attempt.result)}`}>{attempt.result}</span></td><td><span className="metadata-badge">{attempt.method}</span></td><td>{attempt.attempts}</td><td>{attempt.joinedAt}</td><td>{attempt.completedAt}</td></tr>)}</tbody></table>{pagination ? <TablePagination {...pagination} /> : null}</div>
}

function Configuration() {
  return <div className="configuration-list"><ConfigurationRow label="Verification" description="Requires new members to complete verification before receiving community access." value="Enabled" badge /><ConfigurationRow label="Verification channel" description="Channel containing the persistent verification message and challenge entry point." value="#verify" /><ConfigurationRow label="Verified role" description="Role granted after a member successfully completes verification." value="Verified" /><ConfigurationRow label="Restricted role" description="Role limiting server access until verification is completed." value="Unverified" /><ConfigurationRow label="Method" description="Presents a randomized interactive challenge to each new member." value="Challenge" /><ConfigurationRow label="Verification timeout" description="Time available before a pending verification attempt expires." value="30 minutes" /><ConfigurationRow label="Retry cooldown" description="Wait required after a failed challenge before another attempt can begin." value="5 minutes" /><ConfigurationRow label="Maximum attempts" description="Failed challenges allowed before moderator assistance is required." value="3 attempts" /><ConfigurationRow label="Minimum account age" description="Discord accounts younger than this require moderator review." value="24 hours" /><ConfigurationRow label="Failure action" description="Action applied after the maximum number of failed attempts." value="Require moderator" /><ConfigurationRow label="Log channel" description="Receives verification completions, failures, expirations, and bypasses." value="#verification-logs" /><ConfigurationRow label="Direct messages" description="Notifies members about successful, failed, and expired verification attempts." value="Enabled" badge /><ConfigurationRow label="Bypasses" description="Bots and server administrators do not need to complete verification." value="Bots and administrators" /></div>
}

function Summary({ label, value }: { label: string; value: string }) {
  return <div><span>{label}</span><strong>{value}</strong></div>
}

function resultTone(result: VerificationAttempt['result']) {
  if (result === 'Verified') return 'solved'
  if (result === 'Pending') return 'open'
  if (result === 'Failed') return 'danger'
  if (result === 'Bypassed') return 'review'
  return ''
}

function description(view: VerificationView) {
  if (view === 'attempts') return 'New member verification results and retry history'
  if (view === 'configuration') return 'JSON-backed verification roles, challenge limits, and member notifications'
  return 'Verification activity and access readiness for new community members'
}
