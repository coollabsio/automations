import { useState } from 'react'
import { Activity, Database, Layers, List, Refresh, Settings, Trash } from 'reicon-react'
import { ConfigurationRow } from '../../components/settings/ConfigurationRow'
import { TablePagination } from '../../components/tables/TablePagination'
import { TableToolbar } from '../../components/tables/TableToolbar'
import { usePagination } from '../../components/tables/usePagination'
import { useCleanupStatus, type CleanupPolicy, type CleanupStatus } from './useCleanupStatus'
import { databaseTables, migrations, type DatabaseTable, type Migration } from './databaseData'

type DatabasePageProps = { path: string; onNavigate: (path: string) => void }
type DatabaseView = 'overview' | 'tables' | 'migrations' | 'cleanup' | 'configuration'

const views: { id: DatabaseView; path: string; label: string; icon: typeof Database }[] = [
  { id: 'overview', path: '/database', label: 'Overview', icon: Activity },
  { id: 'tables', path: '/database/tables', label: 'Tables', icon: List },
  { id: 'migrations', path: '/database/migrations', label: 'Migrations', icon: Layers },
  { id: 'cleanup', path: '/database/cleanup', label: 'Cleanup', icon: Trash },
  { id: 'configuration', path: '/database/configuration', label: 'Configuration', icon: Settings },
]

export function DatabasePage({ path, onNavigate }: DatabasePageProps) {
  const activeView = views.find((view) => view.path === path)?.id ?? 'overview'
  const cleanup = useCleanupStatus()
  const [query, setQuery] = useState('')
  const normalizedQuery = query.trim().toLowerCase()
  const visibleTables = databaseTables.filter((table) => !normalizedQuery || `${table.name} ${table.purpose} ${table.state}`.toLowerCase().includes(normalizedQuery))
  const visibleMigrations = migrations.filter((migration) => !normalizedQuery || `${migration.version} ${migration.name} ${migration.state}`.toLowerCase().includes(normalizedQuery))
  const visibleCleanupPolicies = (cleanup.status?.policies ?? []).filter((policy) => !normalizedQuery || `${policy.dataset} ${policy.purpose} ${policy.retention} ${policy.state}`.toLowerCase().includes(normalizedQuery))
  const tables = usePagination(visibleTables)
  const migrationPage = usePagination(visibleMigrations)
  const cleanupPage = usePagination(visibleCleanupPolicies)
  const title = activeView === 'overview' ? 'Database overview' : activeView === 'tables' ? 'Tables' : activeView === 'migrations' ? 'Migrations' : activeView === 'cleanup' ? 'Automatic cleanup' : 'Database configuration'

  return <div className="secondary-workspace"><aside className="secondary-navigation"><nav className="secondary-menu" aria-label="Database pages"><div className="secondary-menu-title">Database</div>{views.map((view) => { const Icon = view.icon; return <a key={view.id} className={`secondary-menu-item${activeView === view.id ? ' active' : ''}`} href={view.path} aria-current={activeView === view.id ? 'page' : undefined} onClick={(event) => { event.preventDefault(); setQuery(''); onNavigate(view.path) }}><Icon size={18} /><span>{view.label}</span></a> })}</nav></aside><section className="secondary-page"><header className="page-header"><div><h1 className="page-title">{title}</h1><p className="page-description">{description(activeView)}</p></div>{activeView === 'overview' ? <button className="button" type="button"><Refresh size={15} />Refresh</button> : activeView === 'cleanup' ? <button className="button" type="button" disabled={cleanup.running || cleanup.status?.status === 'running'} onClick={() => void cleanup.run()}><Trash size={15} />{cleanup.running ? 'Cleaning…' : 'Run cleanup'}</button> : activeView === 'configuration' ? <button className="button" type="button"><Database size={15} />Run integrity check</button> : null}</header>{activeView === 'overview' ? <Overview /> : activeView === 'tables' ? <><TableToolbar placeholder="Search tables" query={query} onQueryChange={setQuery} filters={['All tables', 'Healthy', 'Empty']} sorts={['Most rows', 'Recently written', 'Name']} /><Tables rows={tables.items} pagination={tables.pagination} /></> : activeView === 'migrations' ? <><TableToolbar placeholder="Search migrations" query={query} onQueryChange={setQuery} filters={['All migrations', 'Applied', 'Pending']} sorts={['Newest first', 'Oldest first', 'Duration']} /><Migrations rows={migrationPage.items} pagination={migrationPage.pagination} /></> : activeView === 'cleanup' ? <Cleanup status={cleanup.status} rows={cleanupPage.items} pagination={cleanupPage.pagination} query={query} onQueryChange={setQuery} /> : <DatabaseConfiguration />}</section></div>
}

function Overview() {
  const totalRows = databaseTables.reduce((total, table) => total + table.rows, 0)
  return <><section className="stats-summary database-summary"><Summary label="State" value="Connected" /><Summary label="SQLite" value="3.50.4" /><Summary label="Database size" value="368 KB" /><Summary label="Journal mode" value="WAL" /><Summary label="Schema version" value="10" /><Summary label="Stored rows" value={totalRows.toLocaleString()} /></section><section><h2 className="section-title">Write activity</h2><div className="configuration-list"><ConfigurationRow label="Last write" description="Most recent successful persistent state update." value="4 seconds ago" /><ConfigurationRow label="Last checkpoint" description="Most recent completed WAL checkpoint." value="Today at 1:00 PM" /><ConfigurationRow label="Open connections" description="SQLite connections currently held by the server pool." value="2 connections" /><ConfigurationRow label="Write failures" description="Database write operations that failed during the last hour." value="0 failures" /></div></section></>
}

