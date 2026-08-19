import { useState } from 'react'
import { Activity, Database, Layers, List, Refresh, Settings, Trash } from 'reicon-react'
import { ConfigurationRow } from '../../components/settings/ConfigurationRow'
import { TablePagination } from '../../components/tables/TablePagination'
import { TableToolbar } from '../../components/tables/TableToolbar'
import { usePagination } from '../../components/tables/usePagination'
import { useCleanupStatus, type CleanupPolicy, type CleanupStatus } from './useCleanupStatus'
import { useDatabase, type DatabaseSnapshot, type DatabaseTable, type Migration } from './useDatabase'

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
  const database = useDatabase()
  const cleanup = useCleanupStatus()
  const [query, setQuery] = useState('')
  const normalizedQuery = query.trim().toLowerCase()
  const visibleTables = (database.data?.tables ?? []).filter((table) => !normalizedQuery || `${table.name} ${table.purpose} ${table.state}`.toLowerCase().includes(normalizedQuery))
  const visibleMigrations = (database.data?.migrations ?? []).filter((migration) => !normalizedQuery || `${migration.version} ${migration.name} ${migration.state}`.toLowerCase().includes(normalizedQuery))
  const visibleCleanupPolicies = (cleanup.status?.policies ?? []).filter((policy) => !normalizedQuery || `${policy.dataset} ${policy.purpose} ${policy.retention} ${policy.state}`.toLowerCase().includes(normalizedQuery))
  const tables = usePagination(visibleTables)
  const migrations = usePagination(visibleMigrations)
  const cleanupPolicies = usePagination(visibleCleanupPolicies)

  return <div className="secondary-workspace">
    <aside className="secondary-navigation"><nav className="secondary-menu" aria-label="Database pages"><div className="secondary-menu-title">Database</div>{views.map((view) => { const Icon = view.icon; return <a key={view.id} className={`secondary-menu-item${activeView === view.id ? ' active' : ''}`} href={view.path} aria-current={activeView === view.id ? 'page' : undefined} onClick={(event) => { event.preventDefault(); setQuery(''); onNavigate(view.path) }}><Icon size={18} /><span>{view.label}</span></a> })}</nav></aside>
    <section className="secondary-page">
      <PageHeader view={activeView} database={database} cleanup={cleanup} />
      {activeView === 'overview' ? <Overview data={database.data} /> : activeView === 'tables' ? <><TableToolbar placeholder="Search tables" query={query} onQueryChange={setQuery} filters={['All tables', 'Healthy', 'Empty']} sorts={['Most rows', 'Name']} /><Tables rows={tables.items} pagination={tables.pagination} /></> : activeView === 'migrations' ? <><TableToolbar placeholder="Search migrations" query={query} onQueryChange={setQuery} filters={['All migrations', 'Applied', 'Failed']} sorts={['Newest first', 'Oldest first', 'Duration']} /><Migrations rows={migrations.items} pagination={migrations.pagination} /></> : activeView === 'cleanup' ? <Cleanup status={cleanup.status} rows={cleanupPolicies.items} pagination={cleanupPolicies.pagination} query={query} onQueryChange={setQuery} /> : <DatabaseConfiguration data={database.data} integrity={database.integrity} />}
    </section>
  </div>
}

function PageHeader({ view, database, cleanup }: { view: DatabaseView; database: ReturnType<typeof useDatabase>; cleanup: ReturnType<typeof useCleanupStatus> }) {
  const title = view === 'overview' ? 'Database overview' : view === 'tables' ? 'Tables' : view === 'migrations' ? 'Migrations' : view === 'cleanup' ? 'Automatic cleanup' : 'Database configuration'
  return <header className="page-header"><div><h1 className="page-title">{title}</h1><p className="page-description">{description(view)}</p></div>{view === 'overview' ? <button className="button" type="button" onClick={() => void database.refresh()}><Refresh size={15} />Refresh</button> : view === 'cleanup' ? <button className="button" type="button" disabled={cleanup.running || cleanup.status?.status === 'running'} onClick={() => void cleanup.run()}><Trash size={15} />{cleanup.running ? 'Cleaning…' : 'Run cleanup'}</button> : view === 'configuration' ? <button className="button" type="button" disabled={database.checking} onClick={() => void database.checkIntegrity()}><Database size={15} />{database.checking ? 'Checking…' : 'Run integrity check'}</button> : null}</header>
}

