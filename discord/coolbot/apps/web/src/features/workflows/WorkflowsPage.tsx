import { useEffect, useState } from 'react'
import { Calendar, CheckCircle, CloseCircle, LockKeyhole, MessageX, Sparkles, TimeBack } from 'reicon-react'
import { DiscordIcon } from '../../components/icons/DiscordIcon'
import { TablePagination } from '../../components/tables/TablePagination'
import { TableToolbar } from '../../components/tables/TableToolbar'
import { cancelScheduledClosure, type WorkflowItem, useWorkflows } from './useWorkflows'

type WorkflowPageId = 'scheduled' | 'incomplete' | 'recovery' | 'suggestions' | 'private-details'
type Props = { path: string; onNavigate: (path: string) => void }
const pages = [
  { id: 'scheduled' as const, path: '/workflows', tab: 'Scheduled closures', title: 'Scheduled closures', description: 'Posts waiting for the automatic close and lock workflow', timing: 'Closes' },
  { id: 'incomplete' as const, path: '/workflows/incomplete-posts', tab: 'Incomplete posts', title: 'Incomplete posts', description: 'Posts waiting for their owners to provide the required information', timing: 'Deadline' },
  { id: 'recovery' as const, path: '/workflows/recovery', tab: 'Recovery', title: 'Post recovery', description: 'Posts waiting for recovery confirmation before automatic closure', timing: 'Deadline' },
  { id: 'suggestions' as const, path: '/workflows/solved-suggestions', tab: 'Solved suggestions', title: 'Solved suggestions', description: 'Suggestion eligibility and cooldowns for active support posts', timing: 'Next suggestion' },
  { id: 'private-details' as const, path: '/workflows/private-details', tab: 'Private details', title: 'Private details', description: 'Private information requests awaiting a response from a post participant', timing: 'Requested' },
]
const icons = { scheduled: Calendar, incomplete: MessageX, recovery: TimeBack, suggestions: Sparkles, 'private-details': LockKeyhole }

export function WorkflowsPage({ path, onNavigate }: Props) {
  const active = pages.find((page) => page.path === path) ?? pages[0]
  const [query, setQuery] = useState(''); const [state, setState] = useState('all'); const [sort, setSort] = useState('soonest'); const [page, setPage] = useState(1); const [pageSize, setPageSize] = useState(10); const [busy, setBusy] = useState<string | null>(null); const [toast, setToast] = useState<{ message: string; tone: 'success' | 'error' } | null>(null)
  const { data, refresh } = useWorkflows(active.id, { query, state, sort, page, pageSize })
  useEffect(() => { if (!toast) return; const timer = window.setTimeout(() => setToast(null), 4_000); return () => window.clearTimeout(timer) }, [toast])
  async function cancel(id: string) { setBusy(id); try { await cancelScheduledClosure(id); await refresh(); setToast({ message: 'Scheduled closure cancelled.', tone: 'success' }) } catch (error) { setToast({ message: error instanceof Error ? error.message : 'Scheduled closure could not be cancelled.', tone: 'error' }) } finally { setBusy(null) } }
  const filters = active.id === 'suggestions' ? ['All states', 'Available', 'Cooldown'] : ['All items']
  return <div className="secondary-workspace">{toast ? <div className={`dashboard-toast ${toast.tone}`} role={toast.tone === 'error' ? 'alert' : 'status'}><CheckCircle size={16} /><span>{toast.message}</span></div> : null}<aside className="secondary-navigation"><nav className="secondary-menu" aria-label="Workflow pages"><div className="secondary-menu-title">Workflows</div>{pages.map((item) => { const Icon = icons[item.id]; return <a key={item.id} className={`secondary-menu-item${item.id === active.id ? ' active' : ''}`} href={item.path} onClick={(event) => { event.preventDefault(); setQuery(''); setState('all'); setSort('soonest'); setPage(1); onNavigate(item.path) }}><Icon size={18} /><span>{item.tab}</span></a> })}</nav></aside><section className="secondary-page"><header className="page-header"><div><h1 className="page-title">{active.title}</h1><p className="page-description">{active.description}</p></div></header><div className="content"><TableToolbar placeholder={`Search ${active.title.toLowerCase()}`} query={query} onQueryChange={(value) => { setQuery(value); setPage(1) }} filters={filters} sorts={['Soonest first', 'Latest first']} onFilterChange={(value) => { setState(value === 'All states' ? 'all' : value.toLowerCase()); setPage(1) }} onSortChange={(value) => { setSort(value === 'Latest first' ? 'latest' : 'soonest'); setPage(1) }} /><div className="table-shell"><WorkflowTable items={data?.items ?? []} timingHeading={active.timing} kind={active.id} busy={busy} onCancel={(id) => void cancel(id)} /><TablePagination total={data?.total ?? 0} page={page} pageSize={pageSize} onPageChange={setPage} onPageSizeChange={(size) => { setPageSize(size); setPage(1) }} /></div></div></section></div>
}

