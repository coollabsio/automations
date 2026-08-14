const now = Date.now()

export const supportPostHistory = Array.from({ length: 121 }, (_, index) => ({
  timestamp: now - (120 - index) * 6 * 60 * 60 * 1000,
  value: [3, 5, 4, 7, 6, 8, 5, 9][index % 8],
}))

export const recentActivity = [
  { event: 'Support post created from a Discord conversation', product: 'Coolify', status: 'Open', tone: 'open', time: 'Today at 8:42 AM', path: '/posts' },
  { event: 'Developer review requested for deployment logs', product: 'Coolify', status: 'Review requested', tone: 'review', time: 'Today at 8:18 AM', path: '/developer-reviews' },
  { event: 'Support post marked as solved by its author', product: 'Shoutrrr', status: 'Solved', tone: 'solved', time: 'Today at 7:54 AM', path: '/posts' },
  { event: 'Incomplete post reminder sent to its author', product: 'Jean', status: 'Waiting', tone: 'open', time: 'Yesterday at 11:00 PM', path: '/workflows/incomplete-posts' },
]
