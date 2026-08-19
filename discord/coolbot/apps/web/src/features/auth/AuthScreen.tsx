import { DiscordIcon } from '../../components/icons/DiscordIcon'

export type AuthUser = {
  id: string
  displayName: string
  avatarUrl: string | null
}

export type AuthSession = {
  enabled: boolean
  authenticated: boolean
  user: AuthUser | null
}

export function AuthScreen({ error }: { error: string | null }) {
  return (
    <main className="auth-page">
      <section className="auth-card">
        <div className="auth-brand"><span>Coolbot</span><small>v5.0.0</small></div>
        <div className="auth-copy">
          <h1>Sign in to Coolbot</h1>
          <p>Use your Discord account to access the coolLabs team dashboard.</p>
        </div>
        {error ? <div className="auth-error">Your Discord account could not be authorized. Make sure you are using an approved coolLabs team account.</div> : null}
        <a className="auth-discord-button" href="/api/auth/login"><DiscordIcon size={18} />Continue with Discord</a>
        <p className="auth-note">Access is limited to approved members of the configured coolLabs Discord server.</p>
      </section>
    </main>
  )
}
