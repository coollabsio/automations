import { useEffect, useState } from 'react'
import { Activity, Award, CheckCircle, List, Refresh, Settings } from 'reicon-react'
import { ConfigurationRow } from '../../components/settings/ConfigurationRow'
import { TablePagination } from '../../components/tables/TablePagination'
import { TableToolbar } from '../../components/tables/TableToolbar'
import { usePagination } from '../../components/tables/usePagination'
import { DashboardChart } from '../stats/DashboardChart'
import { synchronizeContributors, type Contributor, type ContributorRepository, useContributors } from './useContributors'

type ContributorsPageProps = { path: string; onNavigate: (path: string) => void }
type ContributorView = 'overview' | 'contributors' | 'repositories' | 'configuration'

const views: { id: ContributorView; path: string; label: string; icon: typeof Award }[] = [
  { id: 'overview', path: '/contributors', label: 'Overview', icon: Activity },
  { id: 'contributors', path: '/contributors/people', label: 'Contributors', icon: Award },
  { id: 'repositories', path: '/contributors/repositories', label: 'Repositories', icon: List },
  { id: 'configuration', path: '/contributors/configuration', label: 'Configuration', icon: Settings },
]

export function ContributorsPage({ path, onNavigate }: ContributorsPageProps) {
  const activeView = views.find((view) => view.path === path)?.id ?? 'overview'
  const [query, setQuery] = useState('')
  const [syncing, setSyncing] = useState(false)
  const [toast, setToast] = useState<{ message: string; tone: 'success' | 'error' } | null>(null)
  const { snapshot, refresh } = useContributors()
  const contributors = snapshot?.contributors ?? []
  const contributorRepositories = snapshot?.repositories ?? []
  const normalizedQuery = query.trim().toLowerCase()
  const visibleContributors = contributors.filter((contributor) => !normalizedQuery || `${contributor.github ?? ''} ${contributor.discord} ${contributor.discordId} ${contributor.grantedBy}`.toLowerCase().includes(normalizedQuery))
  const visibleRepositories = contributorRepositories.filter((repository) => !normalizedQuery || `${repository.name} ${repository.state}`.toLowerCase().includes(normalizedQuery))
  const contributorPage = usePagination(visibleContributors)
  const repositoryPage = usePagination(visibleRepositories)
  const title = activeView === 'overview' ? 'Contributors overview' : activeView === 'contributors' ? 'Contributors' : activeView === 'repositories' ? 'Repositories' : 'Contributor configuration'
  useEffect(() => { if (!toast) return; const timer = window.setTimeout(() => setToast(null), 4_000); return () => window.clearTimeout(timer) }, [toast])
  async function synchronize() { setSyncing(true); try { const count = await synchronizeContributors(); await refresh(); setToast({ message: `Synchronized ${count.toLocaleString()} contributors.`, tone: 'success' }) } catch (error) { setToast({ message: error instanceof Error ? error.message : 'Synchronization failed.', tone: 'error' }) } finally { setSyncing(false) } }

  return <div className="secondary-workspace">{toast ? <div className={`dashboard-toast ${toast.tone}`} role={toast.tone === 'error' ? 'alert' : 'status'}><CheckCircle size={16} /><span>{toast.message}</span></div> : null}<aside className="secondary-navigation"><nav className="secondary-menu" aria-label="Contributor pages"><div className="secondary-menu-title">Contributors</div>{views.map((view) => { const Icon = view.icon; return <a key={view.id} className={`secondary-menu-item${activeView === view.id ? ' active' : ''}`} href={view.path} aria-current={activeView === view.id ? 'page' : undefined} onClick={(event) => { event.preventDefault(); setQuery(''); onNavigate(view.path) }}><Icon size={18} /><span>{view.label}</span></a> })}</nav></aside><section className="secondary-page"><header className="page-header"><div><h1 className="page-title">{title}</h1><p className="page-description">{description(activeView)}</p></div>{activeView === 'overview' || activeView === 'repositories' ? <button className="button" type="button" disabled={syncing} onClick={() => void synchronize()}><Refresh size={15} />{syncing ? 'Synchronizing…' : 'Sync contributors'}</button> : null}</header>{activeView === 'overview' ? <Overview snapshot={snapshot} /> : activeView === 'contributors' ? <><TableToolbar placeholder="Search contributors" query={query} onQueryChange={setQuery} filters={['All contributors', 'GitHub verification', 'Manual']} sorts={['Recently granted', 'Discord member', 'Most repositories']} /><ContributorTable rows={contributorPage.items} pagination={contributorPage.pagination} /></> : activeView === 'repositories' ? <><TableToolbar placeholder="Search repositories" query={query} onQueryChange={setQuery} filters={['All repositories', 'Synced', 'Failed']} sorts={['Most contributors', 'Recently synced', 'Name']} /><RepositoryTable rows={repositoryPage.items} pagination={repositoryPage.pagination} /></> : <Configuration snapshot={snapshot} />}</section></div>
}

