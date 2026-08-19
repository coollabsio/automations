import { useState } from 'react'
import { Clock, Trash, Users } from 'reicon-react'
import { ConfirmDialog } from '../../components/ConfirmDialog'
import { TablePagination } from '../../components/tables/TablePagination'
import { TableToolbar } from '../../components/tables/TableToolbar'
import { usePagination } from '../../components/tables/usePagination'
import { revokeAccessSession, revokeUserSessions, useAccess, type AccessSession, type AccessUser } from './useAccess'

type Props = { path: string; onNavigate: (path: string) => void }
type PendingAction = { kind: 'session' | 'user'; id: string; label: string }
const views = [{ id: 'users', path: '/access', label: 'Users', icon: Users }, { id: 'sessions', path: '/access/sessions', label: 'Sessions', icon: Clock }] as const

export function AccessPage({ path, onNavigate }: Props) {
  const active = path === '/access/sessions' ? 'sessions' : 'users'
  const { data, refresh } = useAccess()
  const [query, setQuery] = useState('')
  const [pending, setPending] = useState<PendingAction | null>(null)
  const [busy, setBusy] = useState(false)
  const [toast, setToast] = useState<string | null>(null)
  const normalized = query.trim().toLowerCase()
  const users = (data?.users ?? []).filter((user) => !normalized || `${user.displayName} ${user.id}`.toLowerCase().includes(normalized))
  const sessions = (data?.sessions ?? []).filter((session) => !normalized || `${session.displayName} ${session.userId}`.toLowerCase().includes(normalized))
  const userPage = usePagination(users)
  const sessionPage = usePagination(sessions)

  async function revoke() {
    if (!pending) return
    setBusy(true)
    try {
      if (pending.kind === 'session') await revokeAccessSession(pending.id)
      else await revokeUserSessions(pending.id)
      await refresh()
      setToast(pending.kind === 'session' ? 'Session revoked.' : 'User sessions revoked.')
      setPending(null)
      window.setTimeout(() => setToast(null), 3_000)
    } catch (error) {
      setToast(error instanceof Error ? error.message : 'The action could not be completed.')
    } finally {
      setBusy(false)
    }
  }

  return <div className="secondary-workspace">
    {toast ? <div className="dashboard-toast" role="status">{toast}</div> : null}
    {pending ? <ConfirmDialog title={pending.kind === 'session' ? 'Revoke session?' : 'Revoke all user sessions?'} description={pending.kind === 'session' ? `${pending.label} will be signed out on that browser or device.` : `${pending.label} will be signed out on every other browser and device.`} confirmLabel={pending.kind === 'session' ? 'Revoke session' : 'Revoke sessions'} busy={busy} onCancel={() => setPending(null)} onConfirm={() => void revoke()} /> : null}
    <aside className="secondary-navigation"><nav className="secondary-menu" aria-label="Dashboard access pages"><div className="secondary-menu-title">Access</div>{views.map((view) => { const Icon = view.icon; return <a key={view.id} className={`secondary-menu-item${active === view.id ? ' active' : ''}`} href={view.path} aria-current={active === view.id ? 'page' : undefined} onClick={(event) => { event.preventDefault(); setQuery(''); onNavigate(view.path) }}><Icon size={18} /><span>{view.label}</span></a> })}</nav></aside>
    <section className="secondary-page"><header className="page-header"><div><h1 className="page-title">{active === 'users' ? 'Dashboard users' : 'Active sessions'}</h1><p className="page-description">{active === 'users' ? 'Discord accounts explicitly allowed to access the dashboard' : 'Authenticated browsers and devices with access to Coolbot'}</p></div></header><TableToolbar placeholder={active === 'users' ? 'Search users' : 'Search sessions'} query={query} onQueryChange={setQuery} filters={active === 'users' ? ['All users'] : ['All sessions']} sorts={active === 'users' ? ['Name'] : ['Recently active']} />{active === 'users' ? <UsersTable rows={userPage.items} pagination={userPage.pagination} onRevoke={(user) => setPending({ kind: 'user', id: user.id, label: user.displayName })} /> : <SessionsTable rows={sessionPage.items} pagination={sessionPage.pagination} onRevoke={(session) => setPending({ kind: 'session', id: session.id, label: session.displayName })} />}</section>
  </div>
}

function UsersTable({ rows, pagination, onRevoke }: { rows: AccessUser[]; pagination: ReturnType<typeof usePagination<AccessUser>>['pagination']; onRevoke: (user: AccessUser) => void }) {
  return <div className="table-shell"><table className="posts-table access-users-table"><thead><tr><th>User</th><th>Discord ID</th><th>Active sessions</th><th>Actions</th></tr></thead><tbody>{rows.map((user) => <tr key={user.id}><td><User user={user} /></td><td><code className="database-object-name">{user.id}</code></td><td>{user.activeSessions.toLocaleString()}</td><td><button className="table-action destructive-action" type="button" disabled={user.activeSessions === 0} title="Revoke all sessions" aria-label={`Revoke all sessions for ${user.displayName}`} onClick={() => onRevoke(user)}><Trash size={14} /></button></td></tr>)}</tbody></table><TablePagination {...pagination} /></div>
}

function SessionsTable({ rows, pagination, onRevoke }: { rows: AccessSession[]; pagination: ReturnType<typeof usePagination<AccessSession>>['pagination']; onRevoke: (session: AccessSession) => void }) {
  return <div className="table-shell"><table className="posts-table access-sessions-table"><thead><tr><th>User</th><th>Created</th><th>Last active</th><th>Expires</th><th>State</th><th>Actions</th></tr></thead><tbody>{rows.map((session) => <tr key={session.id}><td><User user={session} /></td><td>{formatTime(session.createdAt)}</td><td>{formatTime(session.lastSeenAt)}</td><td>{formatTime(session.expiresAt)}</td><td><span className={`status ${session.current ? 'solved' : 'open'}`}>{session.current ? 'Current' : 'Active'}</span></td><td><button className="table-action destructive-action" type="button" disabled={session.current} title={session.current ? 'Use Log out for this session' : 'Revoke session'} aria-label={`Revoke session for ${session.displayName}`} onClick={() => onRevoke(session)}><Trash size={14} /></button></td></tr>)}</tbody></table><TablePagination {...pagination} /></div>
}

function User({ user }: { user: { displayName: string; avatarUrl: string | null } }) { return <div className="owner"><img loading="lazy" className="owner-avatar" src={user.avatarUrl ?? 'https://cdn.discordapp.com/embed/avatars/0.png'} alt="" />{user.displayName}</div> }
function formatTime(timestamp: number) { return new Intl.DateTimeFormat('en-US', { month: 'short', day: 'numeric', year: 'numeric', hour: 'numeric', minute: '2-digit' }).format(timestamp * 1_000) }
