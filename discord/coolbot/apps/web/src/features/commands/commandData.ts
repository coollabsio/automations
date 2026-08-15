export type BotCommand = {
  name: string
  description: string
  access: 'Everyone' | 'Moderators'
  scope: string
  uses: number
  successRate: string
  averageLatency: string
  lastUsed: string
  status: 'Enabled' | 'Disabled'
}

export const botCommands: BotCommand[] = [
  { name: 'ping', description: "Check the bot's status", access: 'Everyone', scope: 'Server', uses: 184, successRate: '100%', averageLatency: '164 ms', lastUsed: '2:14 PM', status: 'Enabled' },
  { name: 'solved', description: 'Mark the current post as solved', access: 'Moderators', scope: 'Product forums', uses: 326, successRate: '99.7%', averageLatency: '281 ms', lastUsed: '1:48 PM', status: 'Enabled' },
  { name: 'suggest-to-solve-the-post', description: 'Ask the post owner to mark their post as solved', access: 'Moderators', scope: 'Product forums', uses: 118, successRate: '99.2%', averageLatency: '245 ms', lastUsed: '12:35 PM', status: 'Enabled' },
  { name: 'set-post-owner', description: 'Set the owner of the current support post', access: 'Moderators', scope: 'Product forums', uses: 0, successRate: '—', averageLatency: '—', lastUsed: 'Never', status: 'Enabled' },
  { name: 'incomplete-post', description: 'Request missing information from the post owner', access: 'Moderators', scope: 'Product forums', uses: 91, successRate: '100%', averageLatency: '238 ms', lastUsed: '11:52 AM', status: 'Enabled' },
  { name: 'needs-dev-review', description: 'Escalate a post for developer review', access: 'Moderators', scope: 'Product forums', uses: 37, successRate: '97.3%', averageLatency: '412 ms', lastUsed: '10:19 AM', status: 'Enabled' },
  { name: 'request-private-details', description: 'Request private details from a post participant', access: 'Moderators', scope: 'Product forums', uses: 29, successRate: '96.6%', averageLatency: '486 ms', lastUsed: 'Yesterday, 4:26 PM', status: 'Enabled' },
  { name: 'doc-search', description: 'Find product documentation for a support post', access: 'Moderators', scope: 'Product forums', uses: 204, successRate: '98.5%', averageLatency: '336 ms', lastUsed: 'Yesterday, 3:41 PM', status: 'Enabled' },
  { name: 'move-to-community-support', description: 'Move a Coolify post to Community Support', access: 'Moderators', scope: 'Coolify support', uses: 14, successRate: '100%', averageLatency: '1.2 s', lastUsed: 'Tuesday, 5:03 PM', status: 'Enabled' },
  { name: 'lock-post', description: 'Lock the current post', access: 'Moderators', scope: 'Product forums', uses: 48, successRate: '100%', averageLatency: '192 ms', lastUsed: 'Monday, 9:17 AM', status: 'Enabled' },
  { name: 'close-post', description: 'Close the current post', access: 'Moderators', scope: 'Product forums', uses: 42, successRate: '100%', averageLatency: '205 ms', lastUsed: 'Monday, 9:16 AM', status: 'Enabled' },
  { name: 'lock-close', description: 'Lock and close the current post', access: 'Moderators', scope: 'Product forums', uses: 76, successRate: '98.7%', averageLatency: '314 ms', lastUsed: 'Sunday, 6:34 PM', status: 'Enabled' },
  { name: 'docs-db-sync', description: 'Synchronize product documentation', access: 'Moderators', scope: 'Server', uses: 8, successRate: '100%', averageLatency: '3.8 s', lastUsed: 'Friday, 10:00 AM', status: 'Enabled' },
  { name: 'page', description: 'Alert the developer of downtime or a critical issue', access: 'Moderators', scope: 'Any channel', uses: 5, successRate: '100%', averageLatency: '527 ms', lastUsed: 'Aug 8, 9:22 PM', status: 'Enabled' },
]
