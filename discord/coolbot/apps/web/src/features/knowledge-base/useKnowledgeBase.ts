import { useEffect, useState } from 'react'

export type KnowledgeEntry = { product: string; name: string; link: string }
export type SyncRecord = { id: string; product: string; status: 'updated' | 'unchanged' | 'failed'; entryCount: number; triggeredBy: string; detail: string | null; syncedAt: number }
export type DocumentationConfiguration = { product: string; indexUrl: string; syncMinutes: number; entryCount: number; lastSyncedAt: number | null }
export type Page<T> = { items: T[]; page: number; pageSize: number; total: number }

type Parameters = { query: string; filter: string; page: number; pageSize: number }

export function useKnowledgeEntries(parameters: Parameters, enabled = true) { return useKnowledgePage<KnowledgeEntry>('entries', 'product', parameters, enabled) }
export function useSyncHistory(parameters: Parameters, enabled = true) { return useKnowledgePage<SyncRecord>('history', 'status', parameters, enabled) }

function useKnowledgePage<T>(endpoint: string, filterName: string, parameters: Parameters, enabled: boolean) {
  const [data, setData] = useState<Page<T> | null>(null)
  useEffect(() => {
    if (!enabled) return
    let disposed = false
    let socket: WebSocket | null = null
    let pollTimer: number | null = null
    let reconnectTimer: number | null = null
    async function refresh() {
      try {
        const query = new URLSearchParams({ query: parameters.query, [filterName]: parameters.filter, page: String(parameters.page), page_size: String(parameters.pageSize) })
        const response = await fetch(`/api/knowledge-base/${endpoint}?${query}`)
        if (!response.ok) return false
        const next = await response.json() as Page<T>
        if (!disposed) setData(next)
        return true
      } catch { return false }
    }
    function startPolling() { if (pollTimer === null) pollTimer = window.setInterval(() => void refresh(), 15_000) }
    function connect() {
      const protocol = window.location.protocol === 'https:' ? 'wss:' : 'ws:'
      socket = new WebSocket(`${protocol}//${window.location.host}/api/realtime`)
      socket.addEventListener('open', () => { socket?.send(JSON.stringify({ action: 'subscribe', topics: ['knowledge-base'] })); void refresh().then((ok) => { if (ok && pollTimer !== null) { window.clearInterval(pollTimer); pollTimer = null } }) })
      socket.addEventListener('message', (event) => { try { const message = JSON.parse(String(event.data)) as { topic?: string; type?: string }; if (message.topic === 'knowledge-base' && message.type === 'knowledge-base.updated') void refresh() } catch { /* Ignore unknown realtime messages. */ } })
      socket.addEventListener('close', () => { if (!disposed) { startPolling(); reconnectTimer = window.setTimeout(connect, 2_000) } })
      socket.addEventListener('error', () => socket?.close())
    }
    void refresh(); connect()
    return () => { disposed = true; socket?.close(); if (pollTimer !== null) window.clearInterval(pollTimer); if (reconnectTimer !== null) window.clearTimeout(reconnectTimer) }
  }, [enabled, endpoint, filterName, parameters.filter, parameters.page, parameters.pageSize, parameters.query])
  return data
}

export function useDocumentationConfiguration() {
  const [configuration, setConfiguration] = useState<DocumentationConfiguration[]>([])
  useEffect(() => { let active = true; void fetch('/api/knowledge-base/configuration').then((response) => response.ok ? response.json() : []).then((data) => { if (active) setConfiguration(data as DocumentationConfiguration[]) }).catch(() => undefined); return () => { active = false } }, [])
  return configuration
}

export async function syncDocumentation() {
  const response = await fetch('/api/knowledge-base/sync', { method: 'POST' })
  if (!response.ok) throw new Error(await response.text() || 'Documentation synchronization failed.')
  return response.json() as Promise<{ message: string; products: number }>
}
