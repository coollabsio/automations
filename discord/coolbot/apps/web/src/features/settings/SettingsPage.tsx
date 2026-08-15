import { BookOpen, Package, Server, Settings } from 'reicon-react'
import { ConfigurationRow } from '../../components/settings/ConfigurationRow'
import { TableToolbar } from '../../components/tables/TableToolbar'
import { TablePagination } from '../../components/tables/TablePagination'
import { useDiscordIntents, type DiscordIntent } from './useDiscordIntents'

type SettingsPageProps = { path: string; onNavigate: (path: string) => void }
type SettingsView = 'general' | 'discord' | 'products' | 'integrations'

const views: { id: SettingsView; path: string; label: string; icon: typeof Settings }[] = [
  { id: 'general', path: '/settings', label: 'General', icon: Settings },
  { id: 'discord', path: '/settings/discord', label: 'Discord', icon: Server },
  { id: 'products', path: '/settings/products', label: 'Products', icon: Package },
  { id: 'integrations', path: '/settings/integrations', label: 'Integrations', icon: BookOpen },
]

export function SettingsPage({ path, onNavigate }: SettingsPageProps) {
  const activeView = views.find((view) => view.path === path)?.id ?? 'general'
  const title = activeView === 'general' ? 'General configuration' : activeView === 'discord' ? 'Discord configuration' : activeView === 'products' ? 'Products' : 'Integrations'
  const description = activeView === 'general' ? 'Runtime, presence, and database settings for the active environment' : activeView === 'discord' ? 'Server access and private channel destinations used by Coolbot' : activeView === 'products' ? 'Product-specific support forums and workflow capabilities' : 'External services used for paging, documentation, and operational logging'

  return <div className="secondary-workspace"><aside className="secondary-navigation"><nav className="secondary-menu" aria-label="Configuration pages"><div className="secondary-menu-title">Configuration</div>{views.map((view) => { const Icon = view.icon; return <a key={view.id} className={`secondary-menu-item${activeView === view.id ? ' active' : ''}`} href={view.path} aria-current={activeView === view.id ? 'page' : undefined} onClick={(event) => { event.preventDefault(); onNavigate(view.path) }}><Icon size={18} /><span>{view.label}</span></a> })}</nav></aside><section className="secondary-page"><header className="page-header"><div><h1 className="page-title">{title}</h1><p className="page-description">{description}</p></div></header>{activeView === 'general' ? <GeneralSettings /> : activeView === 'discord' ? <DiscordSettings /> : activeView === 'products' ? <ProductsSettings /> : <IntegrationSettings />}</section></div>
}

function GeneralSettings() {
  return <><div className="configuration-list"><ConfigurationRow label="Environment" description="Selects the environment-specific JSON configuration loaded when the server starts." value="Development" /><ConfigurationRow label="Presence status" description="Availability shown for Coolbot in the Discord member list." value="Online" badge /><ConfigurationRow label="Activity" description="Custom Discord presence text restored periodically if the gateway removes it." value="Watching coolLabs" /><ConfigurationRow label="Presence reconciliation" description="How often Coolbot checks and restores its configured presence and activity." value="15 minutes" /><ConfigurationRow label="Command synchronization" description="Updates registered guild commands only when their definitions differ from Discord." value="Enabled" badge /><ConfigurationRow label="SQLite database" description="Persistent store for workflow state, scheduled actions, paging, and documentation entries." value="data/coolbot.db" /></div><section className="configuration-section"><h2 className="section-title">Database connection</h2><div className="configuration-list"><ConfigurationRow label="Database file" description="SQLite database used by the current environment." value="data/coolbot.db" /><ConfigurationRow label="Foreign keys" description="Enforces relationships and prevents invalid references." value="Enabled" badge /><ConfigurationRow label="Busy timeout" description="Maximum wait before a locked database operation fails." value="5 seconds" /><ConfigurationRow label="Synchronous mode" description="Balances WAL durability with write performance." value="Normal" /></div></section></>
}

function DiscordSettings() {
  const intentStatus = useDiscordIntents()
  return <><div className="configuration-list"><ConfigurationRow label="Guild" description="The only Discord server where Coolbot processes events and commands." value="1316051128026267730" /><ConfigurationRow label="Authorized role" description="Members with this role can run protected moderation and support commands." value="1334113037933613118" /><ConfigurationRow label="Private details channel" description="Sensitive details submitted through Discord are forwarded to this private team channel." value="1451459250936086578" /></div><section className="configuration-section"><h2 className="section-title">Gateway intents</h2><p className="section-description">Discord event access requested by Coolbot when establishing its gateway session.</p><div className="configuration-list"><ConfigurationRow label="Intent access" description="A successful ready event confirms Discord accepted every intent requested by this bot session." value={intentStatus?.summary ?? 'Checking intent access'} badge={intentStatus?.verified} />{intentStatus?.intents.map((intent) => <IntentRow key={intent.name} intent={intent} />)}</div></section></>
}

function IntentRow({ intent }: { intent: DiscordIntent }) {
  return <div className="configuration-row"><div><strong>{intent.name}</strong><span>{intent.description}</span></div><div className="intent-labels"><span className="metadata-badge">{intent.privileged ? 'Privileged' : 'Standard'}</span><span className={`status ${intent.access === 'Available' ? 'solved' : ''}`}>{intent.access}</span></div></div>
}

function ProductsSettings() {
  return <><TableToolbar placeholder="Search products" filters={['All products', 'Documentation enabled', 'Developer review enabled']} sorts={['Name', 'Most forums', 'Fewest forums']} /><div className="table-shell"><table className="posts-table"><thead><tr><th>Product</th><th>Support forums</th><th>Developer review</th><th>Documentation</th><th>User types</th></tr></thead><tbody><tr><td><span className="product"><span className="product-dot" style={{ background: '#6b16ed' }} />Coolify</span></td><td><span className="metadata-badge">2 forums</span></td><td><span className="status solved">Enabled</span></td><td><span className="status solved">Enabled</span></td><td>Self-hosted, Cloud</td></tr></tbody></table><TablePagination total={1} /></div></>
}

function IntegrationSettings() {
  return <div className="configuration-list"><ConfigurationRow label="Ntfy" description="Delivers operational pages to subscribed on-call devices and receives acknowledgements." value="https://ntfy.sh" /><ConfigurationRow label="Documentation index" description="Remote Coolify guide index synchronized into the local database for Discord search." value="next.coolify.io" /><ConfigurationRow label="Discord logging" description="Routes startup, post creation, information, and error events to dedicated threads." value="4 destinations" /><ConfigurationRow label="SQLite" description="Stores durable bot state locally with ordered migration files and write-ahead logging." value="Connected" badge /></div>
}
