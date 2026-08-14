import { useEffect, useState } from 'react'
import { AppShell } from './components/layout/AppShell'
import { DeveloperReviewsPage } from './features/developer-reviews/DeveloperReviewsPage'
import { PostsPage } from './features/posts/PostsPage'
import { WorkflowsPage } from './features/workflows/WorkflowsPage'
import './App.css'

function App() {
  const [sidebarOpen, setSidebarOpen] = useState(false)
  const [path, setPath] = useState(window.location.pathname)

  useEffect(() => {
    const updatePath = () => setPath(window.location.pathname)
    window.addEventListener('popstate', updatePath)
    return () => window.removeEventListener('popstate', updatePath)
  }, [])

  function navigate(nextPath: string) {
    window.history.pushState({}, '', nextPath)
    setPath(nextPath)
    setSidebarOpen(false)
  }

  const isDeveloperReviews = path === '/developer-reviews'
  const isWorkflows = path.startsWith('/workflows')
  const activePage = isDeveloperReviews ? 'Developer reviews' : isWorkflows ? 'Workflows' : 'Posts'

  return (
    <AppShell activePage={activePage} sidebarOpen={sidebarOpen} onSidebarOpenChange={setSidebarOpen} onNavigate={navigate}>
      {isDeveloperReviews ? <DeveloperReviewsPage /> : isWorkflows ? <WorkflowsPage path={path} onNavigate={navigate} /> : <PostsPage />}
    </AppShell>
  )
}

export default App
