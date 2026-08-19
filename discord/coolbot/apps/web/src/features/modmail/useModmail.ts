import { useCallback, useEffect, useState } from 'react'

export type ModmailTicket = { id: string; userId: string; user: string; avatarUrl: string | null; threadId: string; status: 'Open' | 'Closed'; workflowState: 'unanswered' | 'waiting_for_reply' | 'needs_attention' | 'solved'; openedAt: number; closedAt: number | null; closedBy: string | null }
export type ModmailBlacklistEntry = { userId: string; user: string; reason: string | null; createdBy: string; createdAt: number }
export type ModmailSnapshot = {
  summary: { enabled: boolean; open: number; closed: number; blacklisted: number; latestAt: number | null }
  tickets: ModmailTicket[]
  blacklist: ModmailBlacklistEntry[]
  configuration: { enabled: boolean; guildId: string; presenceStatus: string; activity: string; presenceReconcileMinutes: number; forumChannelId: string; authorizedRoleId: string; unansweredTagId: string; waitingForReplyTagId: string; solvedTagId: string; needsAttentionTagId: string }
}

export function useModmail() {
  const [snapshot, setSnapshot] = useState<ModmailSnapshot | null>(null)
  const refresh = useCallback(async () => { const response = await fetch('/api/modmail'); if (!response.ok) return false; setSnapshot(await response.json() as ModmailSnapshot); return true }, [])
  useEffect(() => {
    let disposed = false; let socket: WebSocket | null = null; let poll: number | null = null; let reconnect: number | null = null
    async function safeRefresh() { try { if (!disposed) return await refresh() } catch { /* Polling retries transient API failures. */ } return false }
    function startPolling() { if (poll === null) poll = window.setInterval(() => void safeRefresh(), 15_000) }
    function connect() { const protocol = window.location.protocol === 'https:' ? 'wss:' : 'ws:'; socket = new WebSocket(`${protocol}//${window.location.host}/api/realtime`); socket.addEventListener('open', () => { socket?.send(JSON.stringify({ action: 'subscribe', topics: ['modmail'] })); void safeRefresh().then((ok) => { if (ok && poll !== null) { window.clearInterval(poll); poll = null } }) }); socket.addEventListener('message', (event) => { try { const message = JSON.parse(String(event.data)) as { topic?: string }; if (message.topic === 'modmail') void safeRefresh() } catch { /* Ignore unrelated events. */ } }); socket.addEventListener('close', () => { if (!disposed) { startPolling(); reconnect = window.setTimeout(connect, 2_000) } }); socket.addEventListener('error', () => socket?.close()) }
    void safeRefresh(); connect(); return () => { disposed = true; socket?.close(); if (poll !== null) window.clearInterval(poll); if (reconnect !== null) window.clearTimeout(reconnect) }
  }, [refresh])
  return { snapshot, refresh }
}
