import { useState } from 'react'
import { CloseCircle, Refresh, Search } from 'reicon-react'
import { DiscordIcon } from '../../components/icons/DiscordIcon'

type ScheduledClosure = {
  id: string
  title: string
  owner: string
  avatarUrl: string
  product: string
  productColor: string
  closeAt: string
  remaining: string
  url: string
}

const initialClosures: ScheduledClosure[] = [
  { id: '1', title: 'Deployment is stuck after updating the Docker image', owner: 'Mia Chen', avatarUrl: 'https://cdn.discordapp.com/embed/avatars/0.png', product: 'Coolify', productColor: '#6b16ed', closeAt: 'Today, 18:42', remaining: '42 minutes', url: '#' },
  { id: '2', title: 'Custom domain returns a certificate mismatch', owner: 'Owen Park', avatarUrl: 'https://cdn.discordapp.com/embed/avatars/4.png', product: 'Coolify', productColor: '#6b16ed', closeAt: 'Today, 19:06', remaining: '1 hour', url: '#' },
  { id: '3', title: 'Repository permissions are not refreshed automatically', owner: 'Sara Holt', avatarUrl: 'https://cdn.discordapp.com/embed/avatars/3.png', product: 'Jean', productColor: '#f97316', closeAt: 'Today, 19:31', remaining: '1 hour 25 minutes', url: '#' },
]

export function WorkflowsPage() {
  const [query, setQuery] = useState('')
  const [closures, setClosures] = useState(initialClosures)
  const normalizedQuery = query.trim().toLowerCase()
  const visibleClosures = closures.filter((closure) => !normalizedQuery || `${closure.title} ${closure.owner} ${closure.product}`.toLowerCase().includes(normalizedQuery))

  return (
    <>
      <header className="page-header">
        <div><h1 className="page-title">Scheduled closures</h1><p className="page-description">Posts waiting for the automatic close and lock workflow</p></div>
        <button className="button" type="button"><Refresh size={15} />Refresh</button>
      </header>
      <div className="content">
        <div className="toolbar">
          <label className="search"><Search size={16} /><span className="sr-only">Search scheduled closures</span><input className="search-input" value={query} onChange={(event) => setQuery(event.target.value)} placeholder="Search scheduled closures" /></label>
          <span className="workflow-count">{closures.length} scheduled</span>
        </div>
        <div className="table-shell">
          <table className="posts-table">
            <thead><tr><th>Post</th><th>Owner</th><th>Product</th><th>State</th><th>Closes at</th><th>Remaining</th><th>Actions</th></tr></thead>
            <tbody>{visibleClosures.map((closure) => (
              <tr key={closure.id}>
                <td><div className="post-title">{closure.title}</div></td>
                <td><div className="owner"><img className="owner-avatar" src={closure.avatarUrl} alt="" />{closure.owner}</div></td>
                <td><span className="product"><span className="product-dot" style={{ background: closure.productColor }} />{closure.product}</span></td>
                <td><span className="status open">Scheduled</span></td>
                <td>{closure.closeAt}</td>
                <td><span className="remaining-time">{closure.remaining}</span></td>
                <td><div className="row-actions">
                  <a className="table-action" href={closure.url} target="_blank" rel="noreferrer" aria-label={`Open ${closure.title} in Discord`} title="Open in Discord"><DiscordIcon size={14} /></a>
                  <button className="table-action destructive-action" type="button" aria-label={`Cancel closure for ${closure.title}`} title="Cancel scheduled closure" onClick={() => setClosures((current) => current.filter((item) => item.id !== closure.id))}><CloseCircle size={15} /></button>
                </div></td>
              </tr>
            ))}</tbody>
          </table>
          <div className="table-footer"><span>Showing {visibleClosures.length} of {closures.length}</span></div>
        </div>
      </div>
    </>
  )
}
