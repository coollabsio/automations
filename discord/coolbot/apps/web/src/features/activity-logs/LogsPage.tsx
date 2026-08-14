import { useState } from 'react'
import { AlertCircle, ChevronDown, FileText, InfoCircle, Search, Settings } from 'reicon-react'
import { DiscordIcon } from '../../components/icons/DiscordIcon'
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

  return <div className="secondary-workspace"><aside className="secondary-navigation"><nav className="secondary-menu" aria-label="Log pages"><div className="secondary-menu-title">Logs</div>{views.map((view) => { const Icon = view.icon; return <a key={view.id} className={`secondary-menu-item${activeView === view.id ? ' active' : ''}`} href={view.path} aria-current={activeView === view.id ? 'page' : undefined} onClick={(event) => { event.preventDefault(); setQuery(''); setExpandedId(null); onNavigate(view.path) }}><Icon size={18} /><span>{view.label}</span></a> })}</nav></aside><section className="secondary-page"><header className="page-header"><div><h1 className="page-title">{title}</h1><p className="page-description">{activeView === 'configuration' ? 'Discord destinations used for operational bot logs' : 'Structured bot activity across commands, workflows, and integrations'}</p></div></header>{activeView === 'configuration' ? <LogConfiguration /> : <><div className="toolbar"><label className="search"><Search size={16} /><span className="sr-only">Search logs</span><input className="search-input" value={query} onChange={(event) => setQuery(event.target.value)} placeholder="Search logs" /></label><span className="workflow-count">{visibleLogs.length} events</span></div><LogTable rows={visibleLogs} expandedId={expandedId} onExpand={setExpandedId} /></>}</section></div>
}

function LogTable({ rows, expandedId, onExpand }: { rows: LogEntry[]; expandedId: string | null; onExpand: (id: string | null) => void }) {
  return <div className="table-shell"><table className="posts-table logs-table"><thead><tr><th>Event</th><th>Level</th><th>Feature</th><th>Actor</th><th>Context</th><th>Occurred</th><th>Actions</th></tr></thead><tbody>{rows.map((entry) => <LogRows key={entry.id} entry={entry} expanded={expandedId === entry.id} onExpand={() => onExpand(expandedId === entry.id ? null : entry.id)} />)}</tbody></table><div className="table-footer"><span>Showing {rows.length} of {rows.length}</span></div></div>
}

function LogRows({ entry, expanded, onExpand }: { entry: LogEntry; expanded: boolean; onExpand: () => void }) {
  return <><tr className={expanded ? 'log-parent-row expanded' : 'log-parent-row'}><td><div className="post-title log-summary">{entry.summary}</div></td><td><span className={`log-level ${entry.level.toLowerCase()}`}>{entry.level}</span></td><td>{entry.feature}</td><td>{entry.actor}</td><td><span className="metadata-badge">{entry.context}</span></td><td>{entry.occurredAt}</td><td><div className="row-actions">{entry.url ? <a className="table-action" href={entry.url} target="_blank" rel="noreferrer" aria-label="Open related Discord post" title="Open in Discord"><DiscordIcon size={14} /></a> : null}<button className={`table-action log-expand${expanded ? ' active' : ''}`} type="button" aria-label={expanded ? 'Hide event details' : 'Show event details'} title="Event details" onClick={onExpand}><ChevronDown size={14} /></button></div></td></tr>{expanded ? <tr className="log-detail-row"><td colSpan={7}><div className="log-detail"><strong>Event details</strong><p>{entry.details}</p></div></td></tr> : null}</>
}

function LogConfiguration() {
  return <div className="configuration-list"><ConfigurationRow label="Startup logs" value="1342841518238732309" /><ConfigurationRow label="Post creation logs" value="1376115984192241776" /><ConfigurationRow label="Information logs" value="1536763652714274951" /><ConfigurationRow label="Error logs" value="1536724106467090514" /></div>
}

function ConfigurationRow({ label, value }: { label: string; value: string }) {
  return <div className="configuration-row"><div><strong>{label}</strong><span>Discord thread configured in the active environment JSON file</span></div><code>{value}</code></div>
}
