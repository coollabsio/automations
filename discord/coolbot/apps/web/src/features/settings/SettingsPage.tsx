import type { ComponentType } from 'react'
import { BookOpen, Package, Settings } from 'reicon-react'
import { DiscordIcon } from '../../components/icons/DiscordIcon'
import { ConfigurationRow } from '../../components/settings/ConfigurationRow'
import { TablePagination } from '../../components/tables/TablePagination'
import { useDiscordIntents, type DiscordIntent } from './useDiscordIntents'
import { useSettings, type SettingsSnapshot } from './useSettings'

type SettingsPageProps = { path: string; onNavigate: (path: string) => void }
type SettingsView = 'general' | 'discord' | 'products' | 'integrations'

const views: { id: SettingsView; path: string; label: string; icon: ComponentType<{ size?: number }> }[] = [
  { id: 'general', path: '/settings', label: 'General', icon: Settings },
  { id: 'discord', path: '/settings/discord', label: 'Discord', icon: DiscordIcon },
  { id: 'products', path: '/settings/products', label: 'Products', icon: Package },
  { id: 'integrations', path: '/settings/integrations', label: 'Integrations', icon: BookOpen },
]

export function SettingsPage({ path, onNavigate }: SettingsPageProps) {
  const activeView = views.find((view) => view.path === path)?.id ?? 'general'
  const settings = useSettings()
  const title = activeView === 'general' ? 'General configuration' : activeView === 'discord' ? 'Discord configuration' : activeView === 'products' ? 'Products' : 'Integrations'
  const description = activeView === 'general' ? 'Runtime, presence, and database settings for the active environment' : activeView === 'discord' ? 'Server access and private channel destinations used by Coolbot' : activeView === 'products' ? 'Product-specific support forums and workflow capabilities' : 'External services used for paging, documentation, and operational logging'

  return <div className="secondary-workspace"><aside className="secondary-navigation"><nav className="secondary-menu" aria-label="Configuration pages"><div className="secondary-menu-title">Configuration</div>{views.map((view) => { const Icon = view.icon; return <a key={view.id} className={`secondary-menu-item${activeView === view.id ? ' active' : ''}`} href={view.path} aria-current={activeView === view.id ? 'page' : undefined} onClick={(event) => { event.preventDefault(); onNavigate(view.path) }}><Icon size={18} /><span>{view.label}</span></a> })}</nav></aside><section className="secondary-page"><header className="page-header"><div><h1 className="page-title">{title}</h1><p className="page-description">{description}</p></div></header>{activeView === 'general' ? <GeneralSettings settings={settings} /> : activeView === 'discord' ? <DiscordSettings settings={settings} /> : activeView === 'products' ? <ProductsSettings settings={settings} /> : <IntegrationSettings settings={settings} />}</section></div>
}

function GeneralSettings({ settings }: { settings: SettingsSnapshot | null }) {
  const general = settings?.general
  return <><div className="configuration-list"><ConfigurationRow label="Environment" description="Environment-specific JSON configuration currently loaded by the server." value={general?.environment ?? 'Loading'} /><ConfigurationRow label="Presence status" description="Availability configured for Coolbot in the Discord member list." value={general?.presenceStatus ?? 'Loading'} badge={Boolean(general)} /><ConfigurationRow label="Activity" description="Custom Discord presence text restored periodically if the gateway removes it." value={general?.activity ?? 'Loading'} /><ConfigurationRow label="Presence reconciliation" description="How often Coolbot checks and restores its configured presence and activity." value={general ? `${general.presenceReconcileMinutes} minutes` : 'Loading'} /><ConfigurationRow label="Command synchronization" description="Updates registered guild commands only when their definitions differ from Discord." value={enabled(general?.commandSynchronization)} badge={general?.commandSynchronization} /><ConfigurationRow label="SQLite database" description="Persistent store for workflow state, scheduled actions, paging, and statistics." value={general?.databasePath ?? 'Loading'} /></div><section className="configuration-section"><h2 className="section-title">Database connection</h2><div className="configuration-list"><ConfigurationRow label="Database file" description="SQLite database used by the current environment." value={general?.databasePath ?? 'Loading'} /><ConfigurationRow label="Foreign keys" description="Enforces configured relationships and prevents invalid references." value={enabled(general?.foreignKeys)} badge={general?.foreignKeys} /><ConfigurationRow label="Busy timeout" description="Maximum wait before a locked database operation fails." value={general ? `${general.busyTimeoutSeconds} seconds` : 'Loading'} /><ConfigurationRow label="Synchronous mode" description="Durability mode active on the SQLite connection." value={general?.synchronousMode ?? 'Loading'} /></div></section></>
}

