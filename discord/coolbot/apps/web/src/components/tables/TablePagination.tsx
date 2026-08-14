import { ArrowLeft, ArrowRight } from 'reicon-react'

const pageSizes = [5, 10, 20]

type TablePaginationProps = {
  page?: number
  pageSize?: number
  total: number
  onPageChange?: (page: number) => void
  onPageSizeChange?: (pageSize: number) => void
}

export function TablePagination({ page = 1, pageSize = 5, total, onPageChange, onPageSizeChange }: TablePaginationProps) {
  const pageCount = Math.max(1, Math.ceil(total / pageSize))
  const currentPage = Math.min(page, pageCount)
  const first = total === 0 ? 0 : (currentPage - 1) * pageSize + 1
  const last = Math.min(currentPage * pageSize, total)

  return <div className="table-footer"><span>Showing {first}–{last} of {total}</span><div className="pagination"><label><span>Rows per page</span><select value={pageSize} onChange={(event) => onPageSizeChange?.(Number(event.target.value))} disabled={!onPageSizeChange}>{pageSizes.map((size) => <option key={size} value={size}>{size}</option>)}</select></label><button className="icon-button" type="button" aria-label="Previous page" disabled={currentPage === 1 || !onPageChange} onClick={() => onPageChange?.(currentPage - 1)}><ArrowLeft size={14} /></button><span>Page {currentPage} of {pageCount}</span><button className="icon-button" type="button" aria-label="Next page" disabled={currentPage === pageCount || !onPageChange} onClick={() => onPageChange?.(currentPage + 1)}><ArrowRight size={14} /></button></div></div>
}
