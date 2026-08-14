import { useState } from 'react'
import { ArrowLeft, ArrowRight, Filter, Link, Menu, Refresh, Search } from 'reicon-react'
import { posts } from './posts'

type PostsPageProps = { onOpenSidebar: () => void }

function statusClass(status: string) {
  if (status === 'Solved') return 'solved'
  if (status === 'Developer review') return 'review'
  return 'open'
}

export function PostsPage({ onOpenSidebar }: PostsPageProps) {
  const [query, setQuery] = useState('')
  const normalizedQuery = query.trim().toLowerCase()
  const visiblePosts = normalizedQuery
    ? posts.filter((post) => `${post.title} ${post.owner} ${post.product} ${post.id}`.toLowerCase().includes(normalizedQuery))
    : posts

  return (
    <>
      <header className="page-header">
        <div>
          <div className="page-title-row">
            <button className="icon-button mobile-menu" type="button" aria-label="Open navigation" onClick={onOpenSidebar}>
              <Menu size={18} />
            </button>
            <h1 className="page-title">Support posts</h1>
          </div>
          <p className="page-description">Review and manage support conversations across every product.</p>
        </div>
        <button className="button" type="button"><Refresh size={15} />Refresh</button>
      </header>

      <div className="content">
        <div className="toolbar">
          <div className="toolbar-left">
            <label className="search">
              <Search size={16} />
              <span className="sr-only">Search posts</span>
              <input className="search-input" value={query} onChange={(event) => setQuery(event.target.value)} placeholder="Search posts, owners, or products..." />
            </label>
            <button className="button" type="button"><Filter size={15} weight="Filled" />Filter</button>
          </div>
          <span className="result-count">{visiblePosts.length} posts</span>
        </div>

        <div className="table-shell">
          <table className="posts-table">
            <thead><tr><th>Post</th><th>Owner</th><th>Product</th><th>Status</th><th>Last activity</th><th><span className="sr-only">Open</span></th></tr></thead>
            <tbody>
              {visiblePosts.map((post) => (
                <tr key={post.id}>
                  <td><div className="post-title">{post.title}</div><div className="post-id">#{post.id}</div></td>
                  <td><div className="owner"><span className="owner-avatar">{post.initials}</span>{post.owner}</div></td>
                  <td><span className="product"><span className="product-dot" style={{ background: post.productColor }} />{post.product}</span></td>
                  <td><span className={`status ${statusClass(post.status)}`}>{post.status}</span></td>
                  <td>{post.updatedAt}</td>
                  <td><a className="post-link" href={post.url} aria-label={`Open ${post.title} in Discord`}><Link size={17} /></a></td>
                </tr>
              ))}
            </tbody>
          </table>
          <div className="table-footer">
            <span>Showing {visiblePosts.length} of {posts.length}</span>
            <div className="pagination">
              <button className="icon-button" type="button" aria-label="Previous page" disabled><ArrowLeft size={14} /></button>
              <span>Page 1 of 1</span>
              <button className="icon-button" type="button" aria-label="Next page" disabled><ArrowRight size={14} /></button>
            </div>
          </div>
        </div>
      </div>
    </>
  )
}
