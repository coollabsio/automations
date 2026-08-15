import { useEffect, useState } from 'react'
import type { DataPoint } from '../stats/statsTypes'

export type HoneypotSnapshot = { enabled: boolean; channelId: string | null; action: string; dmEnabled: boolean; total: number; removed: number; lastTriggeredAt: number | null; history: DataPoint[] }
export type HoneypotEvent = { id: string; userId: string; member: string; avatarUrl: string | null; action: string; actionSuccess: boolean; dm: string; trigger: string; error: string | null; triggeredAt: number }
export type HoneypotPageData = { items: HoneypotEvent[]; page: number; pageSize: number; total: number }

export function useHoneypot(parameters: { query: string; filter: string; sort: string; page: number; pageSize: number }) {
  const [snapshot, setSnapshot] = useState<HoneypotSnapshot | null>(null)
  const [events, setEvents] = useState<HoneypotPageData | null>(null)
  useEffect(() => {
    let disposed = false; let socket: WebSocket | null = null; let pollTimer: number | null = null; let reconnectTimer: number | null = null
    async function refresh() {
      try {
        const query = new URLSearchParams({ query: parameters.query, filter: parameters.filter, sort: parameters.sort, page: String(parameters.page), page_size: String(parameters.pageSize) })
        const [summaryResponse, eventsResponse] = await Promise.all([fetch('/api/honeypot'), fetch(`/api/honeypot/events?${query}`)])
        if (!summaryResponse.ok || !eventsResponse.ok) return false
        const [nextSnapshot, nextEvents] = await Promise.all([summaryResponse.json() as Promise<HoneypotSnapshot>, eventsResponse.json() as Promise<HoneypotPageData>])
        if (!disposed) { setSnapshot(nextSnapshot); setEvents(nextEvents) }
        return true
      } catch { return false }
    }
    function startPolling() { if (pollTimer === null) pollTimer = window.setInterval(() => void refresh(), 15_000) }
    function connect() {
      const protocol = window.location.protocol === 'https:' ? 'wss:' : 'ws:'; socket = new WebSocket(`${protocol}//${window.location.host}/api/realtime`)
      socket.addEventListener('open', () => { socket?.send(JSON.stringify({ action: 'subscribe', topics: ['honeypot'] })); void refresh().then((ok) => { if (ok && pollTimer !== null) { window.clearInterval(pollTimer); pollTimer = null } }) })
      socket.addEventListener('message', (event) => { try { const message = JSON.parse(String(event.data)) as { topic?: string; type?: string }; if (message.topic === 'honeypot' && message.type === 'honeypot.updated') void refresh() } catch { /* Ignore unknown realtime messages. */ } })
      socket.addEventListener('close', () => { if (!disposed) { startPolling(); reconnectTimer = window.setTimeout(connect, 2_000) } }); socket.addEventListener('error', () => socket?.close())
    }
    void refresh(); connect()
    return () => { disposed = true; socket?.close(); if (pollTimer !== null) window.clearInterval(pollTimer); if (reconnectTimer !== null) window.clearTimeout(reconnectTimer) }
  }, [parameters.filter, parameters.page, parameters.pageSize, parameters.query, parameters.sort])
  return { snapshot, events }
}
