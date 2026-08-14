export type PostStatus = 'Open' | 'Solved' | 'Developer review'

export type SupportPost = {
  id: string
  title: string
  owner: string
  avatarUrl: string
  product: string
  productColor: string
  status: PostStatus
  updatedAt: string
  url: string
}

export const posts: SupportPost[] = [
  { id: '1536742988265107456', title: 'Deployment is stuck after updating the Docker image', owner: 'Mia Chen', avatarUrl: 'https://cdn.discordapp.com/embed/avatars/0.png', product: 'Coolify', productColor: '#6b16ed', status: 'Open', updatedAt: '2 min ago', url: '#' },
  { id: '1536741021181095937', title: 'Webhook notifications are missing deployment details', owner: 'Alex Rivers', avatarUrl: 'https://cdn.discordapp.com/embed/avatars/1.png', product: 'Shoutrrr', productColor: '#38bdf8', status: 'Developer review', updatedAt: '18 min ago', url: '#' },
  { id: '1536729978448908298', title: 'How can I restore a database backup to a new server?', owner: 'Noah Kim', avatarUrl: 'https://cdn.discordapp.com/embed/avatars/2.png', product: 'Coolify', productColor: '#6b16ed', status: 'Solved', updatedAt: '1 hour ago', url: '#' },
  { id: '1536718835708369018', title: 'Jean does not discover repositories from my organization', owner: 'Sara Holt', avatarUrl: 'https://cdn.discordapp.com/embed/avatars/3.png', product: 'Jean', productColor: '#f97316', status: 'Open', updatedAt: '3 hours ago', url: '#' },
  { id: '1536701198846824512', title: 'Custom domain returns a certificate mismatch', owner: 'Owen Park', avatarUrl: 'https://cdn.discordapp.com/embed/avatars/4.png', product: 'Coolify', productColor: '#6b16ed', status: 'Solved', updatedAt: 'Yesterday', url: '#' },
]
