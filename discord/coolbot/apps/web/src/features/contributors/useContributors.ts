import { useEffect, useState } from 'react'
import type { DataPoint } from '../stats/statsTypes'

export type Contributor = { id: string; discord: string; discordId: string; avatarUrl: string | null; github: string | null; repositories: number | null; grantedBy: string; grantedAt: number }
export type ContributorRepository = { name: string; contributors: number; lastSyncAt: number | null; state: string; error: string | null }
export type ContributorSnapshot = {
  summary: { roleHolders: number; githubVerified: number; manualGrants: number; claimsToday: number; repositories: number; lastSyncAt: number | null }
  history: DataPoint[]
  contributors: Contributor[]
  repositories: ContributorRepository[]
  configuration: { enabled: boolean; roleId: string; repositoryCount: number; syncHours: number; verificationExpiryMinutes: number }
}

export function useContributors() {
  const [snapshot, setSnapshot] = useState<ContributorSnapshot | null>(null)
  const [error, setError] = useState<string | null>(null)
  async function refresh() {
    try {
      const response = await fetch('/api/contributors')
      if (!response.ok) throw new Error('Failed to load contributor data')
      setSnapshot(await response.json() as ContributorSnapshot); setError(null); return true
    } catch (cause) { setError(cause instanceof Error ? cause.message : 'Failed to load contributor data'); return false }
  }
  useEffect(() => {
    let disposed = false; let socket: WebSocket | null = null; let pollTimer: number | null = null; let reconnectTimer: number | null = null
    function startPolling() { if (pollTimer === null) pollTimer = window.setInterval(() => { if (!disposed) void refresh() }, 15_000) }
    function connect() {
      const protocol = window.location.protocol === 'https:' ? 'wss:' : 'ws:'; socket = new WebSocket(`${protocol}//${window.location.host}/api/realtime`)
      socket.addEventListener('open', () => { socket?.send(JSON.stringify({ action: 'subscribe', topics: ['contributors'] })); void refresh().then((ok) => { if (ok && pollTimer !== null) { window.clearInterval(pollTimer); pollTimer = null } }) })
      socket.addEventListener('message', (event) => { try { const message = JSON.parse(String(event.data)) as { topic?: string }; if (message.topic === 'contributors') void refresh() } catch { /* Ignore unknown realtime messages. */ } })
      socket.addEventListener('close', () => { if (!disposed) { startPolling(); reconnectTimer = window.setTimeout(connect, 2_000) } }); socket.addEventListener('error', () => socket?.close())
    }
    void refresh(); connect()
    return () => { disposed = true; socket?.close(); if (pollTimer !== null) window.clearInterval(pollTimer); if (reconnectTimer !== null) window.clearTimeout(reconnectTimer) }
  }, [])
  return { snapshot, error, refresh }
}

export async function synchronizeContributors() {
  const response = await fetch('/api/contributors/sync', { method: 'POST' })
  const result = await response.json() as { contributors?: number; error?: string }
  if (!response.ok) throw new Error(result.error ?? 'Contributor synchronization failed')
  return result.contributors ?? 0
}
