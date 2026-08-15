import { useRef, useState } from 'react'
import { Check, Search } from 'reicon-react'
import { useCloseDropdowns } from './useCloseDropdowns'

type TableToolbarProps = {
  placeholder: string
  query?: string
  onQueryChange?: (value: string) => void
  filters?: string[]
  sorts?: string[]
  onFilterChange?: (value: string) => void
  onSortChange?: (value: string) => void
}

export function TableToolbar({ placeholder, query, onQueryChange, filters = ['All entries', 'Active', 'Needs attention'], sorts = ['Newest first', 'Oldest first', 'Name'], onFilterChange, onSortChange }: TableToolbarProps) {
  const [localQuery, setLocalQuery] = useState('')
  const [filter, setFilter] = useState(filters[0])
  const [sort, setSort] = useState(sorts[0])
  const filterMenu = useRef<HTMLDetailsElement>(null)
  const sortMenu = useRef<HTMLDetailsElement>(null)
  useCloseDropdowns(filterMenu, sortMenu)
  const value = query ?? localQuery
  const changeQuery = onQueryChange ?? setLocalQuery

  return <div className="toolbar"><label className="search"><Search size={16} /><span className="sr-only">{placeholder}</span><input className="search-input" value={value} onChange={(event) => changeQuery(event.target.value)} placeholder={placeholder} /></label>{filters.length > 1 || sorts.length > 1 ? <div className="toolbar-actions">{filters.length > 1 ? <details className="dropdown table-listbox" ref={filterMenu}><summary className="listbox-trigger"><span className="listbox-trigger-label">{filter}</span><ListboxChevron /></summary><div className="listbox-panel">{filters.map((option) => <button key={option} className="listbox-option" type="button" onClick={() => { setFilter(option); onFilterChange?.(option); filterMenu.current?.removeAttribute('open') }}><span>{option}</span>{filter === option ? <Check size={14} /> : null}</button>)}</div></details> : null}{sorts.length > 1 ? <details className="dropdown table-listbox" ref={sortMenu}><summary className="listbox-trigger"><span className="listbox-trigger-label">{sort}</span><ListboxChevron /></summary><div className="listbox-panel">{sorts.map((option) => <button key={option} className="listbox-option" type="button" onClick={() => { setSort(option); onSortChange?.(option); sortMenu.current?.removeAttribute('open') }}><span>{option}</span>{sort === option ? <Check size={14} /> : null}</button>)}</div></details> : null}</div> : null}</div>
}

function ListboxChevron() {
  return <svg aria-hidden="true" viewBox="0 0 24 24" fill="none"><path d="m8 9 4-4 4 4m0 6-4 4-4-4" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" /></svg>
}