function Overview({ data }: { data: DatabaseSnapshot | null }) {
  return <><section className="stats-summary database-summary"><Summary label="State" value={data ? 'Connected' : 'Loading'} /><Summary label="SQLite" value={data?.sqliteVersion ?? '—'} /><Summary label="Database size" value={formatBytes(data?.databaseSizeBytes)} /><Summary label="Schema version" value={data?.schemaVersion.toLocaleString() ?? '—'} /><Summary label="Stored rows" value={data?.storedRows.toLocaleString() ?? '—'} /><Summary label="Tables" value={data?.tables.length.toLocaleString() ?? '—'} /></section><section><h2 className="section-title">Storage activity</h2><div className="configuration-list"><ConfigurationRow label="Applied migrations" description="Schema changes recorded by SQLx for this database." value={data?.migrations.length.toLocaleString() ?? '—'} /><ConfigurationRow label="Populated tables" description="Tables that currently contain one or more stored rows." value={data?.tables.filter((table) => table.rows > 0).length.toLocaleString() ?? '—'} /><ConfigurationRow label="Empty tables" description="Tables with no persistent records at the time of this snapshot." value={data?.tables.filter((table) => table.rows === 0).length.toLocaleString() ?? '—'} /></div></section></>
}

function Tables({ rows, pagination }: { rows: DatabaseTable[]; pagination: ReturnType<typeof usePagination<DatabaseTable>>['pagination'] }) {
  return <div className="table-shell"><table className="posts-table database-table"><thead><tr><th>Table</th><th>Purpose</th><th>Rows</th><th>State</th></tr></thead><tbody>{rows.map((table) => <tr key={table.name}><td><code className="database-object-name">{table.name}</code></td><td>{table.purpose}</td><td>{table.rows.toLocaleString()}</td><td><span className={`status ${table.state === 'Healthy' ? 'solved' : ''}`}>{table.state}</span></td></tr>)}</tbody></table><TablePagination {...pagination} /></div>
}

function Migrations({ rows, pagination }: { rows: Migration[]; pagination: ReturnType<typeof usePagination<Migration>>['pagination'] }) {
  return <div className="table-shell"><table className="posts-table migrations-table"><thead><tr><th>Version</th><th>Migration</th><th>State</th><th>Applied</th><th>Duration</th></tr></thead><tbody>{rows.map((migration) => <tr key={migration.version}><td><span className="metadata-badge">{migration.version}</span></td><td><code className="database-object-name">{migration.version}_{migration.name.replaceAll(' ', '_')}.sql</code></td><td><span className={`status ${migration.state === 'Applied' ? 'solved' : ''}`}>{migration.state}</span></td><td>{formatDate(migration.appliedAt)}</td><td>{formatDuration(migration.durationMilliseconds)}</td></tr>)}</tbody></table><TablePagination {...pagination} /></div>
}

