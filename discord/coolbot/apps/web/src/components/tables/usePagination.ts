import { useState } from 'react'

export function usePagination<T>(items: T[]) {
  const [requestedPage, setRequestedPage] = useState(1)
  const [pageSize, setPageSize] = useState(10)
  const pageCount = Math.max(1, Math.ceil(items.length / pageSize))
  const page = Math.min(requestedPage, pageCount)
  const start = (page - 1) * pageSize

  return {
    items: items.slice(start, start + pageSize),
    pagination: { page, pageSize, total: items.length, onPageChange: setRequestedPage, onPageSizeChange: (size: number) => { setPageSize(size); setRequestedPage(1) } },
  }
}
