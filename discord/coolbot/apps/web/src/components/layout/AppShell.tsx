import { useState, type ReactNode } from 'react'
import { ChevronDown, Menu, MessageText, Search, SidebarLeft } from 'reicon-react'

type AppShellProps = {
  children: ReactNode
  sidebarOpen: boolean
  onSidebarOpenChange: (open: boolean) => void
}

export function AppShell({ children, sidebarOpen, onSidebarOpenChange }: AppShellProps) {
  const [collapsed, setCollapsed] = useState(false)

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
          <div className="nav-section">Support</div>
          <a className="nav-item active" href="/" aria-current="page" title="Posts">
            <MessageText size={18} weight="Filled" />
            <span className="sidebar-label">Posts</span>
          </a>
        </nav>

        <div className="sidebar-footer">
          <button className="account-switcher" type="button" title="Coolify Team">
            <span className="account-avatar">C</span>
            <span className="account-name sidebar-label">Coolify Team</span>
            <ChevronDown className="sidebar-label account-chevron" size={14} />
          </button>
          <button className="collapse-button" type="button" title="Toggle sidebar" aria-label="Toggle sidebar" onClick={() => setCollapsed((value) => !value)}>
            <SidebarLeft size={18} />
          </button>
        </div>
      </aside>

      <main className="main">
        <header className="topbar">
          <button className="topbar-menu" type="button" aria-label="Open navigation" onClick={() => onSidebarOpenChange(true)}><Menu size={18} /></button>
          <span>Support</span><span className="breadcrumb-divider">/</span><strong>Posts</strong>
        </header>
        <div className="main-content">{children}</div>
      </main>
    </div>
  )
}
