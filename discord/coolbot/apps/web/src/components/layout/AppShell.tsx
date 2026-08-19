import { useRef, useState, type ReactNode } from 'react'
import { useCloseDropdowns } from '../tables/useCloseDropdowns'
import { Activity, Alarm, Bolt, BookOpen, Bug, ChevronDown, CodeSquare, Database, EnvelopeRight, FileText, Home, Logout, Menu, MessageText, Search, Send, Settings, Shield, ShieldCheck, SidebarLeft, SlashSquare, GemSparkle, UserTag, Users } from 'reicon-react'
import type { AuthUser } from '../../features/auth/AuthScreen'

const pageDestinations = [
  { label: 'Overview', path: '/' },
  { label: 'Posts', path: '/posts' },
  { label: 'Developer reviews', path: '/developer-reviews' },
  { label: 'Workflows', path: '/workflows' },
  { label: 'Knowledge base', path: '/knowledge-base' },
  { label: 'Messages', path: '/messages' },
  { label: 'Moderation', path: '/moderation' },
  { label: 'Sensitive scanner', path: '/sensitive-scanner' },
  { label: 'Modmail', path: '/modmail' },
  { label: 'Honeypot', path: '/honeypot' },
  { label: 'Verification', path: '/verification' },
  { label: 'Self roles', path: '/self-roles' },
  { label: 'Members', path: '/members' },
  { label: 'Contributors', path: '/contributors' },
  { label: 'Paging', path: '/paging' },
  { label: 'Configuration', path: '/settings' },
  { label: 'Stats', path: '/stats' },
  { label: 'Commands', path: '/commands' },
  { label: 'Logs', path: '/logs' },
  { label: 'Database', path: '/database' },
  { label: 'Access', path: '/access' },
] as const

type AppShellProps = {
  children: ReactNode
  path: string
  activePage: 'Overview' | 'Posts' | 'Developer reviews' | 'Workflows' | 'Knowledge base' | 'Paging' | 'Logs' | 'Messages' | 'Moderation' | 'Sensitive scanner' | 'Modmail' | 'Honeypot' | 'Verification' | 'Self roles' | 'Members' | 'Contributors' | 'Configuration' | 'Stats' | 'Commands' | 'Database' | 'Access'
  sidebarOpen: boolean
  onSidebarOpenChange: (open: boolean) => void
  onNavigate: (path: string) => void
  user: AuthUser | null
  onLogout: () => void
}

