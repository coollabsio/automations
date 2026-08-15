import { useCallback, useEffect, useState } from 'react'

export type DatabaseTable = {
  name: string
  purpose: string
  rows: number
  state: 'Healthy' | 'Empty'
}

export type Migration = {
  version: number
  name: string
  state: 'Applied' | 'Failed'
  appliedAt: string
  durationMilliseconds: number
}

export type DatabaseSnapshot = {
  sqliteVersion: string
  databaseSizeBytes: number
  journalMode: string
  synchronous: number
  foreignKeys: boolean
  schemaVersion: number
  storedRows: number
  openConnections: number
  idleConnections: number
  tables: DatabaseTable[]
  migrations: Migration[]
}

export function useDatabase() {
  const [data, setData] = useState<DatabaseSnapshot | null>(null)
  const [integrity, setIntegrity] = useState<string | null>(null)
  const [checking, setChecking] = useState(false)

  const refresh = useCallback(async () => {
    try {
      const response = await fetch('/api/database')
      if (response.ok) setData(await response.json() as DatabaseSnapshot)
    } catch {
      // A later refresh retries when the local API is temporarily unavailable.
    }
  }, [])

  useEffect(() => { void refresh() }, [refresh])

  const checkIntegrity = async () => {
    setChecking(true)
    try {
      const response = await fetch('/api/database/integrity', { method: 'POST' })
      if (response.ok) {
        const result = await response.json() as { result: string }
        setIntegrity(result.result)
      }
    } finally {
      setChecking(false)
    }
  }

  return { data, integrity, checking, refresh, checkIntegrity }
}
