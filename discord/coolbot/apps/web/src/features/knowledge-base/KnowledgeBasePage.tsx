import { useEffect, useState } from 'react'
import { ArrowUpRightSquare, CheckCircle, History, List, Refresh, Settings } from 'reicon-react'
import { ConfigurationRow } from '../../components/settings/ConfigurationRow'
import { TablePagination } from '../../components/tables/TablePagination'
import { TableToolbar } from '../../components/tables/TableToolbar'
import { syncDocumentation, useDocumentationConfiguration, useKnowledgeEntries, useSyncHistory } from './useKnowledgeBase'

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
  const [filter, setFilter] = useState('all')
  const [page, setPage] = useState(1)
  const [pageSize, setPageSize] = useState(10)
  const [syncing, setSyncing] = useState(false)
  const [toast, setToast] = useState<{ message: string; tone: 'success' | 'error' } | null>(null)
  const configuration = useDocumentationConfiguration()
  const entries = useKnowledgeEntries({ query, filter, page, pageSize }, activeView === 'entries')
  const history = useSyncHistory({ query, filter, page, pageSize }, activeView === 'history')
  const title = activeView === 'entries' ? 'Knowledge base' : activeView === 'history' ? 'Sync history' : 'Documentation configuration'
  useEffect(() => { if (!toast) return; const timer = window.setTimeout(() => setToast(null), 4_000); return () => window.clearTimeout(timer) }, [toast])

  async function synchronize() {
    setSyncing(true)
    try { const result = await syncDocumentation(); setToast({ message: `${result.message} ${result.products} ${result.products === 1 ? 'product' : 'products'} checked.`, tone: 'success' }) }
    catch (error) { setToast({ message: error instanceof Error ? error.message : 'Documentation synchronization failed.', tone: 'error' }) }
    finally { setSyncing(false) }
  }

  return <div className="secondary-workspace">{toast ? <div className={`dashboard-toast ${toast.tone}`} role={toast.tone === 'error' ? 'alert' : 'status'}><CheckCircle size={16} /><span>{toast.message}</span></div> : null}<aside className="secondary-navigation"><nav className="secondary-menu" aria-label="Knowledge base pages"><div className="secondary-menu-title">Knowledge base</div>{views.map((view) => { const Icon = view.icon; return <a key={view.id} className={`secondary-menu-item${activeView === view.id ? ' active' : ''}`} href={view.path} aria-current={activeView === view.id ? 'page' : undefined} onClick={(event) => { event.preventDefault(); setQuery(''); setFilter('all'); setPage(1); onNavigate(view.path) }}><Icon size={18} /><span>{view.label}</span></a> })}</nav></aside><section className="secondary-page"><header className="page-header"><div><h1 className="page-title">{title}</h1><p className="page-description">{activeView === 'entries' ? 'Documentation and guides available to moderators from Discord' : activeView === 'history' ? 'Recent documentation index synchronization activity' : 'Current documentation index and synchronization settings'}</p></div>{activeView !== 'configuration' ? <button className="button" type="button" disabled={syncing} onClick={() => void synchronize()}><Refresh size={15} />{syncing ? 'Synchronizing…' : 'Synchronize documentation'}</button> : null}</header>{activeView === 'entries' ? <EntriesView query={query} setQuery={setQuery} setFilter={setFilter} data={entries} products={configuration.map((item) => item.product)} page={page} setPage={setPage} pageSize={pageSize} setPageSize={setPageSize} /> : activeView === 'history' ? <SyncHistory query={query} setQuery={setQuery} setFilter={setFilter} data={history} page={page} setPage={setPage} pageSize={pageSize} setPageSize={setPageSize} /> : <Configuration items={configuration} />}</section></div>
}

