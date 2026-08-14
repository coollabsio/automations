import { useEffect, useState } from 'react'
import type { StatsSnapshot } from './statsTypes'

const POLL_INTERVAL_MS = 15_000
const MAX_RECONNECT_MS = 30_000

export function useStats(hours: number) {
  const [snapshot, setSnapshot] = useState<StatsSnapshot | null>(null)

  useEffect(() => {
    let disposed = false
    let socket: WebSocket | null = null
    let pollTimer: number | null = null
    let reconnectTimer: number | null = null
    let refreshTimer: number | null = null
    let reconnectAttempt = 0

    async function refresh() {
      try {
        const response = await fetch(`/api/stats?hours=${hours}`)
        if (!response.ok) throw new Error(`Stats request failed with ${response.status}`)
        const next = await response.json() as StatsSnapshot
        if (!disposed) setSnapshot(next)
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

    function scheduleRefresh() {
      if (refreshTimer !== null) return
      refreshTimer = window.setTimeout(() => {
        refreshTimer = null
        void refresh()
      }, 500)
    }

    function connect() {
      const protocol = window.location.protocol === 'https:' ? 'wss:' : 'ws:'
      socket = new WebSocket(`${protocol}//${window.location.host}/api/realtime`)
      socket.addEventListener('open', () => {
        reconnectAttempt = 0
        socket?.send(JSON.stringify({ action: 'subscribe', topics: ['stats'] }))
        void refresh().then((succeeded) => {
          if (succeeded && !disposed) stopPolling()
        })
      })
      socket.addEventListener('message', (event) => {
        try {
          const message = JSON.parse(String(event.data)) as { topic?: string; type?: string }
          if (message.topic === 'stats' && message.type === 'stats.updated') scheduleRefresh()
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

    void refresh()
    reconnectTimer = window.setTimeout(connect, 0)

    return () => {
      disposed = true
      socket?.close()
      stopPolling()
      if (reconnectTimer !== null) window.clearTimeout(reconnectTimer)
      if (refreshTimer !== null) window.clearTimeout(refreshTimer)
    }
  }, [hours])

  return snapshot
}
