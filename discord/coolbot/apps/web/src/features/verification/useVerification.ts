import { useEffect, useState } from 'react'
import type { DataPoint } from '../stats/statsTypes'

export type VerificationAttempt = { id: string; user: string; userId: string; avatarUrl: string | null; result: 'Verified' | 'Failed'; joinedAt: number | null; completedAt: number; error: string | null }
export type VerificationSnapshot = {
  summary: { enabled: boolean; verifiedToday: number; failedToday: number; completionRate: number; averageSeconds: number }
  successfulHistory: DataPoint[]; failedHistory: DataPoint[]; attempts: VerificationAttempt[]
  configuration: { enabled: boolean; channelId: string | null; roleId: string }
}

export function useVerification() {
  const [snapshot, setSnapshot] = useState<VerificationSnapshot | null>(null)
  useEffect(() => {
    let disposed = false; let socket: WebSocket | null = null; let poll: number | null = null; let reconnect: number | null = null
    async function refresh() { try { const response = await fetch('/api/verification'); if (!response.ok) return false; const data = await response.json() as VerificationSnapshot; if (!disposed) setSnapshot(data); return true } catch { return false } }
    function startPolling() { if (poll === null) poll = window.setInterval(() => void refresh(), 15_000) }
    function connect() { const protocol = window.location.protocol === 'https:' ? 'wss:' : 'ws:'; socket = new WebSocket(`${protocol}//${window.location.host}/api/realtime`); socket.addEventListener('open', () => { socket?.send(JSON.stringify({ action: 'subscribe', topics: ['verification'] })); void refresh().then((ok) => { if (ok && poll !== null) { window.clearInterval(poll); poll = null } }) }); socket.addEventListener('message', (event) => { try { const message = JSON.parse(String(event.data)) as { topic?: string }; if (message.topic === 'verification') void refresh() } catch { /* Ignore unknown realtime messages. */ } }); socket.addEventListener('close', () => { if (!disposed) { startPolling(); reconnect = window.setTimeout(connect, 2_000) } }); socket.addEventListener('error', () => socket?.close()) }
    void refresh(); connect(); return () => { disposed = true; socket?.close(); if (poll !== null) window.clearInterval(poll); if (reconnect !== null) window.clearTimeout(reconnect) }
  }, [])
  return snapshot
}
