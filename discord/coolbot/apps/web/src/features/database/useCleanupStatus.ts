import { useCallback, useEffect, useState } from 'react'

export type CleanupPolicy = {
  dataset: string
  purpose: string
  retention: string
  eligibleRows: number
  lastCleanupAt: number | null
  state: 'Enabled' | 'Paused'
}

export type CleanupStatus = {
  status: 'scheduled' | 'running' | 'completed' | 'failed'
  intervalHours: number
  lastStartedAt: number | null
  lastCompletedAt: number | null
  nextRunAt: number
  rowsRemoved: number
  error: string | null
  policies: CleanupPolicy[]
}

export function useCleanupStatus() {
  const [status, setStatus] = useState<CleanupStatus | null>(null)
  const [running, setRunning] = useState(false)

  const load = useCallback(async () => {
    try {
      const response = await fetch('/api/database/cleanup')
      if (response.ok) setStatus(await response.json() as CleanupStatus)
    } catch {
      // The next poll retries when the local API is temporarily unavailable.
    }
  }, [])

  useEffect(() => {
    void load()
    const interval = window.setInterval(() => void load(), 30_000)
    return () => window.clearInterval(interval)
  }, [load])

  const run = async () => {
    setRunning(true)
    try {
      const response = await fetch('/api/database/cleanup', { method: 'POST' })
      if (response.ok) setStatus(await response.json() as CleanupStatus)
    } finally {
      setRunning(false)
    }
  }

  return { status, running, run }
}