function Overview({ snapshot }: { snapshot: ReturnType<typeof useContributors>['snapshot'] }) {
  const [hoverTimestamp, setHoverTimestamp] = useState<number | null>(null)
  const end = Date.now(); const start = end - 30 * 24 * 60 * 60 * 1_000
  return <><section className="stats-summary"><Metric label="Role holders" value={String(snapshot?.summary.roleHolders ?? 0)} /><Metric label="GitHub verified" value={String(snapshot?.summary.githubVerified ?? 0)} /><Metric label="Manual grants" value={String(snapshot?.summary.manualGrants ?? 0)} /><Metric label="Claims today" value={String(snapshot?.summary.claimsToday ?? 0)} /><Metric label="Repositories" value={String(snapshot?.summary.repositories ?? 0)} /><Metric label="Last sync" value={snapshot?.summary.lastSyncAt ? relativeTime(snapshot.summary.lastSyncAt) : 'Never'} /></section><DashboardChart title="Contributor role claims" data={snapshot?.history ?? []} color="#22c55e" unit="count" gapThresholdMs={36 * 60 * 60 * 1000} windowStart={start} windowEnd={end} hoverTimestamp={hoverTimestamp} onHoverChange={setHoverTimestamp} /><section className="contributors-recent"><h2 className="section-title">Recent role grants</h2><ContributorTable rows={snapshot?.contributors.slice(0, 5) ?? []} /></section></>
}

function ContributorTable({ rows, pagination }: { rows: Contributor[]; pagination?: ReturnType<typeof usePagination<Contributor>>['pagination'] }) {
  return <div className="table-shell"><table className="posts-table contributors-table"><thead><tr><th>Discord member</th><th>User ID</th><th>GitHub account</th><th>Repositories</th><th>Granted through</th><th>Granted</th></tr></thead><tbody>{rows.map((contributor) => <tr key={contributor.id}><td><div className="owner"><img loading="lazy" className="owner-avatar" src={contributor.avatarUrl ?? 'https://cdn.discordapp.com/embed/avatars/0.png'} alt="" />{contributor.discord}</div></td><td><code className="database-object-name">{contributor.discordId}</code></td><td>{contributor.github ? <code className="database-object-name">@{contributor.github}</code> : '—'}</td><td>{contributor.repositories ?? '—'}</td><td><span className="metadata-badge">{contributor.grantedBy}</span></td><td>{formatTime(contributor.grantedAt)}</td></tr>)}</tbody></table>{pagination ? <TablePagination {...pagination} /> : null}</div>
}

function RepositoryTable({ rows, pagination }: { rows: ContributorRepository[]; pagination: ReturnType<typeof usePagination<ContributorRepository>>['pagination'] }) {
  return <div className="table-shell"><table className="posts-table repositories-table"><thead><tr><th>Repository</th><th>Eligible contributors</th><th>Last sync</th><th>State</th></tr></thead><tbody>{rows.map((repository) => <tr key={repository.name} title={repository.error ?? undefined}><td><code className="database-object-name">{repository.name}</code></td><td>{repository.contributors.toLocaleString()}</td><td>{repository.lastSyncAt ? formatTime(repository.lastSyncAt) : 'Never'}</td><td><span className={`status ${repository.state === 'synced' ? 'solved' : 'danger'}`}>{repository.state === 'synced' ? 'Synced' : 'Failed'}</span></td></tr>)}</tbody></table><TablePagination {...pagination} /></div>
}

function Configuration({ snapshot }: { snapshot: ReturnType<typeof useContributors>['snapshot'] }) {
  const config = snapshot?.configuration
  return <div className="configuration-list"><ConfigurationRow label="Contributor roles" description="Allows verified contributors to claim the configured Discord role." value={config?.enabled ? 'Enabled' : 'Disabled'} badge={config?.enabled} /><ConfigurationRow label="Contributor role" description="Discord role granted after GitHub ownership and contribution eligibility are verified." value={config?.roleId ?? 'Not configured'} /><ConfigurationRow label="Repositories" description="GitHub repositories included when checking contributor eligibility." value={`${config?.repositoryCount ?? 0} repositories`} /><ConfigurationRow label="Automatic sync" description="Refreshes eligible contributor snapshots from the GitHub API." value={`Every ${config?.syncHours ?? 0} hours`} /><ConfigurationRow label="GitHub ownership" description="Verifies account ownership with a temporary token in the member's GitHub bio." value="Required" /><ConfigurationRow label="Token expiry" description="Maximum time allowed to complete GitHub account ownership verification." value={`${config?.verificationExpiryMinutes ?? 0} minutes`} /></div>
}
function formatTime(timestamp: number) { return new Date(timestamp * 1_000).toLocaleString('en-US', { month: 'short', day: 'numeric', hour: 'numeric', minute: '2-digit' }) }
function relativeTime(timestamp: number) { const seconds = Math.max(0, Math.floor(Date.now() / 1_000 - timestamp)); if (seconds < 60) return 'Just now'; if (seconds < 3_600) return `${Math.floor(seconds / 60)} min ago`; if (seconds < 86_400) return `${Math.floor(seconds / 3_600)} hr ago`; return formatTime(timestamp) }

function Metric({ label, value }: { label: string; value: string }) {
  return <div><span>{label}</span><strong>{value}</strong></div>
}

function description(view: ContributorView) {
  if (view === 'contributors') return 'Discord members currently holding the Contributor role'
  if (view === 'repositories') return 'Configured GitHub repositories and contributor synchronization state'
  if (view === 'configuration') return 'JSON-backed contributor role, repository, and GitHub verification settings'
  return 'GitHub contribution eligibility and Discord contributor role claims'
}
