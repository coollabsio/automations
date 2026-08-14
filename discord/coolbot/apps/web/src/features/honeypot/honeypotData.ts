export type HoneypotEvent = {
  id: string
  member: string
  avatarUrl: string
  userId: string
  action: 'Kick' | 'Ban' | 'Skipped'
  dm: 'Sent' | 'Not sent'
  trigger: 'Text message' | 'Attachment' | 'Link' | 'Slash command'
  triggeredAt: string
}

export const honeypotEvents: HoneypotEvent[] = [
  { id: 'hp-1', userId: '1202853945740103767', member: 'free-nitro-4821', avatarUrl: 'https://cdn.discordapp.com/embed/avatars/1.png', action: 'Kick', dm: 'Sent', trigger: 'Link', triggeredAt: 'Today at 1:52 PM' },
  { id: 'hp-2', userId: '1384120987614433371', member: 'steam_rewards', avatarUrl: 'https://cdn.discordapp.com/embed/avatars/2.png', action: 'Kick', dm: 'Not sent', trigger: 'Text message', triggeredAt: 'Today at 11:18 AM' },
  { id: 'hp-3', userId: '1098273419056126064', member: 'support-helper', avatarUrl: 'https://cdn.discordapp.com/embed/avatars/3.png', action: 'Kick', dm: 'Sent', trigger: 'Attachment', triggeredAt: 'Yesterday at 8:44 PM' },
  { id: 'hp-4', userId: '1416087742315255838', member: 'airdrop_claim', avatarUrl: 'https://cdn.discordapp.com/embed/avatars/4.png', action: 'Ban', dm: 'Sent', trigger: 'Link', triggeredAt: 'Yesterday at 3:09 PM' },
  { id: 'hp-5', userId: '992173402825945118', member: 'Moderator Test', avatarUrl: 'https://cdn.discordapp.com/embed/avatars/0.png', action: 'Skipped', dm: 'Not sent', trigger: 'Slash command', triggeredAt: 'Monday at 10:21 AM' },
  { id: 'hp-6', userId: '1369412075818647593', member: 'gift_drop_919', avatarUrl: 'https://cdn.discordapp.com/embed/avatars/1.png', action: 'Kick', dm: 'Sent', trigger: 'Text message', triggeredAt: 'Sunday at 6:37 PM' },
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