function EntriesView({ query, setQuery, setFilter, data, products, page, setPage, pageSize, setPageSize }: { query: string; setQuery: (value: string) => void; setFilter: (value: string) => void; data: ReturnType<typeof useKnowledgeEntries>; products: string[]; page: number; setPage: (value: number) => void; pageSize: number; setPageSize: (value: number) => void }) {
  return <><TableToolbar placeholder="Search documentation" query={query} onQueryChange={(value) => { setQuery(value); setPage(1) }} filters={['All products', ...products.map(displayName)]} sorts={['Title']} onFilterChange={(value) => { setFilter(value === 'All products' ? 'all' : products.find((product) => displayName(product) === value) ?? 'all'); setPage(1) }} /><div className="table-shell"><table className="posts-table"><thead><tr><th>Title</th><th>Product</th><th>URL</th><th>Actions</th></tr></thead><tbody>{(data?.items ?? []).map((entry) => <tr key={`${entry.product}-${entry.name}`}><td><div className="post-title">{entry.name}</div></td><td><span className="product"><span className="product-dot" style={{ background: productColor(entry.product) }} />{displayName(entry.product)}</span></td><td><span className="knowledge-link">{entry.link}</span></td><td><a className="table-action" href={entry.link} target="_blank" rel="noreferrer" aria-label={`Open ${entry.name}`} title="Open guide"><ArrowUpRightSquare size={14} /></a></td></tr>)}</tbody></table><TablePagination total={data?.total ?? 0} page={page} pageSize={pageSize} onPageChange={setPage} onPageSizeChange={(size) => { setPageSize(size); setPage(1) }} /></div></>
}

function SyncHistory({ query, setQuery, setFilter, data, page, setPage, pageSize, setPageSize }: { query: string; setQuery: (value: string) => void; setFilter: (value: string) => void; data: ReturnType<typeof useSyncHistory>; page: number; setPage: (value: number) => void; pageSize: number; setPageSize: (value: number) => void }) {
  return <><TableToolbar placeholder="Search sync history" query={query} onQueryChange={(value) => { setQuery(value); setPage(1) }} filters={['All results', 'Updated', 'Unchanged', 'Failed']} sorts={['Newest first']} onFilterChange={(value) => { setFilter(value === 'All results' ? 'all' : value.toLowerCase()); setPage(1) }} /><div className="table-shell"><table className="posts-table"><thead><tr><th>Product</th><th>Status</th><th>Entries</th><th>Triggered by</th><th>Details</th><th>Synced</th></tr></thead><tbody>{(data?.items ?? []).map((record) => <tr key={record.id}><td><span className="product"><span className="product-dot" style={{ background: productColor(record.product) }} />{displayName(record.product)}</span></td><td><span className={`status ${record.status === 'failed' ? 'danger' : 'solved'}`}>{displayName(record.status)}</span></td><td>{record.entryCount.toLocaleString('en-US')}</td><td>{record.triggeredBy}</td><td><span className="knowledge-link" title={record.detail ?? undefined}>{record.detail ?? '—'}</span></td><td>{formatTime(record.syncedAt)}</td></tr>)}</tbody></table><TablePagination total={data?.total ?? 0} page={page} pageSize={pageSize} onPageChange={setPage} onPageSizeChange={(size) => { setPageSize(size); setPage(1) }} /></div></>
}

function Configuration({ items }: { items: ReturnType<typeof useDocumentationConfiguration> }) {
  return <div className="configuration-list">{items.map((item) => <ConfigurationRow key={item.product} label={`${displayName(item.product)} documentation index`} description={`${item.entryCount.toLocaleString('en-US')} indexed entries · Last synchronized ${item.lastSyncedAt ? formatTime(item.lastSyncedAt) : 'never'}.`} value={item.indexUrl} />)}{items.map((item) => <ConfigurationRow key={`${item.product}-schedule`} label={`${displayName(item.product)} synchronization`} description="Automatically checks the remote documentation index for updated guides." value={`Every ${item.syncMinutes} minutes`} badge />)}</div>
}

function productColor(product: string) { return product === 'coolify' ? '#6b16ed' : product === 'jean' ? '#f97316' : product === 'shoutrrr' ? '#38bdf8' : '#a1a1aa' }
function displayName(value: string) { return value.split(/[-_]/).map((part) => part.charAt(0).toUpperCase() + part.slice(1)).join(' ') }
function formatTime(timestamp: number) { return new Date(timestamp * 1_000).toLocaleString('en-US', { month: 'short', day: 'numeric', hour: 'numeric', minute: '2-digit' }) }