function DiscordSettings({ settings }: { settings: SettingsSnapshot | null }) {
  const discord = settings?.discord
  const intentStatus = useDiscordIntents()
  return <><div className="configuration-list"><ConfigurationRow label="Guild" description="The only Discord server where Coolbot processes events and commands." value={discord?.guildId ?? 'Loading'} /><ConfigurationRow label="Authorized role" description="Members with this role can run protected moderation and support commands." value={discord?.authorizedRoleId ?? 'Loading'} /><ConfigurationRow label="Private details channel" description="Sensitive details submitted through Discord are forwarded to this private team channel." value={discord?.privateDetailsChannelId ?? 'Loading'} /></div><section className="configuration-section"><h2 className="section-title">Gateway intents</h2><p className="section-description">Discord event access requested by Coolbot when establishing its gateway session.</p><div className="configuration-list"><ConfigurationRow label="Intent access" description="A successful ready event confirms Discord accepted every intent requested by this bot session." value={intentStatus?.summary ?? 'Checking intent access'} badge={intentStatus?.verified} />{intentStatus?.intents.map((intent) => <IntentRow key={intent.name} intent={intent} />)}</div></section></>
}

function IntentRow({ intent }: { intent: DiscordIntent }) {
  return <div className="configuration-row"><div><strong>{intent.name}</strong><span>{intent.description}</span></div><div className="intent-labels">{intent.privileged ? <span className="metadata-badge">Privileged</span> : null}{intent.required ? <span className="metadata-badge">Required</span> : null}<span className={`status ${intent.access === 'Available' ? 'solved' : ''}`}>{intent.access}</span></div></div>
}

function ProductsSettings({ settings }: { settings: SettingsSnapshot | null }) {
  const products = settings?.products ?? []
  return <div className="table-shell"><table className="posts-table settings-products-table"><thead><tr><th>Product</th><th>Support forums</th><th>Developer review</th><th>Documentation</th><th>User types</th></tr></thead><tbody>{products.map((product) => <tr key={product.name}><td><span className="product"><span className="product-dot" style={{ background: productColor(product.name) }} />{product.name}</span></td><td><code className="settings-forum-ids">{product.forums.map((forum) => forum.channelId).join(', ')}</code></td><td><span className={`status ${product.developerReview ? 'solved' : ''}`}>{enabled(product.developerReview)}</span></td><td><span className={`status ${product.documentation ? 'solved' : ''}`}>{enabled(product.documentation)}</span></td><td><div className="settings-user-types">{product.developerReviewUserTypes.length > 0 ? product.developerReviewUserTypes.map((userType) => <span className="metadata-badge" key={userType}>{userType}</span>) : 'Not configured'}</div></td></tr>)}</tbody></table><TablePagination total={products.length} /></div>
}

function IntegrationSettings({ settings }: { settings: SettingsSnapshot | null }) {
  const integrations = settings?.integrations
  return <><div className="configuration-list"><ConfigurationRow label="Ntfy paging" description="Delivers operational pages to subscribed on-call devices and receives acknowledgements." value={enabled(integrations?.pagingEnabled)} badge={integrations?.pagingEnabled} /><ConfigurationRow label="Ntfy server" description="Base URL used for page delivery and acknowledgement subscriptions." value={integrations?.pagingBaseUrl ?? 'Loading'} /><ConfigurationRow label="Paging duplicate cooldown" description="Prevents repeated delivery of the same page within this period." value={integrations ? `${integrations.pagingDuplicateCooldownMinutes} minutes` : 'Loading'} /><ConfigurationRow label="Paging response timeout" description="Time allowed for an on-call acknowledgement before a page expires." value={integrations ? `${integrations.pagingResponseTimeoutHours} hours` : 'Loading'} /><ConfigurationRow label="Documentation indexes" description="Product documentation sources configured for automatic synchronization." value={integrations ? `${integrations.documentationIndexes} configured` : 'Loading'} /><ConfigurationRow label="Discord logging" description="Configured destinations for startup, post creation, information, and errors." value={integrations ? `${integrations.loggingDestinations.length} destinations` : 'Loading'} /><ConfigurationRow label="SQLite" description="Stores durable bot state locally with ordered migration files and write-ahead logging." value={integrations?.sqliteConnected ? 'Connected' : 'Loading'} badge={integrations?.sqliteConnected} /></div>{integrations ? <section className="configuration-section"><h2 className="section-title">Logging destinations</h2><div className="configuration-list">{integrations.loggingDestinations.map((destination) => <ConfigurationRow key={destination.name} label={destination.name} description="Discord thread configured in the active environment JSON." value={destination.channelId} />)}</div></section> : null}</>
}

function enabled(value?: boolean) { return value === undefined ? 'Loading' : value ? 'Enabled' : 'Disabled' }
function productColor(product: string) { return product === 'Coolify' ? '#6b16ed' : 'var(--fg-dim)' }
