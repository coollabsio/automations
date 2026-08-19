import { createRootRoute, HeadContent, Outlet, Scripts } from '@tanstack/react-router';
import appCss from '@/styles/app.css?url';
import { RootProvider } from 'fumadocs-ui/provider/tanstack';
import SearchDialog from '@/components/search';

export const Route = createRootRoute({
  head: () => ({
    meta: [
      { charSet: 'utf-8' },
      { name: 'viewport', content: 'width=device-width, initial-scale=1' },
      { title: 'Coolbot — coolLabs Community' },
      { name: 'description', content: 'Support, moderation, and community operations for the official coolLabs Discord server.' },
    ],
    links: [{ rel: 'stylesheet', href: appCss }],
  }),
  component: RootComponent,
});

function RootComponent() {
  return (
    <html suppressHydrationWarning>
      <head><HeadContent /></head>
      <body className="flex min-h-screen flex-col">
        <RootProvider search={{ SearchDialog }}><Outlet /></RootProvider>
        <Scripts />
      </body>
    </html>
  );
}