function WorkflowTable({ items, timingHeading, kind, busy, onCancel }: { items: WorkflowItem[]; timingHeading: string; kind: WorkflowPageId; busy: string | null; onCancel: (id: string) => void }) {
  return <table className="posts-table"><thead><tr><th>Post</th><th>Owner</th><th>Product</th><th>State</th><th>{timingHeading}</th><th>Actions</th></tr></thead><tbody>{items.map((item) => { const detail = timingDetail(kind, item); return <tr key={item.id}><td><div className="post-title">{item.title}</div></td><td><div className="owner"><img loading="lazy" className="owner-avatar" src={item.avatarUrl ?? 'https://cdn.discordapp.com/embed/avatars/0.png'} alt="" />{item.owner}</div></td><td><span className="product"><span className="product-dot" style={{ background: productColor(item.product) }} />{displayName(item.product)}</span></td><td><span className={`status ${stateTone(item.state)}`}>{item.state}</span></td><td><div className="workflow-timing"><span>{formatTime(item.timingAt)}</span>{detail ? <strong>{detail}</strong> : null}</div></td><td><div className="row-actions"><a className="table-action" href={item.url} target="_blank" rel="noreferrer" aria-label={`Open ${item.title} in Discord`} title="Open in Discord"><DiscordIcon size={14} /></a>{kind === 'scheduled' ? <button className="table-action destructive-action" type="button" disabled={busy === item.id} aria-label={`Cancel closure for ${item.title}`} title="Cancel scheduled closure" onClick={() => onCancel(item.id)}><CloseCircle size={15} /></button> : null}</div></td></tr> })}</tbody></table>
}

function timingDetail(kind: WorkflowPageId, item: WorkflowItem) { if (item.detail) return displayName(item.detail); if (kind === 'private-details') return relativeTime(item.timingAt, true); if (item.state === 'Available') return ''; return relativeTime(item.timingAt, false) }
function relativeTime(timestamp: number, past: boolean) { const seconds = Math.abs(timestamp - Date.now() / 1_000); const value = seconds < 3_600 ? `${Math.max(1, Math.round(seconds / 60))} min` : seconds < 86_400 ? `${Math.round(seconds / 3_600)} hr` : `${Math.round(seconds / 86_400)}d`; return past ? `${value} ago` : `${value} remaining` }
function formatTime(timestamp: number) { return new Date(timestamp * 1_000).toLocaleString('en-US', { month: 'short', day: 'numeric', hour: 'numeric', minute: '2-digit' }) }
function stateTone(state: string) { return state === 'Available' ? 'solved' : state === 'Cooldown' ? 'review' : 'open' }
function productColor(product: string) { if (product.toLowerCase() === 'shoutrrr') return '#38bdf8'; if (product.toLowerCase() === 'jean') return '#f97316'; return '#6b16ed' }
function displayName(value: string) { return value.split(/[_-]/).map((part) => part.charAt(0).toUpperCase() + part.slice(1)).join(' ') }
