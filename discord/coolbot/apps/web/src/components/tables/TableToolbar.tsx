import { useRef, useState } from 'react'
import { Check, Filter, Search, Sort } from 'reicon-react'

type TableToolbarProps = {
  placeholder: string
  count: string
  query?: string
  onQueryChange?: (value: string) => void
  filters?: string[]
  sorts?: string[]
}

export function TableToolbar({ placeholder, count, query, onQueryChange, filters = ['All entries', 'Active', 'Needs attention'], sorts = ['Newest first', 'Oldest first', 'Name'] }: TableToolbarProps) {
  const [localQuery, setLocalQuery] = useState('')
  const [filter, setFilter] = useState(filters[0])
  const [sort, setSort] = useState(sorts[0])
  const filterMenu = useRef<HTMLDetailsElement>(null)
  const sortMenu = useRef<HTMLDetailsElement>(null)
  const value = query ?? localQuery
  const changeQuery = onQueryChange ?? setLocalQuery

  return <div className="toolbar"><label className="search"><Search size={16} /><span className="sr-only">{placeholder}</span><input className="search-input" value={value} onChange={(event) => changeQuery(event.target.value)} placeholder={placeholder} /></label><div className="toolbar-actions"><span className="workflow-count">{count}</span><details className="dropdown" ref={filterMenu}><summary className="button"><Filter size={15} />Filter</summary><div className="dropdown-panel sort-panel">{filters.map((option) => <button key={option} className="dropdown-option" type="button" onClick={() => { setFilter(option); filterMenu.current?.removeAttribute('open') }}><span>{option}</span>{filter === option ? <Check size={14} /> : null}</button>)}</div></details><details className="dropdown" ref={sortMenu}><summary className="button"><Sort size={15} />Sort</summary><div className="dropdown-panel sort-panel">{sorts.map((option) => <button key={option} className="dropdown-option" type="button" onClick={() => { setSort(option); sortMenu.current?.removeAttribute('open') }}><span>{option}</span>{sort === option ? <Check size={14} /> : null}</button>)}</div></details></div></div>
}
