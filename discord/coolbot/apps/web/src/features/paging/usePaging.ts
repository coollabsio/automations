import { useEffect, useState } from 'react'

const POLL_INTERVAL_MS = 15_000
const MAX_RECONNECT_MS = 30_000

export type PageRecord = {
  id: string
  title: string
  requester: string
  avatarUrl: string | null
  priority: number
  status: string
  response: string | null
  createdAt: number
  expiresAt: number
  acknowledgedAt: number | null
  discordUrl: string | null
}

export type PageList = {
  items: PageRecord[]
  page: number
  pageSize: number
  total: number
}

export type PagingConfiguration = {
  enabled: boolean
  ntfyServer: string
  duplicateCooldownMinutes: number
  responseTimeoutHours: number
  retentionHours: number
}

type PageParameters = {
  query: string
  filter: string
  sort: string
  page: number
  pageSize: number
  active: boolean
}

export function usePaging(parameters: PageParameters) {
  const [pages, setPages] = useState<PageList | null>(null)

  useEffect(() => {
    let disposed = false
    let socket: WebSocket | null = null
    let pollTimer: number | null = null
    let reconnectTimer: number | null = null
    let refreshTimer: number | null = null
    let reconnectAttempt = 0

    async function refresh() {
      try {
        const search = new URLSearchParams({
          query: parameters.query,
          filter: parameters.filter,
          sort: parameters.sort,
          page: String(parameters.page),
          page_size: String(parameters.pageSize),
          active: String(parameters.active),
        })
        const response = await fetch(`/api/paging/pages?${search}`)
        if (!response.ok) throw new Error(`Pages request failed with ${response.status}`)
        const next = await response.json() as PageList
        if (!disposed) setPages(next)
        return true
      } catch {
        return false
      }
    }

    function stopPolling() {
      if (pollTimer !== null) window.clearInterval(pollTimer)
      pollTimer = null
    }

    function startPolling() {
      if (pollTimer !== null) return
      pollTimer = window.setInterval(() => void refresh(), POLL_INTERVAL_MS)
    }

    function scheduleRefresh(delay = 250) {
      if (refreshTimer !== null) window.clearTimeout(refreshTimer)
      refreshTimer = window.setTimeout(() => {
        refreshTimer = null
        void refresh()
      }, delay)
    }

    function connect() {
      const protocol = window.location.protocol === 'https:' ? 'wss:' : 'ws:'
      socket = new WebSocket(`${protocol}//${window.location.host}/api/realtime`)
      socket.addEventListener('open', () => {
        reconnectAttempt = 0
        socket?.send(JSON.stringify({ action: 'subscribe', topics: ['paging'] }))
        void refresh().then((succeeded) => {
          if (succeeded && !disposed) stopPolling()
        })
      })
      socket.addEventListener('message', (event) => {
        try {
          const message = JSON.parse(String(event.data)) as { topic?: string; type?: string }
          if (message.topic === 'paging' && message.type === 'paging.updated') scheduleRefresh()
        } catch {
          // Ignore messages from newer protocol versions that this client does not understand.
        }
      })
      socket.addEventListener('close', () => {
        if (disposed) return
        startPolling()
        const delay = Math.min(1_000 * 2 ** reconnectAttempt, MAX_RECONNECT_MS)
        reconnectAttempt += 1
        reconnectTimer = window.setTimeout(connect, delay + Math.random() * 500)
      })
      socket.addEventListener('error', () => socket?.close())
    }

    scheduleRefresh()
    reconnectTimer = window.setTimeout(connect, 0)
    return () => {
      disposed = true
      socket?.close()
      stopPolling()
      if (reconnectTimer !== null) window.clearTimeout(reconnectTimer)
      if (refreshTimer !== null) window.clearTimeout(refreshTimer)
    }
  }, [parameters.active, parameters.filter, parameters.page, parameters.pageSize, parameters.query, parameters.sort])

  return pages
}

export function usePagingConfiguration(enabled: boolean) {
  const [configuration, setConfiguration] = useState<PagingConfiguration | null>(null)
  useEffect(() => {
    if (!enabled) return
    let active = true
    void fetch('/api/paging/configuration')
      .then((response) => {
        if (!response.ok) throw new Error(`Paging configuration request failed with ${response.status}`)
        return response.json() as Promise<PagingConfiguration>
      })
      .then((next) => { if (active) setConfiguration(next) })
      .catch(() => {})
    return () => { active = false }
  }, [enabled])
  return configuration
}
