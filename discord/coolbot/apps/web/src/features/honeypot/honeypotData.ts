export type HoneypotEvent = { id: string; member: string; avatarUrl: string; channel: string; action: 'Softban' | 'Ban'; result: 'Removed' | 'Skipped'; message: 'Deleted' | 'Forwarded'; triggeredAt: string }
export type HoneypotChannel = { id: string; name: string; warningMessage: 'Present' | 'Missing'; triggers: number; lastTrigger: string; state: 'Active' | 'Paused' }

export const honeypotEvents: HoneypotEvent[] = [
  { id: 'hp-1', member: 'free-nitro-4821', avatarUrl: 'https://cdn.discordapp.com/embed/avatars/1.png', channel: 'general-chat', action: 'Softban', result: 'Removed', message: 'Forwarded', triggeredAt: 'Today at 1:52 PM' },
  { id: 'hp-2', member: 'steam_rewards', avatarUrl: 'https://cdn.discordapp.com/embed/avatars/2.png', channel: 'introductions', action: 'Softban', result: 'Removed', message: 'Deleted', triggeredAt: 'Today at 11:18 AM' },
  { id: 'hp-3', member: 'support-helper', avatarUrl: 'https://cdn.discordapp.com/embed/avatars/3.png', channel: 'general-chat', action: 'Softban', result: 'Removed', message: 'Forwarded', triggeredAt: 'Yesterday at 8:44 PM' },
  { id: 'hp-4', member: 'airdrop_claim', avatarUrl: 'https://cdn.discordapp.com/embed/avatars/4.png', channel: 'introductions', action: 'Ban', result: 'Removed', message: 'Deleted', triggeredAt: 'Yesterday at 3:09 PM' },
  { id: 'hp-5', member: 'Moderator Test', avatarUrl: 'https://cdn.discordapp.com/embed/avatars/0.png', channel: 'general-chat', action: 'Softban', result: 'Skipped', message: 'Deleted', triggeredAt: 'Monday at 10:21 AM' },
  { id: 'hp-6', member: 'gift_drop_919', avatarUrl: 'https://cdn.discordapp.com/embed/avatars/1.png', channel: 'introductions', action: 'Softban', result: 'Removed', message: 'Forwarded', triggeredAt: 'Sunday at 6:37 PM' },
]

export const honeypotChannels: HoneypotChannel[] = [
  { id: '1537132140987850822', name: 'general-chat', warningMessage: 'Present', triggers: 31, lastTrigger: 'Today at 1:52 PM', state: 'Active' },
  { id: '1537132296541819031', name: 'introductions', warningMessage: 'Present', triggers: 16, lastTrigger: 'Today at 11:18 AM', state: 'Active' },
]

export const honeypotHistory = [
  { timestamp: Date.parse('2026-08-08T00:00:00Z'), value: 3 },
  { timestamp: Date.parse('2026-08-09T00:00:00Z'), value: 8 },
  { timestamp: Date.parse('2026-08-10T00:00:00Z'), value: 4 },
  { timestamp: Date.parse('2026-08-11T00:00:00Z'), value: 11 },
  { timestamp: Date.parse('2026-08-12T00:00:00Z'), value: 6 },
  { timestamp: Date.parse('2026-08-13T00:00:00Z'), value: 9 },
  { timestamp: Date.parse('2026-08-14T00:00:00Z'), value: 6 },
]
