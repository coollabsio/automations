import type { ReactNode } from 'react'
import { Cpu, MessageText, X } from 'reicon-react'

type AppShellProps = {
  children: ReactNode
  sidebarOpen: boolean
  onSidebarOpenChange: (open: boolean) => void
}

export function AppShell({ children, sidebarOpen, onSidebarOpenChange }: AppShellProps) {
  return (
    <div className="app-shell">
      {sidebarOpen ? (
        <button className="sidebar-backdrop" type="button" aria-label="Close navigation" onClick={() => onSidebarOpenChange(false)} />
      ) : null}

      <aside className={`sidebar${sidebarOpen ? ' open' : ''}`}>
        <div className="sidebar-header">
          <div className="brand-mark"><Cpu size={19} weight="Filled" /></div>
          <div>
            <div className="brand-name">Coolbot</div>
            <div className="brand-version">Community operations</div>
          </div>
          <button className="icon-button mobile-close" type="button" aria-label="Close navigation" onClick={() => onSidebarOpenChange(false)}>
            <X size={17} />
          </button>
        </div>

        <nav className="sidebar-nav" aria-label="Main navigation">
          <div className="nav-section">Support</div>
          <a className="nav-item active" href="/" aria-current="page">
            <MessageText size={18} weight="Filled" />
            <span>Posts</span>
          </a>
        </nav>

        <div className="sidebar-footer">
          <div className="bot-avatar"><Cpu size={16} weight="Filled" /></div>
          <div className="bot-meta">
            <div className="bot-name">Coolbot</div>
            <div className="bot-state"><span className="online-dot" />Connected to Discord</div>
          </div>
        </div>
      </aside>

      <main className="main">{children}</main>
    </div>
  )
}
