export type ModerationRule = {
  id: string
  name: string
  status: 'Active' | 'Paused'
  pattern: string
  reason: string
  matches: number
}

export const moderationRules: ModerationRule[] = [
  { id: 'mod-1', name: 'Credential and token spam', status: 'Active', pattern: '\\b(sk-[a-zA-Z0-9]{20,}|ghp_[a-zA-Z0-9]{20,})\\b', reason: 'Potential credential exposure or credential spam', matches: 12 },
  { id: 'mod-2', name: 'Mass mention abuse', status: 'Active', pattern: '(@everyone|@here).{0,80}(@everyone|@here)', reason: 'Repeated mass mentions are not allowed', matches: 4 },
  { id: 'mod-3', name: 'Suspicious promotion links', status: 'Paused', pattern: '\\b(free nitro|steam gift|claim reward)\\b', reason: 'Suspicious unsolicited promotion', matches: 27 },
]
