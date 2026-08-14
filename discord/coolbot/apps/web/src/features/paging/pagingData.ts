export type PageStatus = 'Pending' | 'Acknowledged' | 'Expired' | 'Failed'

export type PageRecord = {
  id: string
  title: string
  requester: string
  avatarUrl: string
  priority: string
  status: PageStatus
  sentAt: string
  acknowledgement: string
  url: string
}

export const pages: PageRecord[] = [
  { id: 'PG-7F2A', title: 'Production deployments are failing across multiple servers', requester: 'Mia Chen', avatarUrl: 'https://cdn.discordapp.com/embed/avatars/0.png', priority: 'Urgent', status: 'Pending', sentAt: 'Today at 5:42 PM', acknowledgement: 'Waiting for acknowledgement', url: '#' },
  { id: 'PG-6C91', title: 'Coolify Cloud API is returning elevated error rates', requester: 'Alex Rivers', avatarUrl: 'https://cdn.discordapp.com/embed/avatars/1.png', priority: 'High', status: 'Acknowledged', sentAt: 'Today at 3:18 PM', acknowledgement: 'Shadow · 4 minutes', url: '#' },
  { id: 'PG-4B08', title: 'Community support requires an infrastructure review', requester: 'Sara Holt', avatarUrl: 'https://cdn.discordapp.com/embed/avatars/3.png', priority: 'Default', status: 'Acknowledged', sentAt: 'Yesterday at 8:06 PM', acknowledgement: 'Andras · 11 minutes', url: '#' },
  { id: 'PG-29DE', title: 'Deployment notifications are delayed', requester: 'Noah Kim', avatarUrl: 'https://cdn.discordapp.com/embed/avatars/2.png', priority: 'Default', status: 'Expired', sentAt: 'Yesterday at 1:30 PM', acknowledgement: 'No acknowledgement', url: '#' },
  { id: 'PG-18A4', title: 'Ntfy delivery test failed', requester: 'Owen Park', avatarUrl: 'https://cdn.discordapp.com/embed/avatars/4.png', priority: 'High', status: 'Failed', sentAt: 'Aug 12 at 9:14 AM', acknowledgement: 'Delivery rejected', url: '#' },
]
