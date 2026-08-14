export type MessageRule = {
  id: string
  name: string
  status: 'Active' | 'Paused'
  pattern: string
  response: string
  cooldown: string
  matches: number
}

export const messageRules: MessageRule[] = [
  { id: 'rule-1', name: 'Installation help', status: 'Active', pattern: '\\b(install|installation)\\b', response: 'Hi ${usermention}, start with the installation guide here: https://coolify.io/docs/get-started/installation', cooldown: '15 min', matches: 42 },
  { id: 'rule-2', name: 'Cloud status', status: 'Active', pattern: '\\b(cloud status|is cloud down)\\b', response: 'You can check the current Coolify Cloud status at https://coolify.io/status.', cooldown: '10 min', matches: 18 },
  { id: 'rule-3', name: 'Community guidelines', status: 'Paused', pattern: '\\b(ping admin|ping developer)\\b', response: 'Please avoid pinging team members for attention. Someone will help when available.', cooldown: '30 min', matches: 7 },
]
