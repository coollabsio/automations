import { useState } from 'react'
import { Activity, Edit, MessageText, Plus, Settings, Trash } from 'reicon-react'
import { TableToolbar } from '../../components/tables/TableToolbar'
import { ConfigurationRow } from '../../components/settings/ConfigurationRow'
import { messageRules, type MessageRule } from './messageData'

type MessagesPageProps = { path: string; onNavigate: (path: string) => void }
type MessageView = 'rules' | 'activity' | 'configuration'

const views: { id: MessageView; path: string; label: string; icon: typeof MessageText }[] = [
  { id: 'rules', path: '/messages', label: 'Autoresponses', icon: MessageText },
  { id: 'activity', path: '/messages/activity', label: 'Activity', icon: Activity },
  { id: 'configuration', path: '/messages/configuration', label: 'Configuration', icon: Settings },
]

export function MessagesPage({ path, onNavigate }: MessagesPageProps) {
  const activeView = views.find((view) => view.path === path)?.id ?? 'rules'
  const [query, setQuery] = useState('')
  const normalizedQuery = query.trim().toLowerCase()
  const visibleRules = messageRules.filter((rule) => !normalizedQuery || `${rule.name} ${rule.pattern} ${rule.response} ${rule.status}`.toLowerCase().includes(normalizedQuery))
  const title = activeView === 'rules' ? 'Automated messages' : activeView === 'activity' ? 'Message activity' : 'Message configuration'

  return <div className="secondary-workspace"><aside className="secondary-navigation"><nav className="secondary-menu" aria-label="Automated message pages"><div className="secondary-menu-title">Messages</div>{views.map((view) => { const Icon = view.icon; return <a key={view.id} className={`secondary-menu-item${activeView === view.id ? ' active' : ''}`} href={view.path} aria-current={activeView === view.id ? 'page' : undefined} onClick={(event) => { event.preventDefault(); setQuery(''); onNavigate(view.path) }}><Icon size={18} /><span>{view.label}</span></a> })}</nav></aside><section className="secondary-page"><header className="page-header"><div><h1 className="page-title">{title}</h1><p className="page-description">{activeView === 'rules' ? 'Regex-triggered Discord replies with per-user channel cooldowns' : activeView === 'activity' ? 'Recent automated replies and rule matches' : 'Default behavior for automated Discord messages'}</p></div>{activeView === 'rules' ? <button className="button" type="button"><Plus size={15} />New autoresponse</button> : null}</header>{activeView === 'rules' ? <RulesView query={query} setQuery={setQuery} rules={visibleRules} /> : activeView === 'activity' ? <ActivityView /> : <ConfigurationView />}</section></div>
}

function RulesView({ query, setQuery, rules }: { query: string; setQuery: (query: string) => void; rules: MessageRule[] }) {
  return <><TableToolbar placeholder="Search autoresponses" query={query} onQueryChange={setQuery} filters={['All rules', 'Active', 'Paused']} /><div className="table-shell"><table className="posts-table messages-table"><thead><tr><th>Name</th><th>State</th><th>Pattern</th><th>Response</th><th>Cooldown</th><th>Matches</th><th>Actions</th></tr></thead><tbody>{rules.map((rule) => <tr key={rule.id}><td><div className="post-title">{rule.name}</div></td><td><span className={`status ${rule.status === 'Active' ? 'solved' : ''}`}>{rule.status}</span></td><td><code className="rule-pattern">{rule.pattern}</code></td><td><span className="rule-response">{rule.response}</span></td><td>{rule.cooldown}</td><td><span className="metadata-badge">{rule.matches}</span></td><td><div className="row-actions"><button className="table-action" type="button" aria-label={`Edit ${rule.name}`} title="Edit autoresponse"><Edit size={14} /></button><button className="table-action destructive-action" type="button" aria-label={`Delete ${rule.name}`} title="Delete autoresponse"><Trash size={14} /></button></div></td></tr>)}</tbody></table><div className="table-footer"><span>Showing {rules.length} of {messageRules.length}</span></div></div></>
}

function ActivityView() {
  return <><TableToolbar placeholder="Search message activity" filters={['All results', 'Sent', 'Cooldown']} /><div className="table-shell"><table className="posts-table"><thead><tr><th>Rule</th><th>Member</th><th>Channel</th><th>Result</th><th>Sent</th></tr></thead><tbody><tr><td><div className="post-title">Installation help</div></td><td>Mia Chen</td><td>#general</td><td><span className="status solved">Sent</span></td><td>Today at 9:14 AM</td></tr><tr><td><div className="post-title">Cloud status</div></td><td>Alex Rivers</td><td>#cloud</td><td><span className="status solved">Sent</span></td><td>Yesterday at 6:42 PM</td></tr><tr><td><div className="post-title">Installation help</div></td><td>Noah Kim</td><td>#general</td><td><span className="status">Cooldown</span></td><td>Yesterday at 4:05 PM</td></tr></tbody></table><div className="table-footer"><span>Showing 3 events</span></div></div></>
}

function ConfigurationView() {
  return <div className="configuration-list"><ConfigurationRow label="Automated messages" description="Controls whether configured regex rules can send replies in Discord channels." value="Enabled" badge /><ConfigurationRow label="Matching" description="Patterns match message text regardless of uppercase or lowercase characters." value="Case-insensitive" /><ConfigurationRow label="Mention variable" description="Insert this variable into a response to mention the member who triggered the rule." value="${usermention}" /><ConfigurationRow label="Cooldown scope" description="Limits repeated replies independently for each member in each channel." value="Per member and channel" /></div>
}
