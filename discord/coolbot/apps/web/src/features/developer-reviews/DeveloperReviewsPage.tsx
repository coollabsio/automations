import { useState } from 'react'
import { ArrowRight, CheckCircle, CodeSquare, FileText, MessageText } from 'reicon-react'
import { DiscordIcon } from '../../components/icons/DiscordIcon'
import { TablePagination } from '../../components/tables/TablePagination'
import { TableToolbar } from '../../components/tables/TableToolbar'
import { useDeveloperReviews } from './useDeveloperReviews'

const views = [
  { path: '/developer-reviews', label: 'Active reviews', status: 'active', icon: FileText },
  { path: '/developer-reviews/awaiting-details', label: 'Awaiting details', status: 'waiting', icon: MessageText },
  { path: '/developer-reviews/alerted', label: 'Developers alerted', status: 'alerted', icon: CodeSquare },
  { path: '/developer-reviews/history', label: 'History', status: 'resolved', icon: CheckCircle },
]

export function DeveloperReviewsPage({ path, onNavigate }: { path: string; onNavigate: (path: string) => void }) {
  const [query, setQuery] = useState('')
  const activeView = views.find((view) => view.path === path) ?? views[0]
  const status = activeView.status
  const [page, setPage] = useState(1)
  const [pageSize, setPageSize] = useState(10)
  const reviews = useDeveloperReviews({ query, status, page, pageSize })

  return <div className="secondary-workspace"><aside className="secondary-navigation"><nav className="secondary-menu" aria-label="Developer review pages"><div className="secondary-menu-title">Developer reviews</div>{views.map((view) => { const Icon = view.icon; return <a key={view.path} className={`secondary-menu-item${view.path === activeView.path ? ' active' : ''}`} href={view.path} aria-current={view.path === activeView.path ? 'page' : undefined} onClick={(event) => { event.preventDefault(); setQuery(''); setPage(1); onNavigate(view.path) }}><Icon size={18} /><span>{view.label}</span></a> })}</nav></aside><section className="secondary-page"><header className="page-header"><div><h1 className="page-title">{activeView.label}</h1><p className="page-description">{reviews ? `${reviews.total.toLocaleString('en-US')} ${reviews.total === 1 ? 'review' : 'reviews'}` : 'Developer review workflow activity across configured support forums'}</p></div></header><TableToolbar placeholder="Search developer reviews" query={query} onQueryChange={(value) => { setQuery(value); setPage(1) }} filters={[activeView.label]} sorts={['Newest first']} /><div className="table-shell"><table className="posts-table developer-reviews-table"><thead><tr><th>Post</th><th>Owner</th><th>Product</th><th>User type</th><th>State</th><th>Requested</th><th>Last activity</th><th>Actions</th></tr></thead><tbody>{(reviews?.items ?? []).map((review) => <tr key={`${review.status}-${review.id}-${review.requestedAt}`}><td><a className="post-title post-title-link" href={`/posts/${review.id}`} onClick={(event) => { event.preventDefault(); onNavigate(`/posts/${review.id}`) }}>{review.title}</a></td><td><div className="owner"><img loading="lazy" className="owner-avatar" src={review.avatarUrl ?? 'https://cdn.discordapp.com/embed/avatars/0.png'} alt="" />{review.owner}</div></td><td><span className="product"><span className="product-dot" style={{ background: productColor(review.product) }} />{displayName(review.product)}</span></td><td><span className="metadata-badge">{displayName(review.userType)}</span></td><td><span className={`status ${statusTone(review.status)}`}>{statusLabel(review.status)}</span></td><td>{formatTime(review.requestedAt)}</td><td>{relativeTime(review.updatedAt)}</td><td><div className="row-actions"><a className="table-action" href={review.discordUrl} target="_blank" rel="noreferrer" aria-label={`Open ${review.title} in Discord`} title="Open in Discord"><DiscordIcon size={14} /></a><a className="table-action" href={`/posts/${review.id}`} aria-label={`View ${review.title}`} title="View post details" onClick={(event) => { event.preventDefault(); onNavigate(`/posts/${review.id}`) }}><ArrowRight size={14} /></a></div></td></tr>)}</tbody></table><TablePagination total={reviews?.total ?? 0} page={page} pageSize={pageSize} onPageChange={setPage} onPageSizeChange={(size) => { setPageSize(size); setPage(1) }} /></div></section></div>
}

function statusLabel(status: string) { return status === 'waiting' ? 'Waiting for details' : status === 'alerted' ? 'Developers alerted' : 'Resolved' }
function statusTone(status: string) { return status === 'waiting' ? 'open' : status === 'alerted' ? 'review' : 'solved' }
function productColor(product: string) { return product === 'coolify' ? '#6b16ed' : product === 'jean' ? '#f97316' : product === 'shoutrrr' ? '#38bdf8' : '#a1a1aa' }
function displayName(value: string) { return value.split(/[-_]/).map((part) => part.charAt(0).toUpperCase() + part.slice(1)).join(' ') }
function formatTime(timestamp: number) { return new Date(timestamp * 1_000).toLocaleString('en-US', { month: 'short', day: 'numeric', hour: 'numeric', minute: '2-digit' }) }
function relativeTime(timestamp: number) { const seconds = Math.max(0, Math.floor(Date.now() / 1_000 - timestamp)); if (seconds < 60) return 'Just now'; if (seconds < 3_600) return `${Math.floor(seconds / 60)} min ago`; if (seconds < 86_400) return `${Math.floor(seconds / 3_600)} hr ago`; return formatTime(timestamp) }
