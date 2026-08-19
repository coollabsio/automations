import { useCallback, useEffect, useState } from 'react'

export type AccessUser = { id: string; displayName: string; avatarUrl: string | null; activeSessions: number }
export type AccessSession = { id: string; userId: string; displayName: string; avatarUrl: string | null; createdAt: number; lastSeenAt: number; expiresAt: number; current: boolean }
export type AccessSnapshot = { users: AccessUser[]; sessions: AccessSession[] }

export function useAccess() {
  const [data, setData] = useState<AccessSnapshot | null>(null)
  const refresh = useCallback(async () => {
    const response = await fetch('/api/access')
    if (!response.ok) return false
    setData(await response.json() as AccessSnapshot)
    return true
  }, [])
  useEffect(() => {
    let disposed = false
    let reconnect = 0
    let socket: WebSocket | null = null
    function connect() {
      const protocol = window.location.protocol === 'https:' ? 'wss:' : 'ws:'
      socket = new WebSocket(`${protocol}//${window.location.host}/api/realtime`)
      socket.addEventListener('open', () => socket?.send(JSON.stringify({ action: 'subscribe', topics: ['access'] })))
      socket.addEventListener('message', (event) => { try { const message = JSON.parse(String(event.data)) as { topic?: string }; if (message.topic === 'access') void refresh() } catch { /* Ignore unrelated events. */ } })
      socket.addEventListener('close', () => { if (!disposed) reconnect = window.setTimeout(connect, 2_000) })
      socket.addEventListener('error', () => socket?.close())
    }
    void refresh()
    connect()
    return () => { disposed = true; window.clearTimeout(reconnect); socket?.close() }
  }, [refresh])
  return { data, refresh }
}

export async function revokeAccessSession(id: string) {
  const response = await fetch(`/api/access/sessions/${encodeURIComponent(id)}/revoke`, { method: 'POST' })
  if (!response.ok) throw new Error(await response.text() || 'The session could not be revoked.')
}

export async function revokeUserSessions(id: string) {
  const response = await fetch(`/api/access/users/${encodeURIComponent(id)}/revoke-sessions`, { method: 'POST' })
  if (!response.ok) throw new Error(await response.text() || 'The sessions could not be revoked.')
}
