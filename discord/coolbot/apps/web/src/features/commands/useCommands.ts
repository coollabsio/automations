import { useEffect, useState } from 'react'

export type BotCommand = {
  name: string
  description: string
  access: 'Everyone' | 'Moderators'
  scope: string
  uses: number
  successRate: number | null
  averageLatencyMs: number | null
  lastUsedAt: number | null
  status: 'Enabled' | 'Not registered'
}

export function useCommands() {
  const [commands, setCommands] = useState<BotCommand[]>([])
  useEffect(() => {
    let active = true
    const load = async () => {
      try {
        const response = await fetch('/api/commands')
        if (response.ok && active) setCommands(await response.json() as BotCommand[])
      } catch {
        // A fresh page visit retries if Discord or the local API is unavailable.
      }
    }
    void load()
    return () => { active = false }
  }, [])
  return commands
}
