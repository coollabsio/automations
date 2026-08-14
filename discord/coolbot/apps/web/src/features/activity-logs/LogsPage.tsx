import { useState } from 'react'
import { AlertCircle, ChevronDown, FileText, InfoCircle, Settings } from 'reicon-react'
import { DiscordIcon } from '../../components/icons/DiscordIcon'
import { TableToolbar } from '../../components/tables/TableToolbar'
import { TablePagination } from '../../components/tables/TablePagination'
import { ConfigurationRow } from '../../components/settings/ConfigurationRow'
import { logEntries, type LogEntry } from './logData'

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
  const [expandedId, setExpandedId] = useState<string | null>(null)
  const normalizedQuery = query.trim().toLowerCase()
  const visibleLogs = logEntries.filter((entry) => activeView === 'information' ? entry.level === 'Information' : activeView === 'errors' ? entry.level === 'Error' : true).filter((entry) => !normalizedQuery || `${entry.summary} ${entry.feature} ${entry.actor} ${entry.context}`.toLowerCase().includes(normalizedQuery))
  const title = activeView === 'all' ? 'All activity' : activeView === 'information' ? 'Information logs' : activeView === 'errors' ? 'Error logs' : 'Logging configuration'

  return <div className="secondary-workspace"><aside className="secondary-navigation"><nav className="secondary-menu" aria-label="Log pages"><div className="secondary-menu-title">Logs</div>{views.map((view) => { const Icon = view.icon; return <a key={view.id} className={`secondary-menu-item${activeView === view.id ? ' active' : ''}`} href={view.path} aria-current={activeView === view.id ? 'page' : undefined} onClick={(event) => { event.preventDefault(); setQuery(''); setExpandedId(null); onNavigate(view.path) }}><Icon size={18} /><span>{view.label}</span></a> })}</nav></aside><section className="secondary-page"><header className="page-header"><div><h1 className="page-title">{title}</h1><p className="page-description">{activeView === 'configuration' ? 'Discord destinations used for operational bot logs' : 'Structured bot activity across commands, workflows, and integrations'}</p></div></header>{activeView === 'configuration' ? <LogConfiguration /> : <><TableToolbar placeholder="Search logs" query={query} onQueryChange={setQuery} filters={['All levels', 'Information', 'Error']} /><LogTable rows={visibleLogs} expandedId={expandedId} onExpand={setExpandedId} /></>}</section></div>
}

function LogTable({ rows, expandedId, onExpand }: { rows: LogEntry[]; expandedId: string | null; onExpand: (id: string | null) => void }) {
  return <div className="table-shell"><table className="posts-table logs-table"><thead><tr><th>Event</th><th>Level</th><th>Feature</th><th>Actor</th><th>Context</th><th>Occurred</th><th>Actions</th></tr></thead><tbody>{rows.map((entry) => <LogRows key={entry.id} entry={entry} expanded={expandedId === entry.id} onExpand={() => onExpand(expandedId === entry.id ? null : entry.id)} />)}</tbody></table><TablePagination total={rows.length} /></div>
}

function LogRows({ entry, expanded, onExpand }: { entry: LogEntry; expanded: boolean; onExpand: () => void }) {
  return <><tr className={expanded ? 'log-parent-row expanded' : 'log-parent-row'}><td><div className="post-title log-summary">{entry.summary}</div></td><td><span className={`log-level ${entry.level.toLowerCase()}`}>{entry.level}</span></td><td>{entry.feature}</td><td>{entry.actor}</td><td><span className="metadata-badge">{entry.context}</span></td><td>{entry.occurredAt}</td><td><div className="row-actions">{entry.url ? <a className="table-action" href={entry.url} target="_blank" rel="noreferrer" aria-label="Open related Discord post" title="Open in Discord"><DiscordIcon size={14} /></a> : null}<button className={`table-action log-expand${expanded ? ' active' : ''}`} type="button" aria-label={expanded ? 'Hide event details' : 'Show event details'} title="Event details" onClick={onExpand}><ChevronDown size={14} /></button></div></td></tr>{expanded ? <tr className="log-detail-row"><td colSpan={7}><div className="log-detail"><strong>Event details</strong><p>{entry.details}</p></div></td></tr> : null}</>
}

function LogConfiguration() {
  return <div className="configuration-list"><ConfigurationRow label="Startup logs" description="Bot readiness, gateway session, version, and environment details are posted here after startup." value="1342841518238732309" /><ConfigurationRow label="Post creation logs" description="Records support posts created from conversations, including their source and destination channels." value="1376115984192241776" /><ConfigurationRow label="Information logs" description="Non-fatal operational events such as failed DMs and completed background actions are sent here." value="1536763652714274951" /><ConfigurationRow label="Error logs" description="Command failures, Discord API errors, and integration failures requiring investigation are sent here." value="1536724106467090514" /></div>
}
