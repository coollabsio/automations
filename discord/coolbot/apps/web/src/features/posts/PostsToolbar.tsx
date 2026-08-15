import { useRef } from 'react'
import { Check, Search } from 'reicon-react'
import { useCloseDropdowns } from '../../components/tables/useCloseDropdowns'

export type PostSort = 'newest' | 'oldest' | 'title' | 'product'

type PostsToolbarProps = {
  query: string
  onQueryChange: (value: string) => void
  product: string
  onProductChange: (value: string) => void
  status: string
  onStatusChange: (value: string) => void
  sort: PostSort
  onSortChange: (value: PostSort) => void
  products: string[]
}

const statuses = ['all', 'Open', 'Solved', 'Developer review', 'Waiting for reply', 'Unanswered']
const sorts: { label: string; value: PostSort }[] = [
  { label: 'Newest activity', value: 'newest' },
  { label: 'Oldest activity', value: 'oldest' },
  { label: 'Title', value: 'title' },
  { label: 'Product', value: 'product' },
]

export function PostsToolbar(props: PostsToolbarProps) {
  const filterMenu = useRef<HTMLDetailsElement>(null)
  const sortMenu = useRef<HTMLDetailsElement>(null)
  useCloseDropdowns(filterMenu, sortMenu)
  const products = ['all', ...props.products]
  const activeFilters = Number(props.product !== 'all') + Number(props.status !== 'all')

  function selectFilter(kind: 'product' | 'status', value: string) {
    if (kind === 'product') props.onProductChange(value)
    else props.onStatusChange(value)
    filterMenu.current?.removeAttribute('open')
  }

  function selectSort(value: PostSort) {
    props.onSortChange(value)
    sortMenu.current?.removeAttribute('open')
  }

  return (
    <div className="toolbar">
      <label className="search">
        <Search size={16} />
        <span className="sr-only">Search posts</span>
        <input className="search-input" value={props.query} onChange={(event) => props.onQueryChange(event.target.value)} placeholder="Search posts" />
      </label>
      <div className="toolbar-actions">
        <details className="dropdown table-listbox" ref={filterMenu}>
          <summary className="listbox-trigger"><span className="listbox-trigger-label">{activeFilters > 0 ? `${activeFilters} filters` : 'All posts'}</span><ListboxChevron /></summary>
          <div className="listbox-panel filter-panel">
            <DropdownGroup label="Product" options={products} selected={props.product} onSelect={(value) => selectFilter('product', value)} format={(value) => value === 'all' ? 'All products' : displayName(value)} />
            <div className="dropdown-divider" />
            <DropdownGroup label="Status" options={statuses} selected={props.status} onSelect={(value) => selectFilter('status', value)} format={(value) => value === 'all' ? 'All statuses' : value} />
          </div>
        </details>
        <details className="dropdown table-listbox" ref={sortMenu}>
          <summary className="listbox-trigger"><span className="listbox-trigger-label">{sorts.find((option) => option.value === props.sort)?.label}</span><ListboxChevron /></summary>
          <div className="listbox-panel sort-panel">
            {sorts.map((option) => <DropdownOption key={option.value} label={option.label} selected={props.sort === option.value} onClick={() => selectSort(option.value)} />)}
          </div>
        </details>
      </div>
    </div>
  )
}

function DropdownGroup({ label, options, selected, onSelect, format }: { label: string; options: string[]; selected: string; onSelect: (value: string) => void; format: (value: string) => string }) {
  return <div><div className="dropdown-label">{label}</div>{options.map((option) => <DropdownOption key={option} label={format(option)} selected={selected === option} onClick={() => onSelect(option)} />)}</div>
}

function displayName(value: string) { return value.split(/[-_]/).map((part) => part.charAt(0).toUpperCase() + part.slice(1)).join(' ') }

function DropdownOption({ label, selected, onClick }: { label: string; selected: boolean; onClick: () => void }) {
  return <button className="listbox-option" type="button" onClick={onClick}><span>{label}</span>{selected ? <Check size={14} /> : null}</button>
}

function ListboxChevron() {
  return <svg aria-hidden="true" viewBox="0 0 24 24" fill="none"><path d="m8 9 4-4 4 4m0 6-4 4-4-4" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" /></svg>
}
