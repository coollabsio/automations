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
        <div className="auth-copy">
          <h1>Sign in to Coolbot</h1>
          <p>Use your Discord account to access the coolLabs team dashboard.</p>
        </div>
        {error ? <div className="auth-error">Discord login could not be completed. Check that the account is approved and the OAuth application is configured correctly.</div> : null}
        <a className="auth-discord-button" href="/api/auth/login"><DiscordIcon size={18} />Continue with Discord</a>
      </section>
    </main>
  )
}
