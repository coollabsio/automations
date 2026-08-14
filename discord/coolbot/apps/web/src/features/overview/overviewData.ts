export const attentionItems = [
  { label: 'Developer reviews', value: '3', detail: 'One post is still waiting for additional details', tone: 'review', path: '/developer-reviews' },
  { label: 'Posts awaiting replies', value: '6', detail: 'Members are waiting for a moderator or community response', tone: 'open', path: '/workflows/incomplete-posts' },
  { label: 'Closures within one hour', value: '4', detail: 'Solved posts will be locked and archived automatically', tone: 'open', path: '/workflows' },
  { label: 'Incomplete posts', value: '2', detail: 'Post authors have not provided the required information', tone: 'review', path: '/workflows/incomplete-posts' },
]

export const recentActivity = [
  { event: 'Support post created from a Discord conversation', product: 'Coolify', status: 'Open', tone: 'open', time: 'Today at 8:42 AM', path: '/posts' },
  { event: 'Developer review requested for deployment logs', product: 'Coolify', status: 'Review requested', tone: 'review', time: 'Today at 8:18 AM', path: '/developer-reviews' },
  { event: 'Support post marked as solved by its author', product: 'Shoutrrr', status: 'Solved', tone: 'solved', time: 'Today at 7:54 AM', path: '/posts' },
  { event: 'Incomplete post reminder sent to its author', product: 'Jean', status: 'Waiting', tone: 'open', time: 'Yesterday at 11:00 PM', path: '/workflows/incomplete-posts' },
]