function Cleanup({ status, rows, pagination, query, onQueryChange }: { status: CleanupStatus | null; rows: CleanupPolicy[]; pagination: ReturnType<typeof usePagination<CleanupPolicy>>['pagination']; query: string; onQueryChange: (query: string) => void }) {
  const eligibleRows = status?.policies.reduce((total, policy) => total + policy.eligibleRows, 0) ?? 0
  return <><section className="stats-summary cleanup-summary"><Summary label="Task state" value={capitalize(status?.status)} /><Summary label="Schedule" value={status ? `Every ${status.intervalHours} hours` : '—'} /><Summary label="Next run" value={formatTimestamp(status?.nextRunAt)} /><Summary label="Eligible rows" value={eligibleRows.toLocaleString()} /><Summary label="Last removed" value={status ? `${status.rowsRemoved.toLocaleString()} rows` : '—'} /><Summary label="Last completed" value={formatTimestamp(status?.lastCompletedAt)} /></section><TableToolbar placeholder="Search cleanup policies" query={query} onQueryChange={onQueryChange} filters={['All policies', 'Enabled', 'Paused', 'Has eligible rows']} sorts={['Most eligible', 'Shortest retention', 'Dataset']} /><div className="table-shell"><table className="posts-table cleanup-table"><thead><tr><th>Dataset</th><th>Cleanup target</th><th>Retention</th><th>Eligible rows</th><th>Last cleanup</th><th>State</th></tr></thead><tbody>{rows.map((policy) => <tr key={policy.dataset}><td><code className="database-object-name">{policy.dataset}</code></td><td>{policy.purpose}</td><td>{policy.retention}</td><td>{policy.eligibleRows.toLocaleString()}</td><td>{formatTimestamp(policy.lastCleanupAt)}</td><td><span className={`status ${policy.state === 'Enabled' ? 'solved' : ''}`}>{policy.state}</span></td></tr>)}</tbody></table><TablePagination {...pagination} /></div></>
}

function DatabaseConfiguration({ data, integrity }: { data: DatabaseSnapshot | null; integrity: string | null }) {
  return <div className="configuration-list"><ConfigurationRow label="Integrity check" description="Validates the complete SQLite database structure and content." value={integrity ? capitalize(integrity) : 'Not run'} badge={integrity === 'ok'} /><ConfigurationRow label="Journal mode" description="SQLite journal strategy used for concurrent bot reads and writes." value={data?.journalMode.toUpperCase() ?? '—'} /><ConfigurationRow label="Synchronous mode" description="Durability level applied when SQLite commits data to disk." value={synchronousName(data?.synchronous)} /><ConfigurationRow label="Foreign keys" description="Enforces configured relationships between persistent records." value={data ? (data.foreignKeys ? 'Enabled' : 'Disabled') : '—'} badge={data?.foreignKeys} /><ConfigurationRow label="Open connections" description="SQLite connections currently held by the server pool." value={data ? `${data.openConnections.toLocaleString()} connections` : '—'} /><ConfigurationRow label="Idle connections" description="Pool connections currently available for database work." value={data ? `${data.idleConnections.toLocaleString()} connections` : '—'} /></div>
}

function Summary({ label, value }: { label: string; value: string }) { return <div><span>{label}</span><strong>{value}</strong></div> }
function description(view: DatabaseView) { if (view === 'tables') return 'Persistent bot state organized by domain table'; if (view === 'migrations') return 'Sequential schema changes applied by the Rust server'; if (view === 'cleanup') return 'Retention policies that remove obsolete workflow and operational data'; if (view === 'configuration') return 'Live SQLite connection and durability configuration'; return 'SQLite storage health and activity for the current environment' }
function capitalize(value?: string) { return value ? value.charAt(0).toUpperCase() + value.slice(1) : 'Loading' }
function formatTimestamp(timestamp?: number | null) { return timestamp ? new Intl.DateTimeFormat('en-US', { month: 'short', day: 'numeric', hour: 'numeric', minute: '2-digit' }).format(timestamp) : '—' }
function formatDate(value: string) { const date = new Date(value); return Number.isNaN(date.getTime()) ? value : new Intl.DateTimeFormat('en-US', { month: 'short', day: 'numeric', hour: 'numeric', minute: '2-digit' }).format(date) }
function formatDuration(milliseconds: number) { return milliseconds < 1 ? '<1 ms' : `${milliseconds.toLocaleString('en-US', { maximumFractionDigits: 1 })} ms` }
function formatBytes(bytes?: number) { if (bytes === undefined) return '—'; if (bytes < 1024 * 1024) return `${(bytes / 1024).toLocaleString('en-US', { maximumFractionDigits: 1 })} KB`; return `${(bytes / 1024 / 1024).toLocaleString('en-US', { maximumFractionDigits: 1 })} MB` }
function synchronousName(value?: number) { return value === 0 ? 'Off' : value === 1 ? 'Normal' : value === 2 ? 'Full' : value === 3 ? 'Extra' : '—' }
