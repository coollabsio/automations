import { useEffect, useState } from 'react'
import { AppShell } from './components/layout/AppShell'
import { DeveloperReviewsPage } from './features/developer-reviews/DeveloperReviewsPage'
import { DatabasePage } from './features/database/DatabasePage'
import { CommandsPage } from './features/commands/CommandsPage'
import { ContributorsPage } from './features/contributors/ContributorsPage'
import { KnowledgeBasePage } from './features/knowledge-base/KnowledgeBasePage'
import { HoneypotPage } from './features/honeypot/HoneypotPage'
import { LogsPage } from './features/activity-logs/LogsPage'
import { MessagesPage } from './features/messages/MessagesPage'
import { MembersPage } from './features/members/MembersPage'
import { ModerationPage } from './features/moderation/ModerationPage'
import { ModmailPage } from './features/modmail/ModmailPage'
import { SettingsPage } from './features/settings/SettingsPage'
import { SensitiveScannerPage } from './features/sensitive-scanner/SensitiveScannerPage'
import { SelfRolesPage } from './features/self-roles/SelfRolesPage'
import { OverviewPage } from './features/overview/OverviewPage'
import { StatsPage } from './features/stats/StatsPage'
import { PagingPage } from './features/paging/PagingPage'
import { PostsPage } from './features/posts/PostsPage'
import { PostDetailsPage } from './features/posts/PostDetailsPage'
import { WorkflowsPage } from './features/workflows/WorkflowsPage'
import { VerificationPage } from './features/verification/VerificationPage'
import { AuthScreen, type AuthSession } from './features/auth/AuthScreen'
import { AccessPage } from './features/access/AccessPage'
import './App.css'

function App() {
  const [auth, setAuth] = useState<AuthSession | null>(null)
  const [sidebarOpen, setSidebarOpen] = useState(false)
  const [path, setPath] = useState(dashboardPath())

  useEffect(() => {
    const updatePath = () => setPath(dashboardPath())
    window.addEventListener('popstate', updatePath)
    return () => window.removeEventListener('popstate', updatePath)
  }, [])

  useEffect(() => {
    let active = true
    void fetch('/api/auth/session')
      .then((response) => response.ok ? response.json() : Promise.reject())
      .then((session: AuthSession) => { if (active) setAuth(session) })
      .catch(() => { if (active) setAuth({ enabled: true, authenticated: false, user: null }) })
    return () => { active = false }
  }, [])

  if (auth === null) return <main className="auth-page"><div className="auth-loading">Loading Coolbot…</div></main>
  if (auth.enabled && !auth.authenticated) {
    return <AuthScreen error={new URLSearchParams(window.location.search).get('auth_error')} />
  }

  async function logout() {
    await fetch('/api/auth/logout', { method: 'POST' })
    window.location.assign('/dashboard/')
  }

  function navigate(nextPath: string) {
    window.history.pushState({}, '', `/dashboard${nextPath === '/' ? '/' : nextPath}`)
    setPath(nextPath)
    setSidebarOpen(false)
  }

  const isDeveloperReviews = path.startsWith('/developer-reviews')
  const isWorkflows = path.startsWith('/workflows')
  const isKnowledgeBase = path.startsWith('/knowledge-base')
  const isPaging = path.startsWith('/paging')
  const isLogs = path.startsWith('/logs')
  const isMessages = path.startsWith('/messages')
  const isModeration = path.startsWith('/moderation')
  const isModmail = path.startsWith('/modmail')
  const isSensitiveScanner = path.startsWith('/sensitive-scanner')
  const isSelfRoles = path.startsWith('/self-roles')
  const isSettings = path.startsWith('/settings')
  const isPosts = path.startsWith('/posts')
  const postId = path.startsWith('/posts/') ? path.slice('/posts/'.length) : null
  const isStats = path === '/stats'
  const isCommands = path === '/commands'
  const isDatabase = path.startsWith('/database')
  const isHoneypot = path.startsWith('/honeypot')
  const isVerification = path.startsWith('/verification')
  const isMembers = path === '/members'
  const isContributors = path.startsWith('/contributors')
  const isAccess = path.startsWith('/access')
  const activePage = isDeveloperReviews ? 'Developer reviews' : isWorkflows ? 'Workflows' : isKnowledgeBase ? 'Knowledge base' : isPaging ? 'Paging' : isLogs ? 'Logs' : isMessages ? 'Messages' : isModeration ? 'Moderation' : isSensitiveScanner ? 'Sensitive scanner' : isModmail ? 'Modmail' : isHoneypot ? 'Honeypot' : isVerification ? 'Verification' : isSelfRoles ? 'Self roles' : isSettings ? 'Configuration' : isStats ? 'Stats' : isCommands ? 'Commands' : isDatabase ? 'Database' : isMembers ? 'Members' : isContributors ? 'Contributors' : isAccess ? 'Access' : isPosts ? 'Posts' : 'Overview'

  return (
    <AppShell path={path} activePage={activePage} sidebarOpen={sidebarOpen} onSidebarOpenChange={setSidebarOpen} onNavigate={navigate} user={auth.user} onLogout={logout}>
      {isAccess ? <AccessPage path={path} onNavigate={navigate} /> : isDeveloperReviews ? <DeveloperReviewsPage path={path} onNavigate={navigate} /> : isWorkflows ? <WorkflowsPage path={path} onNavigate={navigate} /> : isKnowledgeBase ? <KnowledgeBasePage path={path} onNavigate={navigate} /> : isPaging ? <PagingPage path={path} onNavigate={navigate} /> : isLogs ? <LogsPage path={path} onNavigate={navigate} /> : isMessages ? <MessagesPage path={path} onNavigate={navigate} /> : isModeration ? <ModerationPage path={path} onNavigate={navigate} /> : isSensitiveScanner ? <SensitiveScannerPage path={path} onNavigate={navigate} /> : isModmail ? <ModmailPage path={path} onNavigate={navigate} /> : isHoneypot ? <HoneypotPage path={path} onNavigate={navigate} /> : isVerification ? <VerificationPage path={path} onNavigate={navigate} /> : isSelfRoles ? <SelfRolesPage path={path} onNavigate={navigate} /> : isSettings ? <SettingsPage path={path} onNavigate={navigate} /> : isStats ? <StatsPage /> : isCommands ? <CommandsPage /> : isDatabase ? <DatabasePage path={path} onNavigate={navigate} /> : isMembers ? <MembersPage /> : isContributors ? <ContributorsPage path={path} onNavigate={navigate} /> : postId ? <PostDetailsPage postId={postId} onNavigate={navigate} /> : isPosts ? <PostsPage onNavigate={navigate} /> : <OverviewPage userName={auth.user?.displayName} onNavigate={navigate} />}
    </AppShell>
  )
}

function dashboardPath() {
  const path = window.location.pathname
  if (path === '/dashboard' || path === '/dashboard/') return '/'
  return path.startsWith('/dashboard/') ? path.slice('/dashboard'.length) : path
}

export default App
