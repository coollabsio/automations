export type LogLevel = 'Information' | 'Error'

export type LogEntry = {
  id: string
  summary: string
  level: LogLevel
  feature: string
  actor: string
  context: string
  occurredAt: string
  details: string
  url?: string
}

export const logEntries: LogEntry[] = [
  { id: 'log-1', summary: 'Support post created from a Discord message', level: 'Information', feature: 'Post creation', actor: 'Mia Chen', context: 'Coolify', occurredAt: 'Today at 8:42 AM', details: 'Collected 3 messages and forwarded 2 attachments to the Coolify support forum.', url: '#' },
  { id: 'log-2', summary: 'Page acknowledged by the on-call responder', level: 'Information', feature: 'Paging', actor: 'Alex Rivers', context: 'PG-6C91', occurredAt: 'Today at 8:18 AM', details: 'Acknowledgement arrived through ntfy after 4 minutes.', url: '#' },
  { id: 'log-3', summary: 'User notification could not be delivered', level: 'Information', feature: 'Direct message', actor: 'Noah Kim', context: 'Coolify', occurredAt: 'Today at 7:51 AM', details: 'Discord rejected the DM because the recipient does not accept direct messages from server members.', url: '#' },
  { id: 'log-4', summary: 'Documentation synchronization failed', level: 'Error', feature: 'Documentation', actor: 'System', context: 'Coolify', occurredAt: 'Yesterday at 11:00 PM', details: 'The documentation index returned HTTP 503. Existing entries were preserved.' },
  { id: 'log-5', summary: 'Command execution failed', level: 'Error', feature: 'Private details', actor: 'Sara Holt', context: 'Jean', occurredAt: 'Yesterday at 6:34 PM', details: 'Discord returned Unknown interaction after the interaction response window expired.', url: '#' },
]
