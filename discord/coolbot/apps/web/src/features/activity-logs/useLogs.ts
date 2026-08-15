import { useEffect, useState } from 'react'

export type LogEntry = {
  id: string
  summary: string
  level: 'information' | 'error'
  feature: string
  actor: string
  context: string
  details: string
  url: string | null
  occurredAt: number
}

type LogList = { items: LogEntry[]; page: number; pageSize: number; total: number }

export function useLogs(parameters: { query: string; level: string; page: number; pageSize: number }) {
  const [logs, setLogs] = useState<LogList | null>(null)
  useEffect(() => {
    let disposed = false
    let socket: WebSocket | null = null
    let pollTimer: number | null = null
    let reconnectTimer: number | null = null
    async function refresh() {
      try {
        const query = new URLSearchParams({ query: parameters.query, level: parameters.level, page: String(parameters.page), page_size: String(parameters.pageSize) })
        const response = await fetch(`/api/logs?${query}`)
        if (!response.ok) return false
        const next = await response.json() as LogList
        if (!disposed) setLogs(next)
        return true
      } catch { return false }
    }
    function startPolling() {
      if (pollTimer !== null) return
      pollTimer = window.setInterval(() => void refresh(), 15_000)
    }
    function connect() {
      const protocol = window.location.protocol === 'https:' ? 'wss:' : 'ws:'
      socket = new WebSocket(`${protocol}//${window.location.host}/api/realtime`)
      socket.addEventListener('open', () => {
        socket?.send(JSON.stringify({ action: 'subscribe', topics: ['logs'] }))
        void refresh().then((ok) => { if (ok && pollTimer !== null) { window.clearInterval(pollTimer); pollTimer = null } })
      })
      socket.addEventListener('message', (event) => {
        try {
          const message = JSON.parse(String(event.data)) as { topic?: string; type?: string }
          if (message.topic === 'logs' && message.type === 'logs.updated') void refresh()
        } catch { /* Ignore unknown realtime messages. */ }
      })
      socket.addEventListener('close', () => { if (!disposed) { startPolling(); reconnectTimer = window.setTimeout(connect, 2_000) } })
      socket.addEventListener('error', () => socket?.close())
    }
    void refresh()
    connect()
    return () => {
      disposed = true
      socket?.close()
      if (pollTimer !== null) window.clearInterval(pollTimer)
      if (reconnectTimer !== null) window.clearTimeout(reconnectTimer)
    }
  }, [parameters.level, parameters.page, parameters.pageSize, parameters.query])
  return logs
}
