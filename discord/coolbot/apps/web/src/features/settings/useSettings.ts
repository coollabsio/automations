import { useEffect, useState } from 'react'

export type SettingsSnapshot = {
  general: {
    environment: string
    presenceStatus: string
    activity: string
    presenceReconcileMinutes: number
    commandSynchronization: boolean
    databasePath: string
    foreignKeys: boolean
    busyTimeoutSeconds: number
    synchronousMode: string
  }
  discord: {
    guildId: string
    authorizedRoleId: string
    privateDetailsChannelId: string
  }
  products: Array<{
    name: string
    forums: Array<{ name: string; channelId: string }>
    developerReview: boolean
    developerReviewUserTypes: string[]
    documentation: boolean
    documentationIndex: string | null
    documentationSyncMinutes: number | null
  }>
  integrations: {
    pagingEnabled: boolean
    pagingBaseUrl: string
    pagingDuplicateCooldownMinutes: number
    pagingResponseTimeoutHours: number
    documentationIndexes: number
    loggingDestinations: Array<{ name: string; channelId: string }>
    sqliteConnected: boolean
  }
}

export function useSettings() {
  const [settings, setSettings] = useState<SettingsSnapshot | null>(null)
  useEffect(() => {
    let active = true
    const load = async () => {
      try {
        const response = await fetch('/api/settings')
        if (response.ok && active) setSettings(await response.json() as SettingsSnapshot)
      } catch {
        // A fresh page visit retries when the local API is temporarily unavailable.
      }
    }
    void load()
    return () => { active = false }
  }, [])
  return settings
}
