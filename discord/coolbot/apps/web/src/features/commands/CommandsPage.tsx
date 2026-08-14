import { useState } from 'react'
import { Copy } from 'reicon-react'
import { TableToolbar } from '../../components/tables/TableToolbar'
import { TablePagination } from '../../components/tables/TablePagination'
import { usePagination } from '../../components/tables/usePagination'
import { botCommands, type BotCommand } from './commandData'

export function CommandsPage() {
  const [query, setQuery] = useState('')
  const normalizedQuery = query.trim().toLowerCase()
  const visibleCommands = botCommands.filter((command) => !normalizedQuery || `${command.name} ${command.description} ${command.access} ${command.scope}`.toLowerCase().includes(normalizedQuery))
  const commands = usePagination(visibleCommands)

  return <><header className="page-header"><div><h1 className="page-title">Commands</h1><p className="page-description">Discord commands registered for the Coolify community server</p></div></header><TableToolbar placeholder="Search commands" query={query} onQueryChange={setQuery} filters={['All commands', 'Enabled', 'Disabled', 'Everyone', 'Moderators']} sorts={['Most used', 'Recently used', 'Name']} /><CommandsTable rows={commands.items} pagination={commands.pagination} /></>
}

function CommandsTable({ rows, pagination }: { rows: BotCommand[]; pagination: ReturnType<typeof usePagination<BotCommand>>['pagination'] }) {
  return <div className="table-shell"><table className="posts-table commands-table"><thead><tr><th>Command</th><th>Access</th><th>Scope</th><th>Uses</th><th>Success rate</th><th>Avg. latency</th><th>Last used</th><th>State</th><th>Actions</th></tr></thead><tbody>{rows.map((command) => <tr key={command.name}><td><div className="command-name"><strong>/{command.name}</strong><span>{command.description}</span></div></td><td><span className="metadata-badge">{command.access}</span></td><td>{command.scope}</td><td>{command.uses.toLocaleString()}</td><td>{command.successRate}</td><td>{command.averageLatency}</td><td>{command.lastUsed}</td><td><span className={`status ${command.status === 'Enabled' ? 'solved' : ''}`}>{command.status}</span></td><td><button className="table-action" type="button" aria-label={`Copy /${command.name}`} title="Copy command" onClick={() => void navigator.clipboard.writeText(`/${command.name}`)}><Copy size={14} /></button></td></tr>)}</tbody></table><TablePagination {...pagination} /></div>
}
