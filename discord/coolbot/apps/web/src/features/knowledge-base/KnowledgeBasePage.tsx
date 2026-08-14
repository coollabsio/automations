import { useState } from 'react'
import { ArrowUpRightSquare, History, List, Refresh, Settings } from 'reicon-react'
import { TableToolbar } from '../../components/tables/TableToolbar'
import { knowledgeEntries } from './knowledgeBaseData'

type KnowledgeBasePageProps = { path: string; onNavigate: (path: string) => void }
type KnowledgeView = 'entries' | 'history' | 'configuration'

const views: { id: KnowledgeView; path: string; label: string; icon: typeof List }[] = [
  { id: 'entries', path: '/knowledge-base', label: 'Entries', icon: List },
  { id: 'history', path: '/knowledge-base/sync-history', label: 'Sync history', icon: History },
  { id: 'configuration', path: '/knowledge-base/configuration', label: 'Configuration', icon: Settings },
]

export function KnowledgeBasePage({ path, onNavigate }: KnowledgeBasePageProps) {
  const activeView = views.find((view) => view.path === path)?.id ?? 'entries'
  const [query, setQuery] = useState('')
  const normalizedQuery = query.trim().toLowerCase()
  const visibleEntries = knowledgeEntries.filter((entry) => !normalizedQuery || `${entry.name} ${entry.link} ${entry.product}`.toLowerCase().includes(normalizedQuery))
  const title = activeView === 'entries' ? 'Knowledge base' : activeView === 'history' ? 'Sync history' : 'Documentation configuration'

  return (
    <div className="secondary-workspace">
      <aside className="secondary-navigation">
        <nav className="secondary-menu" aria-label="Knowledge base pages">
          <div className="secondary-menu-title">Knowledge base</div>
          {views.map((view) => { const Icon = view.icon; return <a key={view.id} className={`secondary-menu-item${activeView === view.id ? ' active' : ''}`} href={view.path} aria-current={activeView === view.id ? 'page' : undefined} onClick={(event) => { event.preventDefault(); setQuery(''); onNavigate(view.path) }}><Icon size={18} /><span>{view.label}</span></a> })}
        </nav>
      </aside>
      <section className="secondary-page">
        <header className="page-header">
          <div><h1 className="page-title">{title}</h1><p className="page-description">{activeView === 'entries' ? 'Documentation and guides available to moderators from Discord' : activeView === 'history' ? 'Recent documentation index synchronization activity' : 'Current documentation index and synchronization settings'}</p></div>
          {activeView !== 'configuration' ? <button className="button" type="button"><Refresh size={15} />Sync now</button> : null}
        </header>
        {activeView === 'entries' ? <EntriesView query={query} setQuery={setQuery} entries={visibleEntries} /> : activeView === 'history' ? <SyncHistory /> : <Configuration />}
      </section>
    </div>
  )
}

function EntriesView({ query, setQuery, entries }: { query: string; setQuery: (query: string) => void; entries: typeof knowledgeEntries }) {
  return <div className="content"><TableToolbar placeholder="Search documentation" count={`${entries.length} guides`} query={query} onQueryChange={setQuery} filters={['All products', 'Coolify', 'Shoutrrr', 'Jean']} /><div className="table-shell"><table className="posts-table"><thead><tr><th>Title</th><th>Product</th><th>URL</th><th>Actions</th></tr></thead><tbody>{entries.map((entry) => <tr key={entry.link}><td><div className="post-title">{entry.name}</div></td><td><span className="product"><span className="product-dot" style={{ background: '#6b16ed' }} />{entry.product}</span></td><td><span className="knowledge-link">{entry.link}</span></td><td><a className="table-action" href={entry.link} target="_blank" rel="noreferrer" aria-label={`Open ${entry.name}`} title="Open guide"><ArrowUpRightSquare size={14} /></a></td></tr>)}</tbody></table><div className="table-footer"><span>Showing {entries.length} of {knowledgeEntries.length}</span></div></div></div>
}

function SyncHistory() {
  return <><TableToolbar placeholder="Search sync history" count="2 syncs" filters={['All results', 'Up to date', 'Failed']} /><div className="table-shell"><table className="posts-table"><thead><tr><th>Product</th><th>Status</th><th>Entries</th><th>Triggered by</th><th>Synced</th></tr></thead><tbody><tr><td><span className="product"><span className="product-dot" style={{ background: '#6b16ed' }} />Coolify</span></td><td><span className="status solved">Up to date</span></td><td><span className="metadata-badge">184 guides</span></td><td>Scheduled sync</td><td>Today at 8:00 AM</td></tr><tr><td><span className="product"><span className="product-dot" style={{ background: '#6b16ed' }} />Coolify</span></td><td><span className="status solved">Up to date</span></td><td><span className="metadata-badge">181 guides</span></td><td>Andras</td><td>Yesterday at 4:21 PM</td></tr></tbody></table><div className="table-footer"><span>Showing 2 syncs</span></div></div></>
}

function Configuration() {
  return <div className="configuration-list"><ConfigurationRow label="Coolify documentation index" value="https://next.coolify.io/docs/coolbot.json" /><ConfigurationRow label="Automatic synchronization" value="Enabled" badge /><ConfigurationRow label="Synchronization interval" value="60 minutes" /></div>
}

function ConfigurationRow({ label, value, badge = false }: { label: string; value: string; badge?: boolean }) {
  return <div className="configuration-row"><div><strong>{label}</strong><span>Configured in the active environment JSON file</span></div>{badge ? <span className="status solved">{value}</span> : <code>{value}</code>}</div>
}
