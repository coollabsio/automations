import { Activity, AlertTriangle, Edit, Plus, Settings, Shield, Trash } from 'reicon-react'
import { useState } from 'react'
import { ConfigurationRow } from '../../components/settings/ConfigurationRow'
import { TableToolbar } from '../../components/tables/TableToolbar'
import { moderationRules, type ModerationRule } from './moderationData'

type ModerationPageProps = { path: string; onNavigate: (path: string) => void }
type ModerationView = 'rules' | 'activity' | 'configuration'

const views: { id: ModerationView; path: string; label: string; icon: typeof Shield }[] = [
  { id: 'rules', path: '/moderation', label: 'Rules', icon: Shield },
  { id: 'activity', path: '/moderation/activity', label: 'Activity', icon: Activity },
  { id: 'configuration', path: '/moderation/configuration', label: 'Configuration', icon: Settings },
]

export function ModerationPage({ path, onNavigate }: ModerationPageProps) {
  const activeView = views.find((view) => view.path === path)?.id ?? 'rules'
  const [query, setQuery] = useState('')
  const normalizedQuery = query.trim().toLowerCase()
  const visibleRules = moderationRules.filter((rule) => !normalizedQuery || `${rule.name} ${rule.pattern} ${rule.reason} ${rule.status}`.toLowerCase().includes(normalizedQuery))
  const title = activeView === 'rules' ? 'Automated moderation' : activeView === 'activity' ? 'Moderation activity' : 'Moderation configuration'

  return <div className="secondary-workspace"><aside className="secondary-navigation"><nav className="secondary-menu" aria-label="Moderation pages"><div className="secondary-menu-title">Moderation</div>{views.map((view) => { const Icon = view.icon; return <a key={view.id} className={`secondary-menu-item${activeView === view.id ? ' active' : ''}`} href={view.path} aria-current={activeView === view.id ? 'page' : undefined} onClick={(event) => { event.preventDefault(); setQuery(''); onNavigate(view.path) }}><Icon size={18} /><span>{view.label}</span></a> })}</nav></aside><section className="secondary-page"><header className="page-header"><div><h1 className="page-title">{title}</h1><p className="page-description">{activeView === 'rules' ? 'Regex rules enforced against non-staff Discord messages' : activeView === 'activity' ? 'Members and messages affected by automated moderation rules' : 'Actions applied when an automated moderation rule matches'}</p></div>{activeView === 'rules' ? <button className="button destructive-button" type="button"><Plus size={15} />New rule</button> : null}</header>{activeView === 'rules' ? <RulesView query={query} setQuery={setQuery} rules={visibleRules} /> : activeView === 'activity' ? <ActivityView /> : <ConfigurationView />}</section></div>
}

function RulesView({ query, setQuery, rules }: { query: string; setQuery: (query: string) => void; rules: ModerationRule[] }) {
  return <><div className="warning-callout"><AlertTriangle size={17} /><p>Active matches time out the member for 12 hours and delete their messages from the previous five minutes. Test patterns carefully.</p></div><TableToolbar placeholder="Search moderation rules" query={query} onQueryChange={setQuery} filters={['All rules', 'Active', 'Paused']} /><div className="table-shell"><table className="posts-table moderation-table"><thead><tr><th>Name</th><th>State</th><th>Pattern</th><th>Reason</th><th>Matches</th><th>Actions</th></tr></thead><tbody>{rules.map((rule) => <tr key={rule.id}><td><div className="post-title">{rule.name}</div></td><td><span className={`status ${rule.status === 'Active' ? 'danger' : ''}`}>{rule.status}</span></td><td><code className="rule-pattern">{rule.pattern}</code></td><td><span className="rule-response">{rule.reason}</span></td><td><span className="metadata-badge">{rule.matches}</span></td><td><div className="row-actions"><button className="table-action" type="button" aria-label={`Edit ${rule.name}`} title="Edit rule"><Edit size={14} /></button><button className="table-action destructive-action" type="button" aria-label={`Delete ${rule.name}`} title="Delete rule"><Trash size={14} /></button></div></td></tr>)}</tbody></table><div className="table-footer"><span>Showing {rules.length} of {moderationRules.length}</span></div></div></>
}

function ActivityView() {
  return <><TableToolbar placeholder="Search moderation activity" filters={['All actions', 'Timed out', 'Messages deleted']} /><div className="table-shell"><table className="posts-table"><thead><tr><th>Rule</th><th>Member</th><th>Action</th><th>Reason</th><th>Occurred</th></tr></thead><tbody><tr><td><div className="post-title">Credential and token spam</div></td><td>SuspiciousUser</td><td><span className="status danger">Timed out</span></td><td>Potential credential exposure</td><td>Today at 7:18 AM</td></tr><tr><td><div className="post-title">Mass mention abuse</div></td><td>new-member</td><td><span className="status danger">Timed out</span></td><td>Repeated mass mentions</td><td>Yesterday at 10:42 PM</td></tr></tbody></table><div className="table-footer"><span>Showing 2 events</span></div></div></>
}

function ConfigurationView() {
  return <div className="configuration-list"><ConfigurationRow label="Staff exemption" description="Members with authorized team roles are excluded from automated moderation checks." value="Enabled" badge /><ConfigurationRow label="Timeout duration" description="Length of the communication timeout applied to a member after a rule matches." value="12 hours" /><ConfigurationRow label="Message cleanup window" description="Matching removes recent messages sent by that member during this period." value="5 minutes" /><ConfigurationRow label="Pattern matching" description="Moderation patterns inspect message text regardless of uppercase or lowercase characters." value="Case-insensitive" /></div>
}
