import { useState } from 'react'
import { Copy } from 'reicon-react'
import { TableToolbar } from '../../components/tables/TableToolbar'
import { TablePagination } from '../../components/tables/TablePagination'
import { usePagination } from '../../components/tables/usePagination'
import { useCommands, type BotCommand } from './useCommands'

export function CommandsPage() {
  const commandData = useCommands()
  const [query, setQuery] = useState('')
  const [filter, setFilter] = useState('All commands')
  const [sort, setSort] = useState('Most used')
  const normalizedQuery = query.trim().toLowerCase()
  const visibleCommands = commandData
    .filter((command) => !normalizedQuery || `${command.name} ${command.description} ${command.access} ${command.scope}`.toLowerCase().includes(normalizedQuery))
    .filter((command) => filter === 'All commands' || filter === command.status || filter === command.access)
    .sort((left, right) => sort === 'Name' ? left.name.localeCompare(right.name) : sort === 'Recently used' ? (right.lastUsedAt ?? 0) - (left.lastUsedAt ?? 0) : right.uses - left.uses)
  const commands = usePagination(visibleCommands)

  return <><header className="page-header"><div><h1 className="page-title">Commands</h1><p className="page-description">Discord commands registered for the Coolify community server</p></div></header><TableToolbar placeholder="Search commands" query={query} onQueryChange={setQuery} filters={['All commands', 'Enabled', 'Not registered', 'Everyone', 'Moderators']} sorts={['Most used', 'Recently used', 'Name']} onFilterChange={setFilter} onSortChange={setSort} /><CommandsTable rows={commands.items} pagination={commands.pagination} /></>
}

function CommandsTable({ rows, pagination }: { rows: BotCommand[]; pagination: ReturnType<typeof usePagination<BotCommand>>['pagination'] }) {
  return <div className="table-shell"><table className="posts-table commands-table"><thead><tr><th>Command</th><th>Access</th><th>Scope</th><th>Uses</th><th>Success rate</th><th>Avg. latency</th><th>Last used</th><th>State</th><th>Actions</th></tr></thead><tbody>{rows.map((command) => <tr key={command.name}><td><div className="command-name"><strong>/{command.name}</strong><span>{command.description}</span></div></td><td><span className="metadata-badge">{command.access}</span></td><td>{command.scope}</td><td>{command.uses.toLocaleString()}</td><td>{formatPercent(command.successRate)}</td><td>{formatLatency(command.averageLatencyMs)}</td><td>{formatTime(command.lastUsedAt)}</td><td><span className={`status ${command.status === 'Enabled' ? 'solved' : 'danger'}`}>{command.status}</span></td><td><button className="table-action" type="button" aria-label={`Copy /${command.name}`} title="Copy command" onClick={() => void navigator.clipboard.writeText(`/${command.name}`)}><Copy size={14} /></button></td></tr>)}</tbody></table><TablePagination {...pagination} /></div>
}

function formatPercent(value: number | null) { return value === null ? '—' : `${value.toLocaleString('en-US', { maximumFractionDigits: 1 })}%` }
function formatLatency(value: number | null) { if (value === null) return '—'; return value < 1_000 ? `${Math.round(value)} ms` : `${(value / 1_000).toFixed(1)} s` }
function formatTime(value: number | null) { return value === null ? 'Never' : new Intl.DateTimeFormat('en-US', { month: 'short', day: 'numeric', hour: 'numeric', minute: '2-digit' }).format(value * 1_000) }
