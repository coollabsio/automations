import { useState } from 'react'
import { AppShell } from './components/layout/AppShell'
import { PostsPage } from './features/posts/PostsPage'
import './App.css'

function App() {
  const [sidebarOpen, setSidebarOpen] = useState(false)

  return (
    <AppShell sidebarOpen={sidebarOpen} onSidebarOpenChange={setSidebarOpen}>
      <PostsPage onOpenSidebar={() => setSidebarOpen(true)} />
    </AppShell>
  )
}

export default App
