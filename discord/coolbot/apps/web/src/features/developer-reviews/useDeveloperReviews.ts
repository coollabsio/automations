import { useEffect, useState } from 'react'

export type DeveloperReview = {
  id: string
  title: string
  owner: string
  avatarUrl: string | null
  product: string
  userType: string
  status: 'waiting' | 'alerted' | 'resolved'
  requestedAt: number
  updatedAt: number
  discordUrl: string
}

type ReviewList = { items: DeveloperReview[]; page: number; pageSize: number; total: number }

export function useDeveloperReviews(parameters: { query: string; status: string; sort: string; page: number; pageSize: number }) {
  const [reviews, setReviews] = useState<ReviewList | null>(null)
  useEffect(() => {
    let disposed = false
    let socket: WebSocket | null = null
    let pollTimer: number | null = null
    let reconnectTimer: number | null = null
    async function refresh() {
      try {
        const query = new URLSearchParams({ query: parameters.query, status: parameters.status, sort: parameters.sort, page: String(parameters.page), page_size: String(parameters.pageSize) })
        const response = await fetch(`/api/developer-reviews?${query}`)
        if (!response.ok) return false
        const next = await response.json() as ReviewList
        if (!disposed) setReviews(next)
        return true
      } catch { return false }
    }
    function startPolling() {
      if (pollTimer !== null) return
      pollTimer = window.setInterval(() => void refresh(), 15_000)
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
        } catch { /* Ignore unknown realtime messages. */ }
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
  }, [parameters.page, parameters.pageSize, parameters.query, parameters.sort, parameters.status])
  return reviews
}
