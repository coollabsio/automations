# Deploy with Coolify

1. Create a new resource in Coolify and select **Docker Compose Empty**.
2. Paste the contents of [`compose.yaml`](compose.yaml) into the compose editor.
3. Set these environment variables in Coolify:
   - `COOLBOT_DISCORD_TOKEN`
   - `MODMAIL_DISCORD_TOKEN`
   - `DISCORD_OAUTH_CLIENT_ID`
   - `DISCORD_OAUTH_CLIENT_SECRET`
   - `NTFY_TOPIC`
   - `NTFY_RESPONSE_TOPIC`
   - `TRUST_PROXY_HOPS` (`1` for Traefik, `2` for Cloudflare and Traefik)
4. Assign the public domain to port `3000` and deploy.
5. Add `https://your-domain.example/api/auth/callback` as a redirect URL in the Discord developer portal.

Coolify generates the public URL and dashboard session secret used by the compose file. The `coolbot-data` volume keeps the SQLite database between deployments.
