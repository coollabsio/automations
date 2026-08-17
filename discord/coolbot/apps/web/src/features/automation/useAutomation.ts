import { useCallback, useEffect, useState } from 'react'

export type MessageRule = { id: string; name: string; pattern: string; response: string; cooldownMinutes: number; enabled: boolean; matches: number }
export type ModerationRule = { id: string; name: string; pattern: string; reason: string; enabled: boolean; matches: number }
export type MessageActivity = { id: string; rule: string; userId: string; member: string; avatarUrl: string | null; channelId: string; channel: string; result: string; createdAt: number }
export type ModerationActivity = { id: string; rule: string; userId: string; member: string; avatarUrl: string | null; channelId: string; channel: string; action: string; reason: string; success: boolean; error: string | null; createdAt: number }
export type MessagesSnapshot = { enabled: boolean; rules: MessageRule[]; activity: MessageActivity[] }
export type ModerationSnapshot = { enabled: boolean; timeoutHours: number; cleanupMinutes: number; reportChannelId: string | null; reportRoleId: string | null; rules: ModerationRule[]; activity: ModerationActivity[] }

export function useAutomation<T>(topic: 'messages' | 'moderation') {
  const [data, setData] = useState<T | null>(null)
  const refresh = useCallback(async () => { try { const response = await fetch(`/api/${topic}`); if (!response.ok) return false; setData(await response.json() as T); return true } catch { return false } }, [topic])
  useEffect(() => {
    let disposed = false; let socket: WebSocket | null = null; let poll: number | null = null; let reconnect: number | null = null
    const update = async () => { if (!disposed) await refresh() }
    function startPolling() { if (poll === null) poll = window.setInterval(() => void update(), 15_000) }
    function connect() { const protocol = window.location.protocol === 'https:' ? 'wss:' : 'ws:'; socket = new WebSocket(`${protocol}//${window.location.host}/api/realtime`); socket.addEventListener('open', () => { socket?.send(JSON.stringify({ action: 'subscribe', topics: [topic] })); void refresh().then((ok) => { if (ok && poll !== null) { window.clearInterval(poll); poll = null } }) }); socket.addEventListener('message', (event) => { try { const message = JSON.parse(String(event.data)) as { topic?: string }; if (message.topic === topic) void update() } catch { /* Ignore unknown realtime messages. */ } }); socket.addEventListener('close', () => { if (!disposed) { startPolling(); reconnect = window.setTimeout(connect, 2_000) } }); socket.addEventListener('error', () => socket?.close()) }
    void refresh(); connect(); return () => { disposed = true; socket?.close(); if (poll !== null) window.clearInterval(poll); if (reconnect !== null) window.clearTimeout(reconnect) }
  }, [refresh, topic])
  return { data, refresh }
}

export async function saveAutomationRule(topic: 'messages' | 'moderation', id: string | null, payload: object) { const response = await fetch(`/api/${topic}/rules${id ? `/${id}` : ''}`, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(payload) }); if (!response.ok) throw new Error(await response.text() || 'Rule could not be saved.') }
export async function deleteAutomationRule(topic: 'messages' | 'moderation', id: string) { const response = await fetch(`/api/${topic}/rules/${id}`, { method: 'DELETE' }); if (!response.ok) throw new Error(await response.text() || 'Rule could not be deleted.') }
