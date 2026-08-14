export const attentionItems = [
  { title: 'Webhook notifications are missing deployment details', detail: 'A developer needs to review missing fields in the deployment webhook payload.', owner: 'Alex Rivers', avatarUrl: 'https://cdn.discordapp.com/embed/avatars/1.png', product: 'Shoutrrr', reason: 'Developer review', tone: 'review', waiting: '18 min', path: '/developer-reviews' },
  { title: 'Application cannot connect to an external database', detail: 'The author has not provided the database type, network configuration, or connection logs.', owner: 'Noah Kim', avatarUrl: 'https://cdn.discordapp.com/embed/avatars/2.png', product: 'Coolify', reason: 'Incomplete', tone: 'open', waiting: '2 hours', path: '/workflows/incomplete-posts' },
  { title: 'Deployment is stuck after updating the Docker image', detail: 'This solved post will be locked and archived automatically in 42 minutes.', owner: 'Mia Chen', avatarUrl: 'https://cdn.discordapp.com/embed/avatars/0.png', product: 'Coolify', reason: 'Closes soon', tone: 'open', waiting: '42 min', path: '/workflows' },
  { title: 'Repository permissions are not refreshed automatically', detail: 'A developer needs to investigate repository permission refresh behavior.', owner: 'Sara Holt', avatarUrl: 'https://cdn.discordapp.com/embed/avatars/3.png', product: 'Jean', reason: 'Developer review', tone: 'review', waiting: '3 hours', path: '/developer-reviews' },
]

export const recentActivity = [
  { event: 'Support post created from a Discord conversation', product: 'Coolify', status: 'Open', tone: 'open', time: 'Today at 8:42 AM', path: '/posts' },
  { event: 'Developer review requested for deployment logs', product: 'Coolify', status: 'Review requested', tone: 'review', time: 'Today at 8:18 AM', path: '/developer-reviews' },
  { event: 'Support post marked as solved by its author', product: 'Shoutrrr', status: 'Solved', tone: 'solved', time: 'Today at 7:54 AM', path: '/posts' },
  { event: 'Incomplete post reminder sent to its author', product: 'Jean', status: 'Waiting', tone: 'open', time: 'Yesterday at 11:00 PM', path: '/workflows/incomplete-posts' },
]
