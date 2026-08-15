import { useEffect, useState } from 'react'
import type { PostSort } from './PostsToolbar'

const POLL_INTERVAL_MS = 15_000
const MAX_RECONNECT_MS = 30_000
const postDetailCache = new Map<string, PostDetail>()
const postDetailRequests = new Map<string, Promise<PostDetail | null>>()

export type SupportPostRecord = {
  id: string
  title: string
  owner: string
  avatarUrl: string | null
  product: string
  forum: string
  status: string
  messageCount: number
  createdAt: number
  updatedAt: number
  archived: boolean
  locked: boolean
  discordUrl: string
}

export type PostList = {
  items: SupportPostRecord[]
  products: string[]
  page: number
  pageSize: number
  total: number
}

export type PostDetail = {
  post: SupportPostRecord
  scheduledCloseAt: number | null
  incompleteCloseAt: number | null
  recoveryCloseAt: number | null
  recoveryReason: string | null
  solvedSuggestedAt: number | null
  privateDetailsPending: boolean
  developerReviewPending: boolean
  developerReviewTypes: { key: string; label: string }[]
  timeline: { kind: string; description: string; occurredAt: number }[]
}

export async function runPostAction(id: string, action: string, userType?: string, userId?: string) {
  const response = await fetch(`/api/posts/${id}/actions`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ action, userType, userId }),
  })
  if (!response.ok) throw new Error(await response.text() || `Action failed with ${response.status}`)
  return response.json() as Promise<{ message: string }>
}

export async function loadDeveloperReviewUsers(id: string) {
  const response = await fetch(`/api/posts/${id}/developer-review-users`)
  if (!response.ok) throw new Error(await response.text() || `Users request failed with ${response.status}`)
  return response.json() as Promise<{ id: string; name: string; avatarUrl: string }[]>
}

export function preloadPostDetail(id: string) {
  const cached = postDetailCache.get(id)
  if (cached) return Promise.resolve(cached)
  const pending = postDetailRequests.get(id)
  if (pending) return pending
  const request = fetch(`/api/posts/${id}`)
    .then(async (response) => {
      if (!response.ok) return null
      const detail = await response.json() as PostDetail
      postDetailCache.set(id, detail)
      return detail
    })
    .catch(() => null)
    .finally(() => postDetailRequests.delete(id))
  postDetailRequests.set(id, request)
  return request
}

export function usePosts(parameters: { query: string; product: string; status: string; sort: PostSort; page: number; pageSize: number }) {
  const [posts, setPosts] = useState<PostList | null>(null)

  useEffect(() => {
    let disposed = false
    let socket: WebSocket | null = null
    let pollTimer: number | null = null
    let reconnectTimer: number | null = null
    let refreshTimer: number | null = null
    let reconnectAttempt = 0

    async function refresh() {
      try {
        const query = new URLSearchParams({ query: parameters.query, product: parameters.product, status: parameters.status, sort: parameters.sort, page: String(parameters.page), page_size: String(parameters.pageSize) })
        const response = await fetch(`/api/posts?${query}`)
        if (!response.ok) throw new Error(`Posts request failed with ${response.status}`)
        const next = await response.json() as PostList
        if (!disposed) setPosts(next)
        return true
      } catch {
        return false
      }
    }

    function stopPolling() {
      if (pollTimer !== null) window.clearInterval(pollTimer)
      pollTimer = null
    }
    function startPolling() {
      if (pollTimer !== null) return
      pollTimer = window.setInterval(() => void refresh(), POLL_INTERVAL_MS)
    }
    function scheduleRefresh(delay = 250) {
      if (refreshTimer !== null) window.clearTimeout(refreshTimer)
      refreshTimer = window.setTimeout(() => { refreshTimer = null; void refresh() }, delay)
    }
    function connect() {
      const protocol = window.location.protocol === 'https:' ? 'wss:' : 'ws:'
      socket = new WebSocket(`${protocol}//${window.location.host}/api/realtime`)
      socket.addEventListener('open', () => {
        reconnectAttempt = 0
        socket?.send(JSON.stringify({ action: 'subscribe', topics: ['posts'] }))
        void refresh().then((succeeded) => { if (succeeded && !disposed) stopPolling() })
      })
      socket.addEventListener('message', (event) => {
        try {
          const message = JSON.parse(String(event.data)) as { topic?: string; type?: string }
          if (message.topic === 'posts' && message.type === 'posts.updated') scheduleRefresh()
        } catch {
          // Ignore messages from newer protocol versions that this client does not understand.
        }
      })
      socket.addEventListener('close', () => {
        if (disposed) return
        startPolling()
        const delay = Math.min(1_000 * 2 ** reconnectAttempt, MAX_RECONNECT_MS)
        reconnectAttempt += 1
        reconnectTimer = window.setTimeout(connect, delay + Math.random() * 500)
      })
      socket.addEventListener('error', () => socket?.close())
    }

    scheduleRefresh()
    reconnectTimer = window.setTimeout(connect, 0)
    return () => {
      disposed = true
      socket?.close()
      stopPolling()
      if (reconnectTimer !== null) window.clearTimeout(reconnectTimer)
      if (refreshTimer !== null) window.clearTimeout(refreshTimer)
    }
  }, [parameters.page, parameters.pageSize, parameters.product, parameters.query, parameters.sort, parameters.status])

  return posts
}

export function usePostDetail(id: string) {
  const [detail, setDetail] = useState<PostDetail | null>(() => postDetailCache.get(id) ?? null)
  useEffect(() => {
    let disposed = false
    let socket: WebSocket | null = null
    let pollTimer: number | null = null
    let reconnectTimer: number | null = null
    async function refresh() {
      try {
        const response = await fetch(`/api/posts/${id}`)
        if (!response.ok) return false
        const next = await response.json() as PostDetail
        postDetailCache.set(id, next)
        if (!disposed) setDetail(next)
        return true
      } catch { return false }
    }
    function startPolling() {
      if (pollTimer !== null) return
      pollTimer = window.setInterval(() => void refresh(), POLL_INTERVAL_MS)
    }
    function connect() {
      const protocol = window.location.protocol === 'https:' ? 'wss:' : 'ws:'
      socket = new WebSocket(`${protocol}//${window.location.host}/api/realtime`)
      socket.addEventListener('open', () => {
        socket?.send(JSON.stringify({ action: 'subscribe', topics: ['posts'] }))
        void refresh().then((ok) => { if (ok && pollTimer !== null) { window.clearInterval(pollTimer); pollTimer = null } })
      })
      socket.addEventListener('message', (event) => {
        try {
          const message = JSON.parse(String(event.data)) as { topic?: string; type?: string }
          if (message.topic === 'posts' && message.type === 'posts.updated') void refresh()
        } catch { /* Ignore unknown protocol messages. */ }
      })
      socket.addEventListener('close', () => { if (!disposed) { startPolling(); reconnectTimer = window.setTimeout(connect, 2_000) } })
      socket.addEventListener('error', () => socket?.close())
    }
    void refresh()
    connect()
    return () => {
      disposed = true
      socket?.close()
      if (pollTimer !== null) window.clearInterval(pollTimer)
      if (reconnectTimer !== null) window.clearTimeout(reconnectTimer)
    }
  }, [id])
  return detail
}
