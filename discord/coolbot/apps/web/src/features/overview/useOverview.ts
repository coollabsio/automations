import { useEffect, useState } from 'react'
import type { DataPoint } from '../stats/statsTypes'

export type OverviewSnapshot = {
  totalPosts: number
  solvedPosts: number
  memberJoins: number
  memberLeaves: number
  supportPostHistory: DataPoint[]
  recentActivity: Array<{ id: number; event: string; product: string; status: string; occurredAt: number; url: string }>
}

export function useOverview(days: number) {
  const [snapshot, setSnapshot] = useState<OverviewSnapshot | null>(null)
  useEffect(() => {
    let disposed = false; let socket: WebSocket | null = null; let poll: number | null = null; let reconnect: number | null = null
    async function refresh() { try { const response = await fetch(`/api/overview?days=${days}`); if (!response.ok) return false; const data = await response.json() as OverviewSnapshot; if (!disposed) setSnapshot(data); return true } catch { return false } }
    function startPolling() { if (poll === null) poll = window.setInterval(() => void refresh(), 15_000) }
    function connect() { const protocol = window.location.protocol === 'https:' ? 'wss:' : 'ws:'; socket = new WebSocket(`${protocol}//${window.location.host}/api/realtime`); socket.addEventListener('open', () => { socket?.send(JSON.stringify({ action: 'subscribe', topics: ['posts', 'members'] })); void refresh().then((ok) => { if (ok && poll !== null) { window.clearInterval(poll); poll = null } }) }); socket.addEventListener('message', (event) => { try { const message = JSON.parse(String(event.data)) as { topic?: string }; if (message.topic === 'posts' || message.topic === 'members') void refresh() } catch { /* Ignore unrelated realtime events. */ } }); socket.addEventListener('close', () => { if (!disposed) { startPolling(); reconnect = window.setTimeout(connect, 2_000) } }); socket.addEventListener('error', () => socket?.close()) }
    void refresh(); connect(); return () => { disposed = true; socket?.close(); if (poll !== null) window.clearInterval(poll); if (reconnect !== null) window.clearTimeout(reconnect) }
  }, [days])
  return snapshot
}
