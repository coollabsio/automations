import { useState } from 'react'
import { Clock, Copy, List, Settings } from 'reicon-react'
import { DiscordIcon } from '../../components/icons/DiscordIcon'
import { TableToolbar } from '../../components/tables/TableToolbar'
import { TablePagination } from '../../components/tables/TablePagination'
import { ConfigurationRow } from '../../components/settings/ConfigurationRow'
import { usePaging, usePagingConfiguration, type PageRecord, type PagingConfiguration } from './usePaging'

type PagingPageProps = { path: string; onNavigate: (path: string) => void }
type PagingView = 'pages' | 'active' | 'configuration'

const views: { id: PagingView; path: string; label: string; icon: typeof List }[] = [
  { id: 'pages', path: '/paging', label: 'Pages', icon: List },
  { id: 'active', path: '/paging/active', label: 'Active', icon: Clock },
  { id: 'configuration', path: '/paging/configuration', label: 'Configuration', icon: Settings },
]

function viewFromPath(path: string): PagingView {
  return views.find((view) => view.path === path)?.id ?? 'pages'
}

export function PagingPage({ path, onNavigate }: PagingPageProps) {
  const activeView = viewFromPath(path)
  const [query, setQuery] = useState('')
  const [filter, setFilter] = useState('all')
  const [sort, setSort] = useState('newest')
  const [page, setPage] = useState(1)
  const [pageSize, setPageSize] = useState(5)
  const pageData = usePaging({ query, filter, sort, page, pageSize, active: activeView === 'active' })
  const configuration = usePagingConfiguration(activeView === 'configuration')
  const title = activeView === 'pages' ? 'Pages' : activeView === 'active' ? 'Active pages' : 'Paging configuration'

  return (
    <div className="secondary-workspace">
      <aside className="secondary-navigation"><nav className="secondary-menu" aria-label="Paging pages"><div className="secondary-menu-title">Paging</div>{views.map((view) => { const Icon = view.icon; return <a key={view.id} className={`secondary-menu-item${activeView === view.id ? ' active' : ''}`} href={view.path} aria-current={activeView === view.id ? 'page' : undefined} onClick={(event) => { event.preventDefault(); setQuery(''); onNavigate(view.path) }}><Icon size={18} /><span>{view.label}</span></a> })}</nav></aside>
      <section className="secondary-page">
        <header className="page-header"><div><h1 className="page-title">{title}</h1><p className="page-description">{activeView === 'configuration' ? 'Current ntfy delivery and retention settings' : 'Operational pages sent through ntfy and acknowledged from Discord'}</p></div></header>
        <div className="content">
          {activeView === 'configuration' ? <PagingConfigurationView configuration={configuration} /> : <><TableToolbar placeholder="Search pages" query={query} onQueryChange={(value) => { setQuery(value); setPage(1) }} filters={['All pages', 'Pending', 'Acknowledged', 'Failed', 'Expired', 'Cancelled']} sorts={['Newest first', 'Oldest first', 'Title']} onFilterChange={(value) => { setFilter(filterValue(value)); setPage(1) }} onSortChange={(value) => { setSort(sortValue(value)); setPage(1) }} /><PagingTable rows={pageData?.items ?? []} total={pageData?.total ?? 0} page={page} pageSize={pageSize} onPageChange={setPage} onPageSizeChange={(size) => { setPageSize(size); setPage(1) }} /></>}
        </div>
      </section>
    </div>
  )
}

