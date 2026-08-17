import { useCallback, useEffect, useState } from 'react'

export type WorkflowItem = { id: string; title: string; owner: string; avatarUrl: string | null; product: string; state: string; timingAt: number; detail: string | null; url: string }
export type WorkflowList = { items: WorkflowItem[]; total: number; page: number; pageSize: number }

export function useWorkflows(kind: string, parameters: { query: string; state: string; sort: string; page: number; pageSize: number }) {
  const [data, setData] = useState<WorkflowList | null>(null)
  const refresh = useCallback(async () => {
    const query = new URLSearchParams({ query: parameters.query, state: parameters.state, sort: parameters.sort, page: String(parameters.page), page_size: String(parameters.pageSize) })
    try { const response = await fetch(`/api/workflows/${kind}?${query}`); if (!response.ok) return false; setData(await response.json() as WorkflowList); return true } catch { return false }
  }, [kind, parameters.page, parameters.pageSize, parameters.query, parameters.sort, parameters.state])
  useEffect(() => {
    let disposed = false; let socket: WebSocket | null = null; let poll: number | null = null; let reconnect: number | null = null
    function startPolling() { if (poll === null) poll = window.setInterval(() => { if (!disposed) void refresh() }, 15_000) }
    function connect() { const protocol = window.location.protocol === 'https:' ? 'wss:' : 'ws:'; socket = new WebSocket(`${protocol}//${window.location.host}/api/realtime`); socket.addEventListener('open', () => { socket?.send(JSON.stringify({ action: 'subscribe', topics: ['posts'] })); void refresh().then((ok) => { if (ok && poll !== null) { window.clearInterval(poll); poll = null } }) }); socket.addEventListener('message', (event) => { try { const message = JSON.parse(String(event.data)) as { topic?: string }; if (message.topic === 'posts') void refresh() } catch { /* Ignore unrelated realtime events. */ } }); socket.addEventListener('close', () => { if (!disposed) { startPolling(); reconnect = window.setTimeout(connect, 2_000) } }); socket.addEventListener('error', () => socket?.close()) }
    void refresh(); connect(); return () => { disposed = true; socket?.close(); if (poll !== null) window.clearInterval(poll); if (reconnect !== null) window.clearTimeout(reconnect) }
  }, [refresh])
  return { data, refresh }
}

export async function cancelScheduledClosure(id: string) {
  const response = await fetch(`/api/workflows/scheduled/${id}/cancel`, { method: 'POST' })
  if (!response.ok) throw new Error(await response.text() || 'Scheduled closure could not be cancelled.')
}
