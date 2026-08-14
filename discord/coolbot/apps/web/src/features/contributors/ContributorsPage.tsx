import { useState } from 'react'
import { Activity, Award, List, Refresh, Settings } from 'reicon-react'
import { ConfigurationRow } from '../../components/settings/ConfigurationRow'
import { TablePagination } from '../../components/tables/TablePagination'
import { TableToolbar } from '../../components/tables/TableToolbar'
import { usePagination } from '../../components/tables/usePagination'
import { DashboardChart } from '../stats/DashboardChart'
import { contributorClaims, contributorRepositories, contributors, type Contributor, type ContributorRepository } from './contributorData'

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
  const normalizedQuery = query.trim().toLowerCase()
  const visibleContributors = contributors.filter((contributor) => !normalizedQuery || `${contributor.github} ${contributor.discord} ${contributor.role}`.toLowerCase().includes(normalizedQuery))
  const visibleRepositories = contributorRepositories.filter((repository) => !normalizedQuery || `${repository.name} ${repository.state}`.toLowerCase().includes(normalizedQuery))
  const contributorPage = usePagination(visibleContributors)
  const repositoryPage = usePagination(visibleRepositories)
  const title = activeView === 'overview' ? 'Contributors overview' : activeView === 'contributors' ? 'Contributors' : activeView === 'repositories' ? 'Repositories' : 'Contributor configuration'

  return <div className="secondary-workspace"><aside className="secondary-navigation"><nav className="secondary-menu" aria-label="Contributor pages"><div className="secondary-menu-title">Contributors</div>{views.map((view) => { const Icon = view.icon; return <a key={view.id} className={`secondary-menu-item${activeView === view.id ? ' active' : ''}`} href={view.path} aria-current={activeView === view.id ? 'page' : undefined} onClick={(event) => { event.preventDefault(); setQuery(''); onNavigate(view.path) }}><Icon size={18} /><span>{view.label}</span></a> })}</nav></aside><section className="secondary-page"><header className="page-header"><div><h1 className="page-title">{title}</h1><p className="page-description">{description(activeView)}</p></div>{activeView === 'overview' || activeView === 'repositories' ? <button className="button" type="button"><Refresh size={15} />Sync contributors</button> : null}</header>{activeView === 'overview' ? <Overview /> : activeView === 'contributors' ? <><TableToolbar placeholder="Search contributors" query={query} onQueryChange={setQuery} filters={['All contributors', 'Role granted', 'Not claimed']} sorts={['Recently claimed', 'GitHub username', 'Most repositories']} /><ContributorTable rows={contributorPage.items} pagination={contributorPage.pagination} /></> : activeView === 'repositories' ? <><TableToolbar placeholder="Search repositories" query={query} onQueryChange={setQuery} filters={['All repositories', 'Synced', 'Failed']} sorts={['Most contributors', 'Recently synced', 'Name']} /><RepositoryTable rows={repositoryPage.items} pagination={repositoryPage.pagination} /></> : <Configuration />}</section></div>
}

function Overview() {
  const [hoverTimestamp, setHoverTimestamp] = useState<number | null>(null)
  return <><section className="stats-summary"><Metric label="Eligible contributors" value="914" /><Metric label="Role holders" value="386" /><Metric label="Claims today" value="5" /><Metric label="Failed claims today" value="2" /><Metric label="Repositories" value="5" /><Metric label="Last sync" value="6h ago" /></section><DashboardChart title="Contributor role claims" data={contributorClaims} color="#22c55e" unit="count" gapThresholdMs={36 * 60 * 60 * 1000} windowStart={contributorClaims[0].timestamp} windowEnd={contributorClaims.at(-1)!.timestamp} hoverTimestamp={hoverTimestamp} onHoverChange={setHoverTimestamp} /><section className="contributors-recent"><h2 className="section-title">Recently claimed</h2><ContributorTable rows={contributors.filter((contributor) => contributor.role === 'Granted').slice(0, 5)} /></section></>
}

function ContributorTable({ rows, pagination }: { rows: Contributor[]; pagination?: ReturnType<typeof usePagination<Contributor>>['pagination'] }) {
  return <div className="table-shell"><table className="posts-table contributors-table"><thead><tr><th>GitHub account</th><th>Discord member</th><th>Repositories</th><th>Contributor role</th><th>Claimed</th></tr></thead><tbody>{rows.map((contributor) => <tr key={contributor.id}><td><code className="database-object-name">@{contributor.github}</code></td><td>{contributor.role === 'Granted' ? <div className="owner"><img className="owner-avatar" src={contributor.avatarUrl} alt="" />{contributor.discord}</div> : contributor.discord}</td><td>{contributor.repositories}</td><td><span className={`status ${contributor.role === 'Granted' ? 'solved' : ''}`}>{contributor.role}</span></td><td>{contributor.claimedAt}</td></tr>)}</tbody></table>{pagination ? <TablePagination {...pagination} /> : null}</div>
}

function RepositoryTable({ rows, pagination }: { rows: ContributorRepository[]; pagination: ReturnType<typeof usePagination<ContributorRepository>>['pagination'] }) {
  return <div className="table-shell"><table className="posts-table repositories-table"><thead><tr><th>Repository</th><th>Eligible contributors</th><th>Last sync</th><th>State</th></tr></thead><tbody>{rows.map((repository) => <tr key={repository.name}><td><code className="database-object-name">{repository.name}</code></td><td>{repository.contributors.toLocaleString()}</td><td>{repository.lastSync}</td><td><span className={`status ${repository.state === 'Synced' ? 'solved' : 'danger'}`}>{repository.state}</span></td></tr>)}</tbody></table><TablePagination {...pagination} /></div>
}

function Configuration() {
  return <div className="configuration-list"><ConfigurationRow label="Contributor roles" description="Allows verified contributors to claim the configured Discord role." value="Enabled" badge /><ConfigurationRow label="Contributors channel" description="Channel containing the persistent contributor role claim message." value="#contributors" /><ConfigurationRow label="Contributor role" description="Discord role granted after GitHub ownership and contribution eligibility are verified." value="Contributor" /><ConfigurationRow label="Repositories" description="GitHub repositories included when checking contributor eligibility." value="5 repositories" /><ConfigurationRow label="Automatic sync" description="Refreshes eligible contributor snapshots from the GitHub API." value="Every 12 hours" /><ConfigurationRow label="GitHub ownership" description="Verifies account ownership with a temporary token in the member's GitHub bio." value="Required" /><ConfigurationRow label="Token expiry" description="Maximum time allowed to complete GitHub account ownership verification." value="5 minutes" /></div>
}

function Metric({ label, value }: { label: string; value: string }) {
  return <div><span>{label}</span><strong>{value}</strong></div>
}

function description(view: ContributorView) {
  if (view === 'contributors') return 'GitHub contributors eligible for or currently holding the Discord role'
  if (view === 'repositories') return 'Configured GitHub repositories and contributor synchronization state'
  if (view === 'configuration') return 'JSON-backed contributor role, repository, and GitHub verification settings'
  return 'GitHub contribution eligibility and Discord contributor role claims'
}
