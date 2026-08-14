export type Contributor = { id: string; github: string; discord: string; avatarUrl: string; repositories: number; role: 'Granted' | 'Not claimed'; claimedAt: string }
export type ContributorRepository = { name: string; contributors: number; lastSync: string; state: 'Synced' | 'Failed' }

export const contributors: Contributor[] = [
  { id: 'contributor-1', github: 'miachen-dev', discord: 'Mia Chen', avatarUrl: 'https://cdn.discordapp.com/embed/avatars/0.png', repositories: 2, role: 'Granted', claimedAt: 'Today at 12:44 PM' },
  { id: 'contributor-2', github: 'alexrivers', discord: 'Alex Rivers', avatarUrl: 'https://cdn.discordapp.com/embed/avatars/1.png', repositories: 1, role: 'Granted', claimedAt: 'Yesterday at 5:18 PM' },
  { id: 'contributor-3', github: 'noahk-dev', discord: 'Not claimed', avatarUrl: 'https://cdn.discordapp.com/embed/avatars/2.png', repositories: 3, role: 'Not claimed', claimedAt: '—' },
  { id: 'contributor-4', github: 'saraholt', discord: 'Sara Holt', avatarUrl: 'https://cdn.discordapp.com/embed/avatars/3.png', repositories: 1, role: 'Granted', claimedAt: 'Monday at 9:31 AM' },
  { id: 'contributor-5', github: 'owenpark', discord: 'Not claimed', avatarUrl: 'https://cdn.discordapp.com/embed/avatars/4.png', repositories: 1, role: 'Not claimed', claimedAt: '—' },
  { id: 'contributor-6', github: 'jamie-lee', discord: 'Jamie Lee', avatarUrl: 'https://cdn.discordapp.com/embed/avatars/1.png', repositories: 2, role: 'Granted', claimedAt: 'Sunday at 3:07 PM' },
]

export const contributorRepositories: ContributorRepository[] = [
  { name: 'coollabsio/coolify', contributors: 642, lastSync: 'Today at 8:00 AM', state: 'Synced' },
  { name: 'coollabsio/coolify-docs', contributors: 184, lastSync: 'Today at 8:01 AM', state: 'Synced' },
  { name: 'coollabsio/coolify-cli', contributors: 37, lastSync: 'Today at 8:01 AM', state: 'Synced' },
  { name: 'coollabsio/coolify-examples', contributors: 91, lastSync: 'Today at 8:02 AM', state: 'Synced' },
  { name: 'coollabsio/coolify.io', contributors: 28, lastSync: 'Today at 8:02 AM', state: 'Synced' },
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
