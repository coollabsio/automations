export type DatabaseTable = { name: string; purpose: string; rows: number; size: string; lastWrite: string; state: 'Healthy' | 'Empty' }
export type Migration = { version: number; name: string; state: 'Applied'; appliedAt: string; duration: string }
export type CleanupPolicy = { dataset: string; purpose: string; retention: string; eligibleRows: number; lastCleanup: string; state: 'Enabled' | 'Paused' }

export const databaseTables: DatabaseTable[] = [
  { name: 'metric_samples', purpose: 'Minute-bucket bot statistics retained for dashboard history', rows: 0, size: '12 KB', lastWrite: 'Waiting for data', state: 'Empty' },
  { name: 'database_cleanup_status', purpose: 'Latest background cleanup task status', rows: 1, size: '12 KB', lastWrite: 'At startup', state: 'Healthy' },
  { name: 'app_metadata', purpose: 'Application-level key/value state', rows: 4, size: '12 KB', lastWrite: 'Today at 8:00 AM', state: 'Healthy' },
  { name: 'scheduled_post_closures', purpose: 'Solved posts waiting for automatic closure', rows: 7, size: '12 KB', lastWrite: '14 min ago', state: 'Healthy' },
  { name: 'solved_suggestions', purpose: 'Per-post solved suggestion cooldowns', rows: 84, size: '20 KB', lastWrite: '26 min ago', state: 'Healthy' },
  { name: 'support_post_owners', purpose: 'Support thread to post owner mapping', rows: 318, size: '32 KB', lastWrite: '2 min ago', state: 'Healthy' },
  { name: 'post_recovery_tasks', purpose: 'Deleted starter and departed-owner recovery', rows: 2, size: '12 KB', lastWrite: 'Yesterday at 6:18 PM', state: 'Healthy' },
  { name: 'incomplete_post_tasks', purpose: 'Posts awaiting additional information', rows: 19, size: '12 KB', lastWrite: '31 min ago', state: 'Healthy' },
  { name: 'developer_review_requests', purpose: 'Developer review request state', rows: 6, size: '12 KB', lastWrite: '18 min ago', state: 'Healthy' },
  { name: 'developer_review_alerts', purpose: 'Developer review alert messages', rows: 6, size: '12 KB', lastWrite: '18 min ago', state: 'Healthy' },
  { name: 'private_detail_requests', purpose: 'Pending private detail requests', rows: 1, size: '12 KB', lastWrite: 'Tuesday at 2:44 PM', state: 'Healthy' },
  { name: 'documentation_entries', purpose: 'Synchronized documentation search entries', rows: 184, size: '76 KB', lastWrite: 'Today at 8:00 AM', state: 'Healthy' },
  { name: 'documentation_sync', purpose: 'Per-product documentation sync metadata', rows: 3, size: '12 KB', lastWrite: 'Today at 8:00 AM', state: 'Healthy' },
  { name: 'pages', purpose: 'Operational page delivery and acknowledgement state', rows: 5, size: '16 KB', lastWrite: 'Aug 8 at 9:24 PM', state: 'Healthy' },
  { name: 'paging_state', purpose: 'Persistent ntfy subscription cursor', rows: 1, size: '12 KB', lastWrite: '4 sec ago', state: 'Healthy' },
]

export const migrations: Migration[] = [
  { version: 11, name: 'persistent metrics', state: 'Applied', appliedAt: 'At startup', duration: '—' },
  { version: 10, name: 'page requester name', state: 'Applied', appliedAt: 'Aug 13 at 3:25 PM', duration: '2 ms' },
  { version: 9, name: 'pages', state: 'Applied', appliedAt: 'Aug 13 at 3:24 PM', duration: '4 ms' },
  { version: 8, name: 'documentation', state: 'Applied', appliedAt: 'Aug 12 at 11:08 AM', duration: '3 ms' },
  { version: 7, name: 'private details', state: 'Applied', appliedAt: 'Aug 11 at 7:42 PM', duration: '2 ms' },
  { version: 6, name: 'developer reviews', state: 'Applied', appliedAt: 'Aug 11 at 1:16 PM', duration: '3 ms' },
  { version: 5, name: 'incomplete posts', state: 'Applied', appliedAt: 'Aug 10 at 8:34 PM', duration: '2 ms' },
  { version: 4, name: 'post recovery', state: 'Applied', appliedAt: 'Aug 10 at 4:05 PM', duration: '3 ms' },
  { version: 3, name: 'solved suggestions', state: 'Applied', appliedAt: 'Aug 10 at 10:17 AM', duration: '2 ms' },
  { version: 2, name: 'scheduled post closures', state: 'Applied', appliedAt: 'Aug 9 at 6:58 PM', duration: '2 ms' },
  { version: 1, name: 'initialize', state: 'Applied', appliedAt: 'Aug 9 at 2:12 PM', duration: '3 ms' },
]

export const cleanupPolicies: CleanupPolicy[] = [
  { dataset: 'metric_samples', purpose: 'Expired dashboard metric buckets', retention: '24 hours', eligibleRows: 0, lastCleanup: 'Managed by server', state: 'Enabled' },
  { dataset: 'solved_suggestions', purpose: 'Expired suggestion cooldown records', retention: '30 days', eligibleRows: 12, lastCleanup: 'Today at 3:00 AM', state: 'Enabled' },
  { dataset: 'scheduled_post_closures', purpose: 'Completed or obsolete closure tasks', retention: '7 days', eligibleRows: 0, lastCleanup: 'Today at 3:00 AM', state: 'Enabled' },
  { dataset: 'post_recovery_tasks', purpose: 'Completed post recovery tasks', retention: '30 days', eligibleRows: 1, lastCleanup: 'Today at 3:00 AM', state: 'Enabled' },
  { dataset: 'developer_review_requests', purpose: 'Resolved developer review requests', retention: '90 days', eligibleRows: 4, lastCleanup: 'Today at 3:00 AM', state: 'Enabled' },
  { dataset: 'private_detail_requests', purpose: 'Completed private detail requests', retention: '30 days', eligibleRows: 0, lastCleanup: 'Today at 3:00 AM', state: 'Enabled' },
  { dataset: 'pages', purpose: 'Expired and acknowledged paging records', retention: '30 days', eligibleRows: 3, lastCleanup: 'Today at 3:00 AM', state: 'Enabled' },
]
