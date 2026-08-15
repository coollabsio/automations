import { useState } from 'react'
import { AlertCircle, ChevronDown, FileText, InfoCircle, Settings } from 'reicon-react'
import { DiscordIcon } from '../../components/icons/DiscordIcon'
import { ConfigurationRow } from '../../components/settings/ConfigurationRow'
import { TablePagination } from '../../components/tables/TablePagination'
import { TableToolbar } from '../../components/tables/TableToolbar'
import { useSettings } from '../settings/useSettings'
import { type LogEntry, useLogs } from './useLogs'

type LogsPageProps = { path: string; onNavigate: (path: string) => void }
type LogView = 'all' | 'information' | 'errors' | 'configuration'

const views: { id: LogView; path: string; label: string; icon: typeof FileText }[] = [
  { id: 'all', path: '/logs', label: 'All activity', icon: FileText },
  { id: 'information', path: '/logs/information', label: 'Information', icon: InfoCircle },
  { id: 'errors', path: '/logs/errors', label: 'Errors', icon: AlertCircle },
  { id: 'configuration', path: '/logs/configuration', label: 'Configuration', icon: Settings },
]

export function LogsPage({ path, onNavigate }: LogsPageProps) {
  const activeView = views.find((view) => view.path === path)?.id ?? 'all'
  const [query, setQuery] = useState('')
  const [filter, setFilter] = useState('')
  const [page, setPage] = useState(1)
  const [pageSize, setPageSize] = useState(10)
  const [expandedId, setExpandedId] = useState<string | null>(null)
  const viewLevel = activeView === 'information' ? 'information' : activeView === 'errors' ? 'error' : filter
  const logs = useLogs({ query, level: viewLevel, page, pageSize })
  const title = activeView === 'all' ? 'All activity' : activeView === 'information' ? 'Information logs' : activeView === 'errors' ? 'Error logs' : 'Logging configuration'

  return <div className="secondary-workspace"><aside className="secondary-navigation"><nav className="secondary-menu" aria-label="Log pages"><div className="secondary-menu-title">Logs</div>{views.map((view) => { const Icon = view.icon; return <a key={view.id} className={`secondary-menu-item${activeView === view.id ? ' active' : ''}`} href={view.path} aria-current={activeView === view.id ? 'page' : undefined} onClick={(event) => { event.preventDefault(); setQuery(''); setFilter(''); setPage(1); setExpandedId(null); onNavigate(view.path) }}><Icon size={18} /><span>{view.label}</span></a> })}</nav></aside><section className="secondary-page"><header className="page-header"><div><h1 className="page-title">{title}</h1><p className="page-description">{activeView === 'configuration' ? 'Discord destinations used for operational bot logs' : 'Structured bot activity across commands, workflows, and integrations'}</p></div></header>{activeView === 'configuration' ? <LogConfiguration /> : <><TableToolbar placeholder="Search logs" query={query} onQueryChange={(value) => { setQuery(value); setPage(1) }} filters={activeView === 'all' ? ['All levels', 'Information', 'Error'] : [activeView === 'errors' ? 'Error' : 'Information']} sorts={['Newest first']} onFilterChange={(value) => { setFilter(value === 'Information' ? 'information' : value === 'Error' ? 'error' : ''); setPage(1) }} /><LogTable rows={logs?.items ?? []} total={logs?.total ?? 0} page={page} pageSize={pageSize} expandedId={expandedId} onExpand={setExpandedId} onPageChange={setPage} onPageSizeChange={(size) => { setPageSize(size); setPage(1) }} /></>}</section></div>
}

function LogTable({ rows, total, page, pageSize, expandedId, onExpand, onPageChange, onPageSizeChange }: { rows: LogEntry[]; total: number; page: number; pageSize: number; expandedId: string | null; onExpand: (id: string | null) => void; onPageChange: (page: number) => void; onPageSizeChange: (size: number) => void }) {
  return <div className="table-shell"><table className="posts-table logs-table"><thead><tr><th>Event</th><th>Level</th><th>Feature</th><th>Actor</th><th>Context</th><th>Occurred</th><th>Actions</th></tr></thead><tbody>{rows.map((entry) => <LogRows key={entry.id} entry={entry} expanded={expandedId === entry.id} onExpand={() => onExpand(expandedId === entry.id ? null : entry.id)} />)}</tbody></table><TablePagination total={total} page={page} pageSize={pageSize} onPageChange={onPageChange} onPageSizeChange={onPageSizeChange} /></div>
}

function LogRows({ entry, expanded, onExpand }: { entry: LogEntry; expanded: boolean; onExpand: () => void }) {
  return <><tr className={expanded ? 'log-parent-row expanded' : 'log-parent-row'}><td><div className="post-title log-summary">{entry.summary}</div></td><td><span className={`log-level ${entry.level}`}>{displayName(entry.level)}</span></td><td>{entry.feature}</td><td>{entry.actor}</td><td><span className="metadata-badge">{entry.context}</span></td><td>{formatTime(entry.occurredAt)}</td><td><div className="row-actions">{entry.url ? <a className="table-action" href={entry.url} target="_blank" rel="noreferrer" aria-label="Open related Discord context" title="Open in Discord"><DiscordIcon size={14} /></a> : null}<button className={`table-action log-expand${expanded ? ' active' : ''}`} type="button" aria-label={expanded ? 'Hide event details' : 'Show event details'} title="Event details" onClick={onExpand}><ChevronDown size={14} /></button></div></td></tr>{expanded ? <tr className="log-detail-row"><td colSpan={7}><div className="log-detail"><strong>Event details</strong><p>{entry.details}</p></div></td></tr> : null}</>
}

function LogConfiguration() {
  const settings = useSettings()
  return <div className="configuration-list">{(settings?.integrations.loggingDestinations ?? []).map((destination) => <ConfigurationRow key={destination.name} label={destination.name} description={destinationDescription(destination.name)} value={destination.channelId} />)}</div>
}

function destinationDescription(name: string) {
  if (name === 'Startup logs') return 'Bot readiness, gateway session, version, and environment details are posted here after startup.'
  if (name === 'Post creation logs') return 'Records support posts created from conversations, including their source and destination channels.'
  if (name === 'Information logs') return 'Non-fatal operational events such as failed DMs and completed background actions are sent here.'
  return 'Command failures, Discord API errors, and integration failures requiring investigation are sent here.'
}
function displayName(value: string) { return value.charAt(0).toUpperCase() + value.slice(1) }
function formatTime(timestamp: number) { return new Date(timestamp * 1_000).toLocaleString('en-US', { month: 'short', day: 'numeric', hour: 'numeric', minute: '2-digit' }) }
