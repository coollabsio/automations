import { useState } from 'react'
import { ArrowUpRightSquare, Refresh, Search } from 'reicon-react'
import { knowledgeEntries } from './knowledgeBaseData'

export function KnowledgeBasePage() {
  const [query, setQuery] = useState('')
  const normalizedQuery = query.trim().toLowerCase()
  const visibleEntries = knowledgeEntries.filter((entry) => !normalizedQuery || `${entry.name} ${entry.link} ${entry.product}`.toLowerCase().includes(normalizedQuery))

  return (
    <>
      <header className="page-header">
        <div><h1 className="page-title">Knowledge base</h1><p className="page-description">Documentation and guides available to moderators from Discord</p></div>
        <button className="button" type="button"><Refresh size={15} />Sync documentation</button>
      </header>
      <div className="content">
        <div className="toolbar">
          <label className="search"><Search size={16} /><span className="sr-only">Search documentation</span><input className="search-input" value={query} onChange={(event) => setQuery(event.target.value)} placeholder="Search documentation" /></label>
          <span className="workflow-count">{visibleEntries.length} guides</span>
        </div>
        <div className="table-shell">
          <table className="posts-table">
            <thead><tr><th>Title</th><th>Product</th><th>URL</th><th>Actions</th></tr></thead>
            <tbody>{visibleEntries.map((entry) => <tr key={entry.link}><td><div className="post-title">{entry.name}</div></td><td><span className="product"><span className="product-dot" style={{ background: '#6b16ed' }} />{entry.product}</span></td><td><span className="knowledge-link">{entry.link}</span></td><td><a className="table-action" href={entry.link} target="_blank" rel="noreferrer" aria-label={`Open ${entry.name}`} title="Open guide"><ArrowUpRightSquare size={14} /></a></td></tr>)}</tbody>
          </table>
          <div className="table-footer"><span>Showing {visibleEntries.length} of {knowledgeEntries.length}</span></div>
        </div>
      </div>
    </>
  )
}
