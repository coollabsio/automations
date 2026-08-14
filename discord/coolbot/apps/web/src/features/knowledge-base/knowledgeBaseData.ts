export type KnowledgeEntry = {
  name: string
  link: string
  product: string
}

export const knowledgeEntries: KnowledgeEntry[] = [
  { name: 'API Reference - Overview', link: 'https://coolify.io/docs/api/overview', product: 'Coolify' },
  { name: 'Docker Compose Build Packs', link: 'https://coolify.io/docs/applications/build-packs/docker-compose', product: 'Coolify' },
  { name: 'Dockerfile Build Pack', link: 'https://coolify.io/docs/applications/build-packs/dockerfile', product: 'Coolify' },
  { name: 'Get Started - Coolify Cloud', link: 'https://coolify.io/docs/get-started/cloud', product: 'Coolify' },
  { name: 'Get Started - Installation', link: 'https://coolify.io/docs/get-started/installation', product: 'Coolify' },
  { name: 'Cloudflare - Cloudflare Tunnels', link: 'https://coolify.io/docs/integrations/networking/cloudflare/tunnels', product: 'Coolify' },
]
