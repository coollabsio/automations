import { useEffect, useState } from 'react'

type CleanupStatus = {
  task: string
  status: 'running' | 'completed' | 'failed'
  lastStartedAt: number | null
  lastCompletedAt: number | null
  nextRunAt: number
  rowsRemoved: number
  error: string | null
}

export function useCleanupStatus() {
  const [status, setStatus] = useState<CleanupStatus | null>(null)

  useEffect(() => {
    let active = true
    const load = async () => {
      try {
        const response = await fetch('/api/database/cleanup')
        if (response.ok && active) setStatus(await response.json() as CleanupStatus)
      } catch {
        // The next poll retries when the local API is temporarily unavailable.
      }
    }
    void load()
    const interval = window.setInterval(() => void load(), 30_000)
    return () => { active = false; window.clearInterval(interval) }
  }, [])

  return status
}
