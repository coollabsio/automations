import { useState } from 'react'
import { Activity, Edit, List, MessageText, Radar, Refresh, Settings } from 'reicon-react'
import { ConfigurationRow } from '../../components/settings/ConfigurationRow'
import { TablePagination } from '../../components/tables/TablePagination'
import { TableToolbar } from '../../components/tables/TableToolbar'
import { usePagination } from '../../components/tables/usePagination'
import { DashboardChart } from '../stats/DashboardChart'
import { honeypotChannels, honeypotEvents, honeypotHistory, type HoneypotChannel, type HoneypotEvent } from './honeypotData'

type HoneypotPageProps = { path: string; onNavigate: (path: string) => void }
type HoneypotView = 'overview' | 'events' | 'channels' | 'configuration'

const views: { id: HoneypotView; path: string; label: string; icon: typeof Radar }[] = [
  { id: 'overview', path: '/honeypot', label: 'Overview', icon: Activity },
  { id: 'events', path: '/honeypot/events', label: 'Events', icon: List },
  { id: 'channels', path: '/honeypot/channels', label: 'Channels', icon: MessageText },
  { id: 'configuration', path: '/honeypot/configuration', label: 'Configuration', icon: Settings },
]

export function HoneypotPage({ path, onNavigate }: HoneypotPageProps) {
  const activeView = views.find((view) => view.path === path)?.id ?? 'overview'
  const [query, setQuery] = useState('')
  const normalizedQuery = query.trim().toLowerCase()
  const visibleEvents = honeypotEvents.filter((event) => !normalizedQuery || `${event.member} ${event.channel} ${event.action} ${event.result}`.toLowerCase().includes(normalizedQuery))
  const visibleChannels = honeypotChannels.filter((channel) => !normalizedQuery || `${channel.name} ${channel.state}`.toLowerCase().includes(normalizedQuery))
  const events = usePagination(visibleEvents)
  const channels = usePagination(visibleChannels)
  const title = activeView === 'overview' ? 'Honeypot overview' : activeView === 'events' ? 'Honeypot events' : activeView === 'channels' ? 'Honeypot channels' : 'Honeypot configuration'

  return <div className="secondary-workspace"><aside className="secondary-navigation"><nav className="secondary-menu" aria-label="Honeypot pages"><div className="secondary-menu-title">Honeypot</div>{views.map((view) => { const Icon = view.icon; return <a key={view.id} className={`secondary-menu-item${activeView === view.id ? ' active' : ''}`} href={view.path} aria-current={activeView === view.id ? 'page' : undefined} onClick={(event) => { event.preventDefault(); setQuery(''); onNavigate(view.path) }}><Icon size={18} /><span>{view.label}</span></a> })}</nav></aside><section className="secondary-page"><header className="page-header"><div><h1 className="page-title">{title}</h1><p className="page-description">{description(activeView)}</p></div>{activeView === 'overview' ? <button className="button" type="button"><Refresh size={15} />Refresh</button> : activeView === 'configuration' ? <button className="button" type="button"><Edit size={15} />Edit configuration</button> : null}</header>{activeView === 'overview' ? <Overview /> : activeView === 'events' ? <><TableToolbar placeholder="Search honeypot events" query={query} onQueryChange={setQuery} filters={['All events', 'Removed', 'Skipped', 'Softban', 'Ban']} sorts={['Newest first', 'Oldest first', 'Member']} /><Events rows={events.items} pagination={events.pagination} /></> : activeView === 'channels' ? <><TableToolbar placeholder="Search honeypot channels" query={query} onQueryChange={setQuery} filters={['All channels', 'Active', 'Paused']} sorts={['Most triggers', 'Recently triggered', 'Name']} /><Channels rows={channels.items} pagination={channels.pagination} /></> : <Configuration />}</section></div>
}

