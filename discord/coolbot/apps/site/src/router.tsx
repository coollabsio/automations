import {
  createRootRoute,
  createRoute,
  createRouter as createTanStackRouter,
  notFound,
} from '@tanstack/react-router';
import { RootComponent } from '@/routes/__root';
import { Home } from '@/routes/index';
import { Terms } from '@/routes/terms';
import { Privacy } from '@/routes/privacy';
import { Docs, loadDocsPage } from '@/routes/docs/$';
import { NotFound } from '@/components/not-found';

const rootRoute = createRootRoute({ component: RootComponent });

const indexRoute = createRoute({ getParentRoute: () => rootRoute, path: '/', component: Home });
const termsRoute = createRoute({ getParentRoute: () => rootRoute, path: '/terms', component: Terms });
const privacyRoute = createRoute({ getParentRoute: () => rootRoute, path: '/privacy', component: Privacy });

const docsRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: '/docs/$',
  loader: ({ params }) => {
    const data = loadDocsPage(params._splat?.split('/').filter(Boolean) ?? []);
    if (!data) throw notFound();
    return data;
  },
  component: function DocsRoute() {
    return <Docs {...docsRoute.useLoaderData()} />;
  },
});

const routeTree = rootRoute.addChildren([indexRoute, termsRoute, privacyRoute, docsRoute]);

export function getRouter() {
  return createTanStackRouter({
    routeTree,
    defaultPreload: 'intent',
    scrollRestoration: true,
    defaultNotFoundComponent: NotFound,
  });
}

declare module '@tanstack/react-router' {
  interface Register {
    router: ReturnType<typeof getRouter>;
  }
}