function Tables({ rows, pagination }: { rows: DatabaseTable[]; pagination: ReturnType<typeof usePagination<DatabaseTable>>['pagination'] }) {
  return <div className="table-shell"><table className="posts-table database-table"><thead><tr><th>Table</th><th>Purpose</th><th>Rows</th><th>Size</th><th>Last write</th><th>State</th></tr></thead><tbody>{rows.map((table) => <tr key={table.name}><td><code className="database-object-name">{table.name}</code></td><td>{table.purpose}</td><td>{table.rows.toLocaleString()}</td><td>{table.size}</td><td>{table.lastWrite}</td><td><span className={`status ${table.state === 'Healthy' ? 'solved' : ''}`}>{table.state}</span></td></tr>)}</tbody></table><TablePagination {...pagination} /></div>
}

function Migrations({ rows, pagination }: { rows: Migration[]; pagination: ReturnType<typeof usePagination<Migration>>['pagination'] }) {
  return <div className="table-shell"><table className="posts-table migrations-table"><thead><tr><th>Version</th><th>Migration</th><th>State</th><th>Applied</th><th>Duration</th></tr></thead><tbody>{rows.map((migration) => <tr key={migration.version}><td><span className="metadata-badge">{migration.version}</span></td><td><code className="database-object-name">{migration.version}_{migration.name.replaceAll(' ', '_')}.sql</code></td><td><span className="status solved">{migration.state}</span></td><td>{migration.appliedAt}</td><td>{migration.duration}</td></tr>)}</tbody></table><TablePagination {...pagination} /></div>
}

function Cleanup({ status, rows, pagination, query, onQueryChange }: { status: CleanupStatus | null; rows: CleanupPolicy[]; pagination: ReturnType<typeof usePagination<CleanupPolicy>>['pagination']; query: string; onQueryChange: (query: string) => void }) {
  const eligibleRows = status?.policies.reduce((total, policy) => total + policy.eligibleRows, 0) ?? 0
  return <><section className="stats-summary cleanup-summary"><Summary label="Task state" value={formatCleanupState(status?.status)} /><Summary label="Schedule" value="Every 24 hours" /><Summary label="Next run" value={formatTimestamp(status?.nextRunAt)} /><Summary label="Eligible rows" value={eligibleRows.toLocaleString()} /><Summary label="Last removed" value={status ? `${status.rowsRemoved.toLocaleString()} rows` : '—'} /><Summary label="Last completed" value={formatTimestamp(status?.lastCompletedAt)} /></section><TableToolbar placeholder="Search cleanup policies" query={query} onQueryChange={onQueryChange} filters={['All policies', 'Enabled', 'Paused', 'Has eligible rows']} sorts={['Most eligible', 'Shortest retention', 'Dataset']} /><div className="table-shell"><table className="posts-table cleanup-table"><thead><tr><th>Dataset</th><th>Cleanup target</th><th>Retention</th><th>Eligible rows</th><th>Last cleanup</th><th>State</th></tr></thead><tbody>{rows.map((policy) => <tr key={policy.dataset}><td><code className="database-object-name">{policy.dataset}</code></td><td>{policy.purpose}</td><td>{policy.retention}</td><td>{policy.eligibleRows.toLocaleString()}</td><td>{formatTimestamp(policy.lastCleanupAt)}</td><td><span className={`status ${policy.state === 'Enabled' ? 'solved' : ''}`}>{policy.state}</span></td></tr>)}</tbody></table><TablePagination {...pagination} /></div></>
}

function DatabaseConfiguration() {
  return <div className="configuration-list"><ConfigurationRow label="Integrity check" description="Validates the complete SQLite database structure and content." value="Healthy" badge /><ConfigurationRow label="WAL checkpoint" description="Moves committed WAL pages back into the main database file." value="1 hour ago" /><ConfigurationRow label="WAL size" description="Current size of the write-ahead log waiting for checkpointing." value="24 KB" /><ConfigurationRow label="Last optimize" description="Most recent refresh of SQLite query planner statistics." value="Yesterday at 3:00 AM" /></div>
}

function Summary({ label, value }: { label: string; value: string }) {
  return <div><span>{label}</span><strong>{value}</strong></div>
}

function description(view: DatabaseView) {
  if (view === 'tables') return 'Persistent bot state organized by domain table'
  if (view === 'migrations') return 'Sequential schema changes applied by the Rust server'
  if (view === 'cleanup') return 'Retention policies that remove obsolete workflow and operational data'
  if (view === 'configuration') return 'SQLite integrity, WAL, and query planner configuration'
  return 'SQLite storage health and activity for the current environment'
}


function formatCleanupState(status?: string) {
  if (!status) return 'Loading'
  return status.charAt(0).toUpperCase() + status.slice(1)
}

function formatTimestamp(timestamp?: number | null) {
  if (!timestamp) return '—'
  return new Intl.DateTimeFormat('en-US', { month: 'short', day: 'numeric', hour: 'numeric', minute: '2-digit' }).format(timestamp)
}