function Overview() {
  const [hoverTimestamp, setHoverTimestamp] = useState<number | null>(null)
  return <><section className="stats-summary"><Summary label="State" value="Enabled" /><Summary label="Default action" value="Softban" /><Summary label="Triggers" value="47" /><Summary label="Removed" value="46" /><Summary label="Trap channels" value="2" /><Summary label="Last trigger" value="18 min ago" /></section><DashboardChart title="Honeypot triggers" data={honeypotHistory} color="#22c55e" unit="count" gapThresholdMs={36 * 60 * 60 * 1000} windowStart={honeypotHistory[0].timestamp} windowEnd={honeypotHistory.at(-1)!.timestamp} hoverTimestamp={hoverTimestamp} onHoverChange={setHoverTimestamp} /><section className="honeypot-recent"><h2 className="section-title">Recent events</h2><Events rows={honeypotEvents.slice(0, 5)} /></section></>
}

function Events({ rows, pagination }: { rows: HoneypotEvent[]; pagination?: ReturnType<typeof usePagination<HoneypotEvent>>['pagination'] }) {
  return <div className="table-shell"><table className="posts-table honeypot-events-table"><thead><tr><th>Member</th><th>Channel</th><th>Action</th><th>Result</th><th>Message</th><th>Triggered</th></tr></thead><tbody>{rows.map((event) => <tr key={event.id}><td><div className="owner"><img className="owner-avatar" src={event.avatarUrl} alt="" />{event.member}</div></td><td><span className="discord-channel"># {event.channel}</span></td><td>{event.action}</td><td><span className={`status ${event.result === 'Removed' ? 'solved' : 'open'}`}>{event.result}</span></td><td>{event.message}</td><td>{event.triggeredAt}</td></tr>)}</tbody></table>{pagination ? <TablePagination {...pagination} /> : null}</div>
}

function Channels({ rows, pagination }: { rows: HoneypotChannel[]; pagination: ReturnType<typeof usePagination<HoneypotChannel>>['pagination'] }) {
  return <div className="table-shell"><table className="posts-table honeypot-channels-table"><thead><tr><th>Channel</th><th>Warning message</th><th>Triggers</th><th>Last trigger</th><th>State</th><th>Actions</th></tr></thead><tbody>{rows.map((channel) => <tr key={channel.id}><td><span className="discord-channel"># {channel.name}</span></td><td>{channel.warningMessage}</td><td>{channel.triggers}</td><td>{channel.lastTrigger}</td><td><span className={`status ${channel.state === 'Active' ? 'solved' : ''}`}>{channel.state}</span></td><td><button className="table-action" type="button" aria-label={`Edit ${channel.name}`} title="Edit channel"><Edit size={14} /></button></td></tr>)}</tbody></table><TablePagination {...pagination} /></div>
}

function Configuration() {
  return <div className="configuration-list"><ConfigurationRow label="Honeypot protection" description="Moderates non-bot members that send a message in a configured trap channel." value="Enabled" badge /><ConfigurationRow label="Default action" description="Softban deletes the member's recent messages and immediately removes the ban." value="Softban" /><ConfigurationRow label="Log channel" description="Receives moderation results and forwarded triggering messages." value="#honeypot-logs" /><ConfigurationRow label="Direct message" description="Explains why the member was removed after triggering a trap channel." value="Enabled" badge /><ConfigurationRow label="Warning message" description="Keeps an explanatory message visible inside each honeypot channel." value="Enabled" badge /><ConfigurationRow label="Forward triggering message" description="Forwards the incriminating message to the configured moderation log channel." value="Enabled" badge /><ConfigurationRow label="Timeout first" description="Applies a one-hour timeout before attempting the configured moderation action." value="Disabled" /><ConfigurationRow label="Message deletion window" description="Deletes recent messages from the moderated member when the action runs." value="1 hour" /><ConfigurationRow label="Ensure message deletion" description="Searches for leftover messages two minutes after successful moderation." value="Enabled" badge /></div>
}

function Summary({ label, value }: { label: string; value: string }) {
  return <div><span>{label}</span><strong>{value}</strong></div>
}

function description(view: HoneypotView) {
  if (view === 'events') return 'Members detected and moderated through configured trap channels'
  if (view === 'channels') return 'Discord channels monitored as spam traps'
  if (view === 'configuration') return 'Moderation behavior, messages, and deletion safeguards'
  return 'Spam traps that detect compromised accounts and automated spam'
}
