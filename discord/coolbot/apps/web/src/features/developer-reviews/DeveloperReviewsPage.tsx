import { useState } from 'react'
import { Refresh, Search } from 'reicon-react'
import { DiscordIcon } from '../../components/icons/DiscordIcon'

const reviews = [
  { id: '1', title: 'Webhook notifications are missing deployment details', owner: 'Alex Rivers', avatarUrl: 'https://cdn.discordapp.com/embed/avatars/1.png', product: 'Shoutrrr', productColor: '#38bdf8', userType: 'Self-hosted user', status: 'Review requested', requestedAt: '18 min ago', url: '#' },
  { id: '2', title: 'Application logs stop streaming after a deployment', owner: 'Mia Chen', avatarUrl: 'https://cdn.discordapp.com/embed/avatars/0.png', product: 'Coolify', productColor: '#6b16ed', userType: 'Coolify Cloud user', status: 'Waiting for details', requestedAt: '2 hours ago', url: '#' },
  { id: '3', title: 'Repository permissions are not refreshed automatically', owner: 'Sara Holt', avatarUrl: 'https://cdn.discordapp.com/embed/avatars/3.png', product: 'Jean', productColor: '#f97316', userType: 'Self-hosted user', status: 'Review requested', requestedAt: 'Yesterday', url: '#' },
]

export function DeveloperReviewsPage() {
  const [query, setQuery] = useState('')
  const normalizedQuery = query.trim().toLowerCase()
  const visibleReviews = reviews.filter((review) => !normalizedQuery || `${review.title} ${review.owner} ${review.product} ${review.userType}`.toLowerCase().includes(normalizedQuery))

  return (
    <>
      <header className="page-header">
        <div><h1 className="page-title">Developer reviews</h1><p className="page-description">{reviews.length} support posts currently need developer attention</p></div>
        <button className="button" type="button"><Refresh size={15} />Refresh</button>
      </header>
      <div className="content">
        <div className="toolbar">
          <label className="search"><Search size={16} /><span className="sr-only">Search developer reviews</span><input className="search-input" value={query} onChange={(event) => setQuery(event.target.value)} placeholder="Search developer reviews" /></label>
        </div>
        <div className="table-shell">
          <table className="posts-table">
            <thead><tr><th>Post</th><th>Owner</th><th>Product</th><th>User type</th><th>Status</th><th>Requested</th><th>Actions</th></tr></thead>
            <tbody>{visibleReviews.map((review) => (
              <tr key={review.id}>
                <td><div className="post-title">{review.title}</div></td>
                <td><div className="owner"><img className="owner-avatar" src={review.avatarUrl} alt="" />{review.owner}</div></td>
                <td><span className="product"><span className="product-dot" style={{ background: review.productColor }} />{review.product}</span></td>
                <td><span className="metadata-badge">{review.userType}</span></td>
                <td><span className={`status ${review.status === 'Review requested' ? 'review' : 'open'}`}>{review.status}</span></td>
                <td>{review.requestedAt}</td>
                <td><div className="row-actions"><a className="table-action" href={review.url} target="_blank" rel="noreferrer" aria-label={`Open ${review.title} in Discord`} title="Open in Discord"><DiscordIcon size={14} /></a></div></td>
              </tr>
            ))}</tbody>
          </table>
          <div className="table-footer"><span>Showing {visibleReviews.length} of {reviews.length}</span></div>
        </div>
      </div>
    </>
  )
}
