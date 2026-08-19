import { createFileRoute, Link, notFound } from '@tanstack/react-router';
import { DocsLayout } from 'fumadocs-ui/layouts/notebook';
import { createServerFn } from '@tanstack/react-start';
import { docs, source } from '@/lib/source';
import { DocsBody, DocsPage } from 'fumadocs-ui/layouts/notebook/page';
import { MarkdownCopyButton, ViewOptionsPopover } from 'fumadocs-ui/layouts/docs/page';
import { baseOptions } from '@/lib/layout.shared';
import { encodeMarkdownUrl, gitConfig } from '@/lib/shared';
import { staticFunctionMiddleware } from '@tanstack/start-static-server-functions';
import { useFumadocsLoader } from 'fumadocs-core/source/client';
import { Suspense, use } from 'react';
import { useMDXComponents } from '@/components/mdx';
import { DocsSidebarTools } from '@/components/docs-sidebar-tools';

export const Route = createFileRoute('/docs/$')({
  component: Page,
  loader: async ({ params }) => {
    const slugs = params._splat?.split('/').filter(Boolean) ?? [];
    const data = await loader({ data: slugs });
    await docs.getPage(data.path)?.preload();
    return data;
  },
});

const loader = createServerFn({ method: 'GET' })
  .validator((slugs: string[]) => slugs)
  .middleware([staticFunctionMiddleware])
  .handler(async ({ data: slugs }) => {
    const page = source.getPage(slugs);
    if (!page) throw notFound();
    return {
      path: page.path,
      markdownUrl: encodeMarkdownUrl(page.slugs, page.locale),
      pageTree: await source.serializePageTree(source.getPageTree()),
    };
  });

function Content({ path, markdownUrl }: { path: string; markdownUrl: string }) {
  const page = docs.getPage(path);
  if (!page) throw new Error(`unknown page: ${path}`);
  const { toc } = use(page.load());
  const MDX = page.body;
  const actions = (
    <div className="mt-4 flex flex-row items-center gap-2 border-t pt-4">
      <MarkdownCopyButton markdownUrl={markdownUrl} />
      <ViewOptionsPopover markdownUrl={markdownUrl} githubUrl={`https://github.com/${gitConfig.user}/${gitConfig.repo}/blob/${gitConfig.branch}/discord/coolbot/apps/site/content/docs/${path}`} />
    </div>
  );
  return (
    <DocsPage toc={toc} breadcrumb={{ enabled: false }} tableOfContent={{ style: 'clerk', footer: actions }}>
      <DocsBody><MDX components={useMDXComponents()} /></DocsBody>
    </DocsPage>
  );
}

function Page() {
  const { pageTree, path, markdownUrl } = useFumadocsLoader(Route.useLoaderData());
  const options = baseOptions();
  return (
    <DocsLayout {...options} nav={{ ...options.nav, mode: 'top' }} searchToggle={{ enabled: false }} sidebar={{ banner: <DocsSidebarTools /> }} links={[]} tree={pageTree}>
      <Link to={markdownUrl} hidden />
      <Suspense><Content path={path} markdownUrl={markdownUrl} /></Suspense>
    </DocsLayout>
  );
}
