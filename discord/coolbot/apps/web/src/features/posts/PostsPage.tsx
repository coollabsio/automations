import { useState } from 'react'
import { DiscordIcon } from '../../components/icons/DiscordIcon'
import { ArrowRight } from 'reicon-react'
import { TablePagination } from '../../components/tables/TablePagination'
import { PostsToolbar, type PostSort } from './PostsToolbar'
import { preloadPostDetail, usePosts } from './usePosts'

function statusClass(status: string) {
  if (status === 'Solved') return 'solved'
  if (status === 'Developer review') return 'review'
  return 'open'
}

export function PostsPage({ onNavigate }: { onNavigate: (path: string) => void }) {
  const [query, setQuery] = useState('')
  const [product, setProduct] = useState('all')
  const [status, setStatus] = useState('all')
  const [sort, setSort] = useState<PostSort>('newest')
  const [page, setPage] = useState(1)
  const [pageSize, setPageSize] = useState(10)
  const postData = usePosts({ query, product, status, sort, page, pageSize })

  async function openPost(id: string) {
    await preloadPostDetail(id)
    onNavigate(`/posts/${id}`)
  }

  return (
    <>
      <header className="page-header">
        <div>
          <h1 className="page-title">Posts</h1>
          <p className="page-description">Support posts across all configured products</p>
        </div>
      </header>

      <div className="content">
        <PostsToolbar query={query} onQueryChange={(value) => { setQuery(value); setPage(1) }} product={product} onProductChange={(value) => { setProduct(value); setPage(1) }} status={status} onStatusChange={(value) => { setStatus(value); setPage(1) }} sort={sort} onSortChange={(value) => { setSort(value); setPage(1) }} products={postData?.products ?? []} />

        <div className="table-shell">
          <table className="posts-table">
            <thead><tr><th>Post</th><th>Owner</th><th>Product</th><th>Status</th><th>Last activity</th><th>Actions</th></tr></thead>
            <tbody>
              {(postData?.items ?? []).map((post) => (
                <tr key={post.id}>
                  <td>
                    <a className="post-title post-title-link" href={`/posts/${post.id}`} onPointerEnter={() => void preloadPostDetail(post.id)} onFocus={() => void preloadPostDetail(post.id)} onClick={(event) => { event.preventDefault(); void openPost(post.id) }}>{post.title}</a>
                  </td>
                  <td><div className="owner"><img loading="lazy" className="owner-avatar" src={post.avatarUrl ?? 'https://cdn.discordapp.com/embed/avatars/0.png'} alt="" />{post.owner}</div></td>
                  <td><span className="product"><span className="product-dot" style={{ background: productColor(post.product) }} />{displayName(post.product)}</span></td>
                  <td><span className={`status ${statusClass(post.status)}`}>{post.status}</span></td>
                  <td>{relativeTime(post.updatedAt)}</td>
                  <td>
                    <div className="row-actions">
                      <a className="table-action" href={post.discordUrl} target="_blank" rel="noreferrer" aria-label={`Open ${post.title} in Discord`} title="Open in Discord"><DiscordIcon size={14} /></a>
                      <a className="table-action" href={`/posts/${post.id}`} aria-label={`View ${post.title}`} title="View post details" onPointerEnter={() => void preloadPostDetail(post.id)} onFocus={() => void preloadPostDetail(post.id)} onClick={(event) => { event.preventDefault(); void openPost(post.id) }}><ArrowRight size={14} /></a>
                    </div>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
          <TablePagination total={postData?.total ?? 0} page={page} pageSize={pageSize} onPageChange={setPage} onPageSizeChange={(size) => { setPageSize(size); setPage(1) }} />
        </div>
      </div>
    </>
  )
}

function productColor(product: string) { return product === 'coolify' ? '#6b16ed' : product === 'jean' ? '#f97316' : product === 'shoutrrr' ? '#38bdf8' : '#a1a1aa' }
function displayName(value: string) { return value.split(/[-_]/).map((part) => part.charAt(0).toUpperCase() + part.slice(1)).join(' ') }
function relativeTime(timestamp: number) {
  const seconds = Math.max(0, Math.floor(Date.now() / 1_000 - timestamp))
  if (seconds < 60) return 'Just now'
  if (seconds < 3600) return `${Math.floor(seconds / 60)} min ago`
  if (seconds < 86400) return `${Math.floor(seconds / 3600)} hr ago`
  return new Date(timestamp * 1_000).toLocaleDateString('en-US', { month: 'short', day: 'numeric' })
}
