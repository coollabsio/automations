import { useRef } from 'react'
import { ArrowLeft, ArrowRight, Check } from 'reicon-react'
import { useCloseDropdowns } from './useCloseDropdowns'

const pageSizes = [5, 10, 20]

type TablePaginationProps = {
  page?: number
  pageSize?: number
  total: number
  onPageChange?: (page: number) => void
  onPageSizeChange?: (pageSize: number) => void
}

export function TablePagination({ page = 1, pageSize = 10, total, onPageChange, onPageSizeChange }: TablePaginationProps) {
  const pageSizeMenu = useRef<HTMLDetailsElement>(null)
  useCloseDropdowns(pageSizeMenu)
  const pageCount = Math.max(1, Math.ceil(total / pageSize))
  const currentPage = Math.min(page, pageCount)
  const first = total === 0 ? 0 : (currentPage - 1) * pageSize + 1
  const last = Math.min(currentPage * pageSize, total)

  return <div className="table-footer"><span>Showing {first}–{last} of {total}</span><div className="pagination"><div className="pagination-size-group"><span>Rows per page</span><details className={`dropdown pagination-size${onPageSizeChange ? '' : ' disabled'}`} ref={pageSizeMenu}><summary className="listbox-trigger" aria-label="Rows per page" onClick={(event) => { if (!onPageSizeChange) event.preventDefault() }}><span className="listbox-trigger-label">{pageSize}</span><PaginationChevron /></summary><div className="listbox-panel">{pageSizes.map((size) => <button key={size} className="listbox-option" type="button" onClick={() => { onPageSizeChange?.(size); pageSizeMenu.current?.removeAttribute('open') }}><span>{size}</span>{pageSize === size ? <Check size={14} /> : null}</button>)}</div></details></div><button className="icon-button" type="button" aria-label="Previous page" disabled={currentPage === 1 || !onPageChange} onClick={() => onPageChange?.(currentPage - 1)}><ArrowLeft size={14} /></button><span>Page {currentPage} of {pageCount}</span><button className="icon-button" type="button" aria-label="Next page" disabled={currentPage === pageCount || !onPageChange} onClick={() => onPageChange?.(currentPage + 1)}><ArrowRight size={14} /></button></div></div>
}

function PaginationChevron() {
  return <svg aria-hidden="true" viewBox="0 0 24 24" fill="none"><path d="m8 9 4-4 4 4m0 6-4 4-4-4" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" /></svg>
}
