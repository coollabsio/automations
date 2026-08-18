import { useEffect, useState } from 'react'
import type { DataPoint } from '../stats/statsTypes'

export type SelfRoleEvent = { id: string; user: string; userId: string; avatarUrl: string | null; group: string; role: string | null; action: 'Added' | 'Removed' | 'Removed all'; createdAt: number }
export type SelfRoleGroup = { key: string; label: string; roles: { key: string; label: string; description: string | null; accessSummary: { type: 'channel_access' | 'notifications'; value: string } | null; roleId: string }[] }
export type SelfRoleSnapshot = {
  summary: { enabled: boolean; additionsToday: number; removalsToday: number; uniqueMembers: number; groups: number; roles: number }
  history: DataPoint[]
  events: SelfRoleEvent[]
  configuration: { enabled: boolean; channelId: string | null; groups: SelfRoleGroup[] }
}

export function useSelfRoles() {
  const [snapshot, setSnapshot] = useState<SelfRoleSnapshot | null>(null)
  useEffect(() => {
    let disposed = false; let socket: WebSocket | null = null; let poll: number | null = null; let reconnect: number | null = null
    async function refresh() { try { const response = await fetch('/api/self-roles'); if (!response.ok) return false; const data = await response.json() as SelfRoleSnapshot; if (!disposed) setSnapshot(data); return true } catch { return false } }
    function startPolling() { if (poll === null) poll = window.setInterval(() => void refresh(), 15_000) }
    function connect() { const protocol = window.location.protocol === 'https:' ? 'wss:' : 'ws:'; socket = new WebSocket(`${protocol}//${window.location.host}/api/realtime`); socket.addEventListener('open', () => { socket?.send(JSON.stringify({ action: 'subscribe', topics: ['self-roles'] })); void refresh().then((ok) => { if (ok && poll !== null) { window.clearInterval(poll); poll = null } }) }); socket.addEventListener('message', (event) => { try { const message = JSON.parse(String(event.data)) as { topic?: string }; if (message.topic === 'self-roles') void refresh() } catch { /* Ignore unknown realtime messages. */ } }); socket.addEventListener('close', () => { if (!disposed) { startPolling(); reconnect = window.setTimeout(connect, 2_000) } }); socket.addEventListener('error', () => socket?.close()) }
    void refresh(); connect(); return () => { disposed = true; socket?.close(); if (poll !== null) window.clearInterval(poll); if (reconnect !== null) window.clearTimeout(reconnect) }
  }, [])
  return snapshot
}
