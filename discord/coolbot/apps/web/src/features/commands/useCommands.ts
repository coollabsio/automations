import { useEffect, useState } from 'react'

const POLL_INTERVAL_MS = 15_000
const MAX_RECONNECT_MS = 30_000

export type BotCommand = {
  name: string
  description: string
  access: 'Everyone' | 'Moderators'
  scope: string
  uses: number
  successRate: number | null
  averageLatencyMs: number | null
  lastUsedAt: number | null
  status: 'Enabled' | 'Not registered'
}

export function useCommands() {
  const [commands, setCommands] = useState<BotCommand[]>([])
  useEffect(() => {
    let disposed = false
    let socket: WebSocket | null = null
    let pollTimer: number | null = null
    let reconnectTimer: number | null = null
    let refreshTimer: number | null = null
    let reconnectAttempt = 0

    const refresh = async () => {
      try {
        const response = await fetch('/api/commands')
        if (!response.ok) throw new Error(`Commands request failed with ${response.status}`)
        const next = await response.json() as BotCommand[]
        if (!disposed) setCommands(next)
        return true
      } catch {
        return false
      }
    }

    const stopPolling = () => {
      if (pollTimer !== null) window.clearInterval(pollTimer)
      pollTimer = null
    }

    const startPolling = () => {
      if (pollTimer !== null) return
      pollTimer = window.setInterval(() => void refresh(), POLL_INTERVAL_MS)
    }

    const scheduleRefresh = () => {
      if (refreshTimer !== null) return
      refreshTimer = window.setTimeout(() => {
        refreshTimer = null
        void refresh()
      }, 250)
    }

    const connect = () => {
      const protocol = window.location.protocol === 'https:' ? 'wss:' : 'ws:'
      socket = new WebSocket(`${protocol}//${window.location.host}/api/realtime`)
      socket.addEventListener('open', () => {
        reconnectAttempt = 0
        socket?.send(JSON.stringify({ action: 'subscribe', topics: ['commands'] }))
        void refresh().then((succeeded) => {
          if (succeeded && !disposed) stopPolling()
        })
      })
      socket.addEventListener('message', (event) => {
        try {
          const message = JSON.parse(String(event.data)) as { topic?: string; type?: string }
          if (message.topic === 'commands' && message.type === 'commands.updated') scheduleRefresh()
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
  }, [])
  return commands
}
