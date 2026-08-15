import { useEffect, useState } from 'react'

export type DiscordIntent = {
  name: string
  description: string
  privileged: boolean
  required: boolean
  access: 'Available' | 'Unverified'
}

type IntentStatus = {
  verified: boolean
  summary: string
  intents: DiscordIntent[]
}

export function useDiscordIntents() {
  const [status, setStatus] = useState<IntentStatus | null>(null)

  useEffect(() => {
    let active = true
    const load = async () => {
      try {
        const response = await fetch('/api/discord/intents')
        if (response.ok && active) setStatus(await response.json() as IntentStatus)
      } catch {
        // The page retries when it is opened again if the local API is unavailable.
      }
    }
    void load()
    return () => { active = false }
  }, [])

  return status
}
