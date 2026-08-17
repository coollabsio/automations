import { useEffect, useState } from 'react'
import type { DataPoint } from '../stats/statsTypes'

export type Detection = { messageId: string; channelId: string; userId: string; user: string; avatarUrl: string | null; categories: string[]; sources: string[]; dmDelivered: boolean; messageUrl: string; detectedAt: number; updatedAt: number }
export type SensitiveSnapshot = {
  summary: { enabled: boolean; flagged: number; dmFailures: number; processed: number; queued: number; processing: number; dropped: number }
  categories: { category: string; count: number }[]
  history: DataPoint[]
  items: Detection[]
  configuration: { enabled: boolean; detections: { emailAddresses: boolean; publicIpAddresses: boolean; credentialUrls: boolean; privateKeys: boolean; apiTokens: boolean; assignedSecrets: boolean }; categoryIds: string[]; ocrWorkers: number; queueCapacity: number; maxAttachments: number; maxImageBytes: number; maxTextFileBytes: number; maxImagePixels: number }
}

export function useSensitiveScanner() {
  const [snapshot, setSnapshot] = useState<SensitiveSnapshot | null>(null)
  useEffect(() => {
    let disposed = false; let socket: WebSocket | null = null; let poll: number | null = null; let reconnect: number | null = null
    async function refresh() { try { const response = await fetch('/api/sensitive-scanner'); if (!response.ok) return false; const data = await response.json() as SensitiveSnapshot; if (!disposed) setSnapshot(data); return true } catch { return false } }
    function startPolling() { if (poll === null) poll = window.setInterval(() => void refresh(), 15_000) }
    function connect() { const protocol = window.location.protocol === 'https:' ? 'wss:' : 'ws:'; socket = new WebSocket(`${protocol}//${window.location.host}/api/realtime`); socket.addEventListener('open', () => { socket?.send(JSON.stringify({ action: 'subscribe', topics: ['sensitive-scanner'] })); void refresh().then((ok) => { if (ok && poll !== null) { window.clearInterval(poll); poll = null } }) }); socket.addEventListener('message', (event) => { try { const message = JSON.parse(String(event.data)) as { topic?: string }; if (message.topic === 'sensitive-scanner') void refresh() } catch { /* Ignore unrelated realtime events. */ } }); socket.addEventListener('close', () => { if (!disposed) { startPolling(); reconnect = window.setTimeout(connect, 2_000) } }); socket.addEventListener('error', () => socket?.close()) }
    void refresh(); connect(); return () => { disposed = true; socket?.close(); if (poll !== null) window.clearInterval(poll); if (reconnect !== null) window.clearTimeout(reconnect) }
  }, [])
  return snapshot
}
