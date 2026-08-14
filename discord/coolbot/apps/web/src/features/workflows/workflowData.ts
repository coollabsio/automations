export type WorkflowPageId = 'scheduled' | 'incomplete' | 'recovery' | 'suggestions' | 'private-details'

export type WorkflowItem = {
  id: string
  title: string
  owner: string
  avatarUrl: string
  product: string
  productColor: string
  state: string
  stateTone: 'open' | 'review' | 'solved'
  timing: string
  timingDetail?: string
  url: string
}

type WorkflowPage = {
  id: WorkflowPageId
  path: string
  tab: string
  title: string
  description: string
  timingHeading: string
  countLabel: string
  items: WorkflowItem[]
}

const mia = { owner: 'Mia Chen', avatarUrl: 'https://cdn.discordapp.com/embed/avatars/0.png' }
const alex = { owner: 'Alex Rivers', avatarUrl: 'https://cdn.discordapp.com/embed/avatars/1.png' }
const noah = { owner: 'Noah Kim', avatarUrl: 'https://cdn.discordapp.com/embed/avatars/2.png' }
const sara = { owner: 'Sara Holt', avatarUrl: 'https://cdn.discordapp.com/embed/avatars/3.png' }
const owen = { owner: 'Owen Park', avatarUrl: 'https://cdn.discordapp.com/embed/avatars/4.png' }
const coolify = { product: 'Coolify', productColor: '#6b16ed' }
const jean = { product: 'Jean', productColor: '#f97316' }
const shoutrrr = { product: 'Shoutrrr', productColor: '#38bdf8' }

export const workflowPages: WorkflowPage[] = [
  { id: 'scheduled', path: '/workflows', tab: 'Scheduled closures', title: 'Scheduled closures', description: 'Posts waiting for the automatic close and lock workflow', timingHeading: 'Closes', countLabel: 'scheduled', items: [
    { id: 'scheduled-1', title: 'Deployment is stuck after updating the Docker image', ...mia, ...coolify, state: 'Scheduled', stateTone: 'open', timing: 'Today at 6:42 PM', timingDetail: '42 minutes remaining', url: '#' },
    { id: 'scheduled-2', title: 'Custom domain returns a certificate mismatch', ...owen, ...coolify, state: 'Scheduled', stateTone: 'open', timing: 'Today at 7:06 PM', timingDetail: '1 hour remaining', url: '#' },
    { id: 'scheduled-3', title: 'Repository permissions are not refreshed automatically', ...sara, ...jean, state: 'Scheduled', stateTone: 'open', timing: 'Today at 7:31 PM', timingDetail: '1 hour 25 minutes remaining', url: '#' },
  ] },
  { id: 'incomplete', path: '/workflows/incomplete-posts', tab: 'Incomplete posts', title: 'Incomplete posts', description: 'Posts waiting for their owners to provide the required information', timingHeading: 'Deadline', countLabel: 'incomplete', items: [
    { id: 'incomplete-1', title: 'Application cannot connect to an external database', ...noah, ...coolify, state: 'Waiting for update', stateTone: 'open', timing: 'Today at 8:15 PM', timingDetail: '2 hours remaining', url: '#' },
    { id: 'incomplete-2', title: 'Webhook request returns an unexpected response', ...alex, ...shoutrrr, state: 'Reminder sent', stateTone: 'review', timing: 'Tomorrow at 9:30 AM', timingDetail: '15 hours remaining', url: '#' },
  ] },
  { id: 'recovery', path: '/workflows/recovery', tab: 'Recovery', title: 'Post recovery', description: 'Recently closed posts being monitored for continued activity', timingHeading: 'Monitoring', countLabel: 'monitored', items: [
    { id: 'recovery-1', title: 'Deployment fails when using a private registry', ...mia, ...coolify, state: 'Monitoring', stateTone: 'solved', timing: 'Until tomorrow at 10:20 AM', timingDetail: '16 hours remaining', url: '#' },
    { id: 'recovery-2', title: 'Notifications arrive several minutes after deployment', ...alex, ...shoutrrr, state: 'Recovered', stateTone: 'review', timing: 'Recovered today at 3:18 PM', url: '#' },
  ] },
  { id: 'suggestions', path: '/workflows/solved-suggestions', tab: 'Solved suggestions', title: 'Solved suggestions', description: 'Suggestion eligibility and cooldowns for active support posts', timingHeading: 'Next suggestion', countLabel: 'tracked', items: [
    { id: 'suggestion-1', title: 'How can I restore a database backup to a new server?', ...noah, ...coolify, state: 'Eligible', stateTone: 'solved', timing: 'Available now', url: '#' },
    { id: 'suggestion-2', title: 'Jean does not discover repositories from my organization', ...sara, ...jean, state: 'Cooldown', stateTone: 'open', timing: 'Today at 6:55 PM', timingDetail: '15 minutes remaining', url: '#' },
  ] },
  { id: 'private-details', path: '/workflows/private-details', tab: 'Private details', title: 'Private details', description: 'Private information requests sent to support-post owners', timingHeading: 'Requested', countLabel: 'requests', items: [
    { id: 'private-1', title: 'Cloud deployment cannot access a private repository', ...owen, ...coolify, state: 'Awaiting submission', stateTone: 'open', timing: 'Today at 4:05 PM', url: '#' },
    { id: 'private-2', title: 'Environment variables are missing after a redeploy', ...mia, ...coolify, state: 'Submitted', stateTone: 'solved', timing: 'Today at 2:42 PM', url: '#' },
  ] },
]
