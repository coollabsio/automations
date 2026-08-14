import { useState } from 'react'
import { CheckCircle, Clock, Copy, List, Refresh, Search, Settings } from 'reicon-react'
import { DiscordIcon } from '../../components/icons/DiscordIcon'
import { pages, type PageRecord } from './pagingData'

type PagingPageProps = { path: string; onNavigate: (path: string) => void }
type PagingView = 'pages' | 'active' | 'acknowledged' | 'configuration'

const views: { id: PagingView; path: string; label: string; icon: typeof List }[] = [
  { id: 'pages', path: '/paging', label: 'Pages', icon: List },
  { id: 'active', path: '/paging/active', label: 'Active', icon: Clock },
  { id: 'acknowledged', path: '/paging/acknowledged', label: 'Acknowledged', icon: CheckCircle },
  { id: 'configuration', path: '/paging/configuration', label: 'Configuration', icon: Settings },
]

function viewFromPath(path: string): PagingView {
  return views.find((view) => view.path === path)?.id ?? 'pages'
}

export function PagingPage({ path, onNavigate }: PagingPageProps) {
  const activeView = viewFromPath(path)
  const [query, setQuery] = useState('')
  const normalizedQuery = query.trim().toLowerCase()
  const visiblePages = pages
    .filter((page) => activeView === 'active' ? page.status === 'Pending' : activeView === 'acknowledged' ? page.status === 'Acknowledged' : true)
    .filter((page) => !normalizedQuery || `${page.id} ${page.title} ${page.requester} ${page.status}`.toLowerCase().includes(normalizedQuery))
  const title = activeView === 'pages' ? 'Pages' : activeView === 'active' ? 'Active pages' : activeView === 'acknowledged' ? 'Acknowledged pages' : 'Paging configuration'

  return (
    <div className="secondary-workspace">
      <aside className="secondary-navigation"><nav className="secondary-menu" aria-label="Paging pages"><div className="secondary-menu-title">Paging</div>{views.map((view) => { const Icon = view.icon; return <a key={view.id} className={`secondary-menu-item${activeView === view.id ? ' active' : ''}`} href={view.path} aria-current={activeView === view.id ? 'page' : undefined} onClick={(event) => { event.preventDefault(); setQuery(''); onNavigate(view.path) }}><Icon size={18} /><span>{view.label}</span></a> })}</nav></aside>
      <section className="secondary-page">
        <header className="page-header"><div><h1 className="page-title">{title}</h1><p className="page-description">{activeView === 'configuration' ? 'Current ntfy delivery and retention settings' : 'Operational pages sent through ntfy and acknowledged from Discord'}</p></div>{activeView !== 'configuration' ? <button className="button" type="button"><Refresh size={15} />Refresh</button> : null}</header>
        <div className="content">
          {activeView === 'configuration' ? <PagingConfiguration /> : <><div className="toolbar"><label className="search"><Search size={16} /><span className="sr-only">Search pages</span><input className="search-input" value={query} onChange={(event) => setQuery(event.target.value)} placeholder="Search pages" /></label><span className="workflow-count">{visiblePages.length} pages</span></div><PagingTable rows={visiblePages} /></>}
        </div>
      </section>
    </div>
  )
}

function PagingTable({ rows }: { rows: PageRecord[] }) {
  return <div className="table-shell"><table className="posts-table"><thead><tr><th>Page</th><th>Requested by</th><th>Priority</th><th>State</th><th>Sent</th><th>Acknowledgement</th><th>Actions</th></tr></thead><tbody>{rows.map((page) => <tr key={page.id}><td><div className="page-title-cell"><span>{page.title}</span><code>{page.id}</code></div></td><td><div className="owner"><img className="owner-avatar" src={page.avatarUrl} alt="" />{page.requester}</div></td><td><span className={`priority-badge ${page.priority.toLowerCase()}`}>{page.priority}</span></td><td><span className={`status ${statusTone(page.status)}`}>{page.status}</span></td><td>{page.sentAt}</td><td>{page.acknowledgement}</td><td><div className="row-actions"><a className="table-action" href={page.url} target="_blank" rel="noreferrer" aria-label={`Open ${page.title} in Discord`} title="Open in Discord"><DiscordIcon size={14} /></a><button className="table-action" type="button" aria-label={`Copy ${page.id}`} title="Copy page ID" onClick={() => void navigator.clipboard.writeText(page.id)}><Copy size={14} /></button></div></td></tr>)}</tbody></table><div className="table-footer"><span>Showing {rows.length} of {rows.length}</span></div></div>
}

function PagingConfiguration() {
  return <div className="configuration-list"><ConfigurationRow label="Ntfy server" value="https://ntfy.sh" /><ConfigurationRow label="Paging" value="Enabled" badge /><ConfigurationRow label="Duplicate cooldown" value="15 minutes" /><ConfigurationRow label="Response timeout" value="12 hours" /><ConfigurationRow label="Retention" value="12 hours" /></div>
}

function ConfigurationRow({ label, value, badge = false }: { label: string; value: string; badge?: boolean }) {
  return <div className="configuration-row"><div><strong>{label}</strong><span>Configured in the active environment JSON file</span></div>{badge ? <span className="status solved">{value}</span> : <code>{value}</code>}</div>
}

function statusTone(status: PageRecord['status']) {
  if (status === 'Acknowledged') return 'solved'
  if (status === 'Pending') return 'open'
  return 'review'
}
