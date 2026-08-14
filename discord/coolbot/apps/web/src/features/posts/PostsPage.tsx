import { useState } from 'react'
import { ArrowLeft, ArrowRight, MessageText, Refresh, Sparkles } from 'reicon-react'
import { DiscordIcon } from '../../components/icons/DiscordIcon'
import { PostsToolbar, type PostSort } from './PostsToolbar'
import { posts } from './posts'

function statusClass(status: string) {
  if (status === 'Solved') return 'solved'
  if (status === 'Developer review') return 'review'
  return 'open'
}

export function PostsPage() {
  const [query, setQuery] = useState('')
  const [product, setProduct] = useState('All products')
  const [status, setStatus] = useState('All statuses')
  const [sort, setSort] = useState<PostSort>('newest')
  const normalizedQuery = query.trim().toLowerCase()
  const visiblePosts = posts
    .filter((post) => !normalizedQuery || `${post.title} ${post.owner} ${post.product}`.toLowerCase().includes(normalizedQuery))
    .filter((post) => product === 'All products' || post.product === product)
    .filter((post) => status === 'All statuses' || post.status === status)
    .toSorted((left, right) => {
      if (sort === 'oldest') return posts.indexOf(right) - posts.indexOf(left)
      if (sort === 'title') return left.title.localeCompare(right.title)
      if (sort === 'product') return left.product.localeCompare(right.product)
      return posts.indexOf(left) - posts.indexOf(right)
    })

  return (
    <>
      <header className="page-header">
        <div>
          <h1 className="page-title">Posts</h1>
          <p className="page-description">{posts.length} support posts across all products</p>
        </div>
        <button className="button" type="button"><Refresh size={15} />Refresh</button>
      </header>

      <div className="content">
        <PostsToolbar query={query} onQueryChange={setQuery} product={product} onProductChange={setProduct} status={status} onStatusChange={setStatus} sort={sort} onSortChange={setSort} />

        <div className="table-shell">
          <table className="posts-table">
            <thead><tr><th>Post</th><th>Owner</th><th>Product</th><th>Status</th><th>Last activity</th><th>Actions</th></tr></thead>
            <tbody>
              {visiblePosts.map((post) => (
                <tr key={post.id}>
                  <td>
                    <div className="post-cell">
                      <span className="post-icon"><MessageText size={16} /></span>
                      <div className="post-copy"><div className="post-title">{post.title}</div></div>
                    </div>
                  </td>
                  <td><div className="owner"><img className="owner-avatar" src={post.avatarUrl} alt="" />{post.owner}</div></td>
                  <td><span className="product"><span className="product-dot" style={{ background: post.productColor }} />{post.product}</span></td>
                  <td><span className={`status ${statusClass(post.status)}`}>{post.status}</span></td>
                  <td>{post.updatedAt}</td>
                  <td>
                    <div className="row-actions">
                      <a className="table-action" href={post.url} target="_blank" rel="noreferrer" aria-label={`Open ${post.title} in Discord`} title="Open in Discord"><DiscordIcon size={14} /></a>
                      <button className="table-action" type="button" aria-label={`Open actions for ${post.title}`} title="Post actions"><Sparkles size={14} weight="Filled" /></button>
                    </div>
                  </td>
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
