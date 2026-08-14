import { useRef } from 'react'
import { Check, Filter, Search, Sort } from 'reicon-react'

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
}

const products = ['All products', 'Coolify', 'Shoutrrr', 'Jean']
const statuses = ['All statuses', 'Open', 'Solved', 'Developer review']
const sorts: { label: string; value: PostSort }[] = [
  { label: 'Newest activity', value: 'newest' },
  { label: 'Oldest activity', value: 'oldest' },
  { label: 'Title', value: 'title' },
  { label: 'Product', value: 'product' },
]

export function PostsToolbar(props: PostsToolbarProps) {
  const filterMenu = useRef<HTMLDetailsElement>(null)
  const sortMenu = useRef<HTMLDetailsElement>(null)
  const activeFilters = Number(props.product !== products[0]) + Number(props.status !== statuses[0])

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
        <details className="dropdown" ref={filterMenu}>
          <summary className="button"><Filter size={15} weight="Filled" />Filter{activeFilters > 0 ? <span className="filter-count">{activeFilters}</span> : null}</summary>
          <div className="dropdown-panel filter-panel">
            <DropdownGroup label="Product" options={products} selected={props.product} onSelect={(value) => selectFilter('product', value)} />
            <div className="dropdown-divider" />
            <DropdownGroup label="Status" options={statuses} selected={props.status} onSelect={(value) => selectFilter('status', value)} />
          </div>
        </details>
        <details className="dropdown" ref={sortMenu}>
          <summary className="button"><Sort size={15} />Sort</summary>
          <div className="dropdown-panel sort-panel">
            {sorts.map((option) => <DropdownOption key={option.value} label={option.label} selected={props.sort === option.value} onClick={() => selectSort(option.value)} />)}
          </div>
        </details>
      </div>
    </div>
  )
}

function DropdownGroup({ label, options, selected, onSelect }: { label: string; options: string[]; selected: string; onSelect: (value: string) => void }) {
  return <div><div className="dropdown-label">{label}</div>{options.map((option) => <DropdownOption key={option} label={option} selected={selected === option} onClick={() => onSelect(option)} />)}</div>
}

function DropdownOption({ label, selected, onClick }: { label: string; selected: boolean; onClick: () => void }) {
  return <button className="dropdown-option" type="button" onClick={onClick}><span>{label}</span>{selected ? <Check size={14} /> : null}</button>
}
