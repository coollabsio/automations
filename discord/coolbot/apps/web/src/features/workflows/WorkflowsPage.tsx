import { useState } from 'react'
import { Calendar, CloseCircle, LockKeyhole, MessageX, Refresh, Search, Sparkles, TimeBack } from 'reicon-react'
import { DiscordIcon } from '../../components/icons/DiscordIcon'
import { workflowPages, type WorkflowItem, type WorkflowPageId } from './workflowData'

type WorkflowsPageProps = {
  path: string
  onNavigate: (path: string) => void
}

function pageIdFromPath(path: string): WorkflowPageId {
  const page = workflowPages.find((candidate) => candidate.path === path)
  return page?.id ?? 'scheduled'
}

export function WorkflowsPage({ path, onNavigate }: WorkflowsPageProps) {
  const activePage = workflowPages.find((page) => page.id === pageIdFromPath(path)) ?? workflowPages[0]
  const [query, setQuery] = useState('')
  const [removedIds, setRemovedIds] = useState<string[]>([])
  const normalizedQuery = query.trim().toLowerCase()
  const visibleItems = activePage.items
    .filter((item) => !removedIds.includes(item.id))
    .filter((item) => !normalizedQuery || `${item.title} ${item.owner} ${item.product} ${item.state}`.toLowerCase().includes(normalizedQuery))

  return (
    <div className="secondary-workspace">
      <aside className="secondary-navigation">
        <nav className="secondary-menu" aria-label="Workflow pages">
          <div className="secondary-menu-title">Workflows</div>
          {workflowPages.map((page) => {
            const Icon = workflowIcons[page.id]
            return <a key={page.id} className={`secondary-menu-item${page.id === activePage.id ? ' active' : ''}`} href={page.path} aria-current={page.id === activePage.id ? 'page' : undefined} onClick={(event) => { event.preventDefault(); setQuery(''); onNavigate(page.path) }}><Icon size={18} /><span>{page.tab}</span></a>
          })}
        </nav>
      </aside>
      <section className="secondary-page">
        <header className="page-header">
          <div><h1 className="page-title">{activePage.title}</h1><p className="page-description">{activePage.description}</p></div>
          <button className="button" type="button"><Refresh size={15} />Refresh</button>
        </header>
        <div className="content">
          <div className="toolbar">
            <label className="search"><Search size={16} /><span className="sr-only">Search {activePage.title.toLowerCase()}</span><input className="search-input" value={query} onChange={(event) => setQuery(event.target.value)} placeholder={`Search ${activePage.title.toLowerCase()}`} /></label>
            <span className="workflow-count">{visibleItems.length} {activePage.countLabel}</span>
          </div>
          <WorkflowTable items={visibleItems} timingHeading={activePage.timingHeading} cancellable={activePage.id === 'scheduled'} onCancel={(id) => setRemovedIds((current) => [...current, id])} />
        </div>
      </section>
    </div>
  )
}

const workflowIcons = {
  scheduled: Calendar,
  incomplete: MessageX,
  recovery: TimeBack,
  suggestions: Sparkles,
  'private-details': LockKeyhole,
}

function WorkflowTable({ items, timingHeading, cancellable, onCancel }: { items: WorkflowItem[]; timingHeading: string; cancellable: boolean; onCancel: (id: string) => void }) {
  return (
    <div className="table-shell">
      <table className="posts-table">
        <thead><tr><th>Post</th><th>Owner</th><th>Product</th><th>State</th><th>{timingHeading}</th><th>Actions</th></tr></thead>
        <tbody>{items.map((item) => (
          <tr key={item.id}>
            <td><div className="post-title">{item.title}</div></td>
            <td><div className="owner"><img className="owner-avatar" src={item.avatarUrl} alt="" />{item.owner}</div></td>
            <td><span className="product"><span className="product-dot" style={{ background: item.productColor }} />{item.product}</span></td>
            <td><span className={`status ${item.stateTone}`}>{item.state}</span></td>
            <td><div className="workflow-timing"><span>{item.timing}</span>{item.timingDetail ? <strong>{item.timingDetail}</strong> : null}</div></td>
            <td><div className="row-actions">
              <a className="table-action" href={item.url} target="_blank" rel="noreferrer" aria-label={`Open ${item.title} in Discord`} title="Open in Discord"><DiscordIcon size={14} /></a>
              {cancellable ? <button className="table-action destructive-action" type="button" aria-label={`Cancel closure for ${item.title}`} title="Cancel scheduled closure" onClick={() => onCancel(item.id)}><CloseCircle size={15} /></button> : null}
            </div></td>
          </tr>
        ))}</tbody>
      </table>
      <div className="table-footer"><span>Showing {items.length} of {items.length}</span></div>
    </div>
  )
}