function PagingTable({ rows, total, page, pageSize, onPageChange, onPageSizeChange }: { rows: PageRecord[]; total: number; page: number; pageSize: number; onPageChange: (page: number) => void; onPageSizeChange: (size: number) => void }) {
  return <div className="table-shell"><table className="posts-table paging-table"><thead><tr><th>Page</th><th>Requested by</th><th>Priority</th><th>State</th><th>Sent</th><th>Acknowledgement</th><th>Actions</th></tr></thead><tbody>{rows.map((record) => <tr key={record.id}><td><div className="page-title-cell"><span>{record.title}</span></div></td><td><div className="owner"><img className="owner-avatar" src={record.avatarUrl ?? 'https://cdn.discordapp.com/embed/avatars/0.png'} alt="" />{record.requester}</div></td><td><span className={`priority-badge ${priorityLabel(record.priority).toLowerCase()}`}>{priorityLabel(record.priority)}</span></td><td><span className={`status ${statusTone(record.status)}`}>{statusLabel(record.status)}</span></td><td>{formatTime(record.createdAt)}</td><td>{acknowledgement(record)}</td><td><div className="row-actions">{record.discordUrl ? <a className="table-action" href={record.discordUrl} target="_blank" rel="noreferrer" aria-label={`Open ${record.title} in Discord`} title="Open in Discord"><DiscordIcon size={14} /></a> : null}<button className="table-action" type="button" aria-label={`Copy ${record.id}`} title="Copy page ID" onClick={() => void navigator.clipboard.writeText(record.id)}><Copy size={14} /></button></div></td></tr>)}</tbody></table><TablePagination total={total} page={page} pageSize={pageSize} onPageChange={onPageChange} onPageSizeChange={onPageSizeChange} /></div>
}

function PagingConfigurationView({ configuration }: { configuration: PagingConfiguration | null }) {
  return <div className="configuration-list"><ConfigurationRow label="Ntfy server" description="Base server used to deliver pages to subscribed on-call devices." value={configuration?.ntfyServer ?? 'Loading'} /><ConfigurationRow label="Paging" description="Allows authorized team members to send and acknowledge operational pages." value={configuration ? configuration.enabled ? 'Enabled' : 'Disabled' : 'Loading'} badge={configuration?.enabled} /><ConfigurationRow label="Duplicate cooldown" description="Prevents the same member from sending repeated pages in a short period." value={configuration ? `${configuration.duplicateCooldownMinutes} minutes` : 'Loading'} /><ConfigurationRow label="Response timeout" description="Time an active page remains available for acknowledgement before it expires." value={configuration ? `${configuration.responseTimeoutHours} hours` : 'Loading'} /><ConfigurationRow label="Retention" description="Maximum time ntfy retains each page and its acknowledgement response." value={configuration ? `${configuration.retentionHours} hours` : 'Loading'} /></div>
}

function statusTone(status: string) {
  if (status === 'acknowledged') return 'solved'
  if (['draft', 'sending', 'pending', 'acknowledging'].includes(status)) return 'open'
  return 'review'
}

function statusLabel(status: string) { return status.charAt(0).toUpperCase() + status.slice(1) }
function priorityLabel(priority: number) { return priority === 4 ? 'Critical' : priority === 3 ? 'Major' : priority === 2 ? 'Minor' : 'Information' }
function filterValue(label: string) { return label === 'All pages' ? 'all' : label.toLowerCase() }
function sortValue(label: string) { return label === 'Oldest first' ? 'oldest' : label === 'Title' ? 'title' : 'newest' }

function acknowledgement(record: PageRecord) {
  if (record.status === 'acknowledged' && record.response) {
    const duration = record.acknowledgedAt ? ` · ${formatDuration(record.acknowledgedAt - record.createdAt)}` : ''
    return `${record.response}${duration}`
  }
  if (['draft', 'sending', 'pending', 'acknowledging'].includes(record.status)) return 'Waiting for acknowledgement'
  if (record.status === 'failed') return 'Delivery failed'
  return 'No acknowledgement'
}

function formatDuration(seconds: number) {
  if (seconds < 60) return `${seconds} seconds`
  const minutes = Math.floor(seconds / 60)
  return `${minutes} minute${minutes === 1 ? '' : 's'}`
}

function formatTime(timestamp: number) {
  const date = new Date(timestamp * 1_000)
  const time = date.toLocaleTimeString('en-US', { hour: 'numeric', minute: '2-digit' })
  const today = new Date()
  if (date.toDateString() === today.toDateString()) return `Today at ${time}`
  const yesterday = new Date(today); yesterday.setDate(today.getDate() - 1)
  if (date.toDateString() === yesterday.toDateString()) return `Yesterday at ${time}`
  return `${date.toLocaleDateString('en-US', { month: 'short', day: 'numeric' })} at ${time}`
}
