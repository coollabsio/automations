export type Contributor = {
  id: string
  discord: string
  discordId: string
  avatarUrl: string
  github: string | null
  repositories: number | null
  grantedBy: 'GitHub verification' | 'Manual'
  grantedAt: string
}

export type ContributorRepository = { name: string; contributors: number; lastSync: string; state: 'Synced' | 'Failed' }

export const contributors: Contributor[] = [
  { id: 'contributor-1', discord: 'Mia Chen', discordId: '1202853945740103767', avatarUrl: 'https://cdn.discordapp.com/embed/avatars/0.png', github: 'miachen-dev', repositories: 2, grantedBy: 'GitHub verification', grantedAt: 'Today at 12:44 PM' },
  { id: 'contributor-2', discord: 'Alex Rivers', discordId: '1384120987614433371', avatarUrl: 'https://cdn.discordapp.com/embed/avatars/1.png', github: 'alexrivers', repositories: 1, grantedBy: 'GitHub verification', grantedAt: 'Yesterday at 5:18 PM' },
  { id: 'contributor-3', discord: 'Noah Kim', discordId: '1098273419056126064', avatarUrl: 'https://cdn.discordapp.com/embed/avatars/2.png', github: null, repositories: null, grantedBy: 'Manual', grantedAt: 'Yesterday at 1:26 PM' },
  { id: 'contributor-4', discord: 'Sara Holt', discordId: '1416087742315255838', avatarUrl: 'https://cdn.discordapp.com/embed/avatars/3.png', github: 'saraholt', repositories: 1, grantedBy: 'GitHub verification', grantedAt: 'Monday at 9:31 AM' },
  { id: 'contributor-5', discord: 'Owen Park', discordId: '992173402825945118', avatarUrl: 'https://cdn.discordapp.com/embed/avatars/4.png', github: null, repositories: null, grantedBy: 'Manual', grantedAt: 'Monday at 8:12 AM' },
  { id: 'contributor-6', discord: 'Jamie Lee', discordId: '1369412075818647593', avatarUrl: 'https://cdn.discordapp.com/embed/avatars/1.png', github: 'jamie-lee', repositories: 2, grantedBy: 'GitHub verification', grantedAt: 'Sunday at 3:07 PM' },
]

export const contributorRepositories: ContributorRepository[] = [
  { name: 'coollabsio/coolify', contributors: 31_482, lastSync: 'Today at 8:00 AM', state: 'Synced' },
  { name: 'coollabsio/coolify-docs', contributors: 5_841, lastSync: 'Today at 8:01 AM', state: 'Synced' },
  { name: 'coollabsio/coolify-cli', contributors: 1_326, lastSync: 'Today at 8:01 AM', state: 'Synced' },
  { name: 'coollabsio/coolify-examples', contributors: 2_914, lastSync: 'Today at 8:02 AM', state: 'Synced' },
  { name: 'coollabsio/coolify.io', contributors: 1_087, lastSync: 'Today at 8:02 AM', state: 'Synced' },
]

export const contributorClaims = [
  { timestamp: Date.parse('2026-08-08T00:00:00Z'), value: 4 },
  { timestamp: Date.parse('2026-08-09T00:00:00Z'), value: 7 },
  { timestamp: Date.parse('2026-08-10T00:00:00Z'), value: 5 },
  { timestamp: Date.parse('2026-08-11T00:00:00Z'), value: 9 },
  { timestamp: Date.parse('2026-08-12T00:00:00Z'), value: 6 },
  { timestamp: Date.parse('2026-08-13T00:00:00Z'), value: 8 },
  { timestamp: Date.parse('2026-08-14T00:00:00Z'), value: 5 },
]