export function AppShell({ children, path, activePage, sidebarOpen, onSidebarOpenChange, onNavigate, user, onLogout }: AppShellProps) {
  const [collapsed, setCollapsed] = useState(false)
  const breadcrumbMenu = useRef<HTMLDetailsElement>(null)
  const accountMenu = useRef<HTMLDetailsElement>(null)
  useCloseDropdowns(breadcrumbMenu, accountMenu)
  const secondaryPage = secondaryBreadcrumb(path)

  return (
    <div className={`app-shell${collapsed ? ' sidebar-collapsed' : ''}`}>
      {sidebarOpen ? (
        <button className="sidebar-backdrop" type="button" aria-label="Close navigation" onClick={() => onSidebarOpenChange(false)} />
      ) : null}

      <aside className={`sidebar${sidebarOpen ? ' open' : ''}`}>
        <div className="sidebar-header">
          <div className="brand-lockup">
            <div className="brand-name">Coolbot</div>
            <div className="brand-version">v5.0.0</div>
          </div>
        </div>

        <nav className="sidebar-nav" aria-label="Main navigation">
          <button className="sidebar-search" type="button" title="Search">
            <span><Search size={17} /><span className="sidebar-label">Search</span></span>
            <kbd className="sidebar-label">⌘K</kbd>
          </button>
          <a className={`nav-item nav-overview${activePage === 'Overview' ? ' active' : ''}`} href="/" aria-current={activePage === 'Overview' ? 'page' : undefined} title="Overview" onClick={(event) => { event.preventDefault(); onNavigate('/') }}>
            <Home size={18} />
            <span className="sidebar-label">Overview</span>
          </a>
          <div className="nav-section">Support</div>
          <a className={`nav-item${activePage === 'Posts' ? ' active' : ''}`} href="/posts" aria-current={activePage === 'Posts' ? 'page' : undefined} title="Posts" onClick={(event) => { event.preventDefault(); onNavigate('/posts') }}>
            <MessageText size={18} />
            <span className="sidebar-label">Posts</span>
          </a>
          <a className={`nav-item${activePage === 'Developer reviews' ? ' active' : ''}`} href="/developer-reviews" aria-current={activePage === 'Developer reviews' ? 'page' : undefined} title="Developer reviews" onClick={(event) => { event.preventDefault(); onNavigate('/developer-reviews') }}>
            <CodeSquare size={18} />
            <span className="sidebar-label">Developer reviews</span>
          </a>
          <a className={`nav-item${activePage === 'Workflows' ? ' active' : ''}`} href="/workflows" aria-current={activePage === 'Workflows' ? 'page' : undefined} title="Workflows" onClick={(event) => { event.preventDefault(); onNavigate('/workflows') }}>
            <Bolt size={18} />
            <span className="sidebar-label">Workflows</span>
          </a>
          <a className={`nav-item${activePage === 'Knowledge base' ? ' active' : ''}`} href="/knowledge-base" aria-current={activePage === 'Knowledge base' ? 'page' : undefined} title="Knowledge base" onClick={(event) => { event.preventDefault(); onNavigate('/knowledge-base') }}>
            <BookOpen size={18} />
            <span className="sidebar-label">Knowledge base</span>
          </a>
          <div className="nav-section">Automation</div>
          <a className={`nav-item${activePage === 'Messages' ? ' active' : ''}`} href="/messages" aria-current={activePage === 'Messages' ? 'page' : undefined} title="Messages" onClick={(event) => { event.preventDefault(); onNavigate('/messages') }}>
            <Send size={18} />
            <span className="sidebar-label">Messages</span>
          </a>
          <a className={`nav-item${activePage === 'Moderation' ? ' active' : ''}`} href="/moderation" aria-current={activePage === 'Moderation' ? 'page' : undefined} title="Moderation" onClick={(event) => { event.preventDefault(); onNavigate('/moderation') }}>
            <Shield size={18} />
            <span className="sidebar-label">Moderation</span>
          </a>
          <a className={`nav-item${activePage === 'Sensitive scanner' ? ' active' : ''}`} href="/sensitive-scanner" aria-current={activePage === 'Sensitive scanner' ? 'page' : undefined} title="Sensitive scanner" onClick={(event) => { event.preventDefault(); onNavigate('/sensitive-scanner') }}>
            <ShieldCheck size={18} />
            <span className="sidebar-label">Sensitive scanner</span>
          </a>
          <a className={`nav-item${activePage === 'Modmail' ? ' active' : ''}`} href="/modmail" aria-current={activePage === 'Modmail' ? 'page' : undefined} title="Modmail" onClick={(event) => { event.preventDefault(); onNavigate('/modmail') }}>
            <EnvelopeRight size={18} />
            <span className="sidebar-label">Modmail</span>
          </a>
          <a className={`nav-item${activePage === 'Honeypot' ? ' active' : ''}`} href="/honeypot" aria-current={activePage === 'Honeypot' ? 'page' : undefined} title="Honeypot" onClick={(event) => { event.preventDefault(); onNavigate('/honeypot') }}>
            <Bug size={18} />
            <span className="sidebar-label">Honeypot</span>
          </a>
          <a className={`nav-item${activePage === 'Verification' ? ' active' : ''}`} href="/verification" aria-current={activePage === 'Verification' ? 'page' : undefined} title="Verification" onClick={(event) => { event.preventDefault(); onNavigate('/verification') }}>
            <ShieldCheck size={18} />
            <span className="sidebar-label">Verification</span>
          </a>
          <div className="nav-section">Community</div>
          <a className={`nav-item${activePage === 'Self roles' ? ' active' : ''}`} href="/self-roles" aria-current={activePage === 'Self roles' ? 'page' : undefined} title="Self roles" onClick={(event) => { event.preventDefault(); onNavigate('/self-roles') }}>
            <UserTag size={18} />
            <span className="sidebar-label">Self roles</span>
          </a>
          <a className={`nav-item${activePage === 'Members' ? ' active' : ''}`} href="/members" aria-current={activePage === 'Members' ? 'page' : undefined} title="Members" onClick={(event) => { event.preventDefault(); onNavigate('/members') }}>
            <Users size={18} />
            <span className="sidebar-label">Members</span>
          </a>
          <a className={`nav-item${activePage === 'Contributors' ? ' active' : ''}`} href="/contributors" aria-current={activePage === 'Contributors' ? 'page' : undefined} title="Contributors" onClick={(event) => { event.preventDefault(); onNavigate('/contributors') }}>
            <GemSparkle size={18} />
            <span className="sidebar-label">Contributors</span>
          </a>
          <div className="nav-section">Operations</div>
          <a className={`nav-item${activePage === 'Paging' ? ' active' : ''}`} href="/paging" aria-current={activePage === 'Paging' ? 'page' : undefined} title="Paging" onClick={(event) => { event.preventDefault(); onNavigate('/paging') }}>
            <Alarm size={18} />
            <span className="sidebar-label">Paging</span>
          </a>
          <div className="nav-section">Bot</div>
          <a className={`nav-item${activePage === 'Configuration' ? ' active' : ''}`} href="/settings" aria-current={activePage === 'Configuration' ? 'page' : undefined} title="Configuration" onClick={(event) => { event.preventDefault(); onNavigate('/settings') }}>
            <Settings size={18} />
            <span className="sidebar-label">Configuration</span>
          </a>
          <a className={`nav-item${activePage === 'Stats' ? ' active' : ''}`} href="/stats" aria-current={activePage === 'Stats' ? 'page' : undefined} title="Stats" onClick={(event) => { event.preventDefault(); onNavigate('/stats') }}>
            <Activity size={18} />
            <span className="sidebar-label">Stats</span>
          </a>
          <a className={`nav-item${activePage === 'Commands' ? ' active' : ''}`} href="/commands" aria-current={activePage === 'Commands' ? 'page' : undefined} title="Commands" onClick={(event) => { event.preventDefault(); onNavigate('/commands') }}>
            <SlashSquare size={18} />
            <span className="sidebar-label">Commands</span>
          </a>
          <a className={`nav-item${activePage === 'Logs' ? ' active' : ''}`} href="/logs" aria-current={activePage === 'Logs' ? 'page' : undefined} title="Logs" onClick={(event) => { event.preventDefault(); onNavigate('/logs') }}>
            <FileText size={18} />
            <span className="sidebar-label">Logs</span>
          </a>
          <div className="nav-section">Administration</div>
          <a className={`nav-item${activePage === 'Access' ? ' active' : ''}`} href="/access" aria-current={activePage === 'Access' ? 'page' : undefined} title="Access" onClick={(event) => { event.preventDefault(); onNavigate('/access') }}>
            <Users size={18} />
            <span className="sidebar-label">Access</span>
          </a>
          <a className={`nav-item${activePage === 'Database' ? ' active' : ''}`} href="/database" aria-current={activePage === 'Database' ? 'page' : undefined} title="Database" onClick={(event) => { event.preventDefault(); onNavigate('/database') }}>
            <Database size={18} />
            <span className="sidebar-label">Database</span>
          </a>
        </nav>

        <div className="sidebar-footer">
          <details className="account-menu" ref={accountMenu}>
            <summary className="account-switcher" title={user?.displayName ?? 'Development'}>
              {user?.avatarUrl ? <img loading="lazy" className="account-avatar" src={user.avatarUrl} alt="" /> : <span className="account-avatar account-avatar-fallback">C</span>}
              <span className="account-name sidebar-label">{user?.displayName ?? 'Development'}</span>
              <ChevronDown className="sidebar-label account-chevron" size={14} />
            </summary>
            <div className="account-panel">
              <div className="account-panel-name">{user?.displayName ?? 'Authentication disabled'}</div>
              {user ? <><div className="account-panel-divider" /><button type="button" onClick={onLogout}><Logout size={16} />Log out</button></> : null}
            </div>
          </details>
          <button className="collapse-button" type="button" title="Toggle sidebar" aria-label="Toggle sidebar" onClick={() => setCollapsed((value) => !value)}>
            <SidebarLeft size={18} />
          </button>
        </div>
      </aside>

      <main className="main">
        <header className="topbar">
          <button className="topbar-menu" type="button" aria-label="Open navigation" onClick={() => onSidebarOpenChange(true)}><Menu size={18} /></button>
          <details className="dropdown breadcrumb-switcher" ref={breadcrumbMenu}>
            <summary title="Switch page"><strong>{activePage}</strong><BreadcrumbChevron /></summary>
            <div className="listbox-panel breadcrumb-panel"><div className="dropdown-label">Pages</div>{pageDestinations.map((page) => <a key={page.path} className={`listbox-option${page.label === activePage ? ' active' : ''}`} href={page.path} onClick={(event) => { event.preventDefault(); breadcrumbMenu.current?.removeAttribute('open'); onNavigate(page.path) }}>{page.label}</a>)}</div>
          </details>
          {secondaryPage ? <><span className="breadcrumb-divider">/</span><strong className="breadcrumb-secondary">{secondaryPage}</strong></> : null}
        </header>
        <div className="main-content">{children}</div>
      </main>
    </div>
  )
}

