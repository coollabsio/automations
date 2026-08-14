export type VerificationAttempt = {
  id: string
  user: string
  userId: string
  avatarUrl: string
  result: 'Verified' | 'Pending' | 'Failed' | 'Expired'
  joinedAt: string
  completedAt: string
}

export const verificationAttempts: VerificationAttempt[] = [
  { id: 'verify-1', user: 'Mia Chen', userId: '1202853945740103767', avatarUrl: 'https://cdn.discordapp.com/embed/avatars/0.png', result: 'Verified', joinedAt: 'Today at 1:42 PM', completedAt: 'Today at 1:44 PM' },
  { id: 'verify-2', user: 'Alex Rivers', userId: '1384120987614433371', avatarUrl: 'https://cdn.discordapp.com/embed/avatars/1.png', result: 'Pending', joinedAt: 'Today at 1:31 PM', completedAt: '—' },
  { id: 'verify-3', user: 'Noah Kim', userId: '1098273419056126064', avatarUrl: 'https://cdn.discordapp.com/embed/avatars/2.png', result: 'Failed', joinedAt: 'Today at 12:18 PM', completedAt: 'Today at 12:25 PM' },
  { id: 'verify-4', user: 'Sara Holt', userId: '1416087742315255838', avatarUrl: 'https://cdn.discordapp.com/embed/avatars/3.png', result: 'Verified', joinedAt: 'Today at 11:56 AM', completedAt: 'Today at 12:01 PM' },
  { id: 'verify-5', user: 'Owen Park', userId: '992173402825945118', avatarUrl: 'https://cdn.discordapp.com/embed/avatars/4.png', result: 'Verified', joinedAt: 'Yesterday at 8:14 PM', completedAt: 'Yesterday at 8:16 PM' },
  { id: 'verify-6', user: 'Jamie Lee', userId: '1369412075818647593', avatarUrl: 'https://cdn.discordapp.com/embed/avatars/1.png', result: 'Expired', joinedAt: 'Yesterday at 6:22 PM', completedAt: 'Yesterday at 6:52 PM' },
  { id: 'verify-7', user: 'Taylor Reed', userId: '1247385194027606138', avatarUrl: 'https://cdn.discordapp.com/embed/avatars/2.png', result: 'Verified', joinedAt: 'Yesterday at 5:03 PM', completedAt: 'Yesterday at 5:05 PM' },
]

export const verificationHistory = [
  { timestamp: Date.parse('2026-08-08T00:00:00Z'), value: 122 },
  { timestamp: Date.parse('2026-08-09T00:00:00Z'), value: 146 },
  { timestamp: Date.parse('2026-08-10T00:00:00Z'), value: 131 },
  { timestamp: Date.parse('2026-08-11T00:00:00Z'), value: 168 },
  { timestamp: Date.parse('2026-08-12T00:00:00Z'), value: 153 },
  { timestamp: Date.parse('2026-08-13T00:00:00Z'), value: 179 },
  { timestamp: Date.parse('2026-08-14T00:00:00Z'), value: 137 },
]


export const failedVerificationHistory = [
  { timestamp: Date.parse('2026-08-08T00:00:00Z'), value: 5 },
  { timestamp: Date.parse('2026-08-09T00:00:00Z'), value: 8 },
  { timestamp: Date.parse('2026-08-10T00:00:00Z'), value: 4 },
  { timestamp: Date.parse('2026-08-11T00:00:00Z'), value: 11 },
  { timestamp: Date.parse('2026-08-12T00:00:00Z'), value: 7 },
  { timestamp: Date.parse('2026-08-13T00:00:00Z'), value: 6 },
  { timestamp: Date.parse('2026-08-14T00:00:00Z'), value: 8 },
]