function BreadcrumbChevron() {
  return <svg aria-hidden="true" viewBox="0 0 24 24" fill="none"><path d="m8 9 4-4 4 4m0 6-4 4-4-4" stroke="currentColor" strokeWidth="1.6" strokeLinecap="round" strokeLinejoin="round" /></svg>
}


const secondaryRoots = [
  { path: '/workflows', defaultLabel: 'Scheduled closures' },
  { path: '/knowledge-base', defaultLabel: 'Entries' },
  { path: '/paging', defaultLabel: 'Pages' },
  { path: '/logs', defaultLabel: 'All activity' },
  { path: '/messages', defaultLabel: 'Autoresponses' },
  { path: '/moderation', defaultLabel: 'Rules' },
  { path: '/honeypot', defaultLabel: 'Overview' },
  { path: '/verification', defaultLabel: 'Overview' },
  { path: '/modmail', defaultLabel: 'Overview' },
  { path: '/sensitive-scanner', defaultLabel: 'Overview' },
  { path: '/settings', defaultLabel: 'General' },
  { path: '/contributors', defaultLabel: 'Overview' },
  { path: '/database', defaultLabel: 'Overview' },
  { path: '/access', defaultLabel: 'Users' },
] as const

function secondaryBreadcrumb(path: string) {
  const root = secondaryRoots.find((candidate) => path === candidate.path || path.startsWith(`${candidate.path}/`))
  if (!root || path === root.path) return root?.defaultLabel ?? null
  const segment = path.slice(root.path.length + 1).split('/')[0]
  if (segment === 'people') return 'Contributors'
  return segment.split('-').map((word) => `${word.charAt(0).toUpperCase()}${word.slice(1)}`).join(' ')
}
