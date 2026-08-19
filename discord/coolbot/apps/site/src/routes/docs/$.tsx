import { Link } from '@tanstack/react-router';
import { DocsLayout } from 'fumadocs-ui/layouts/notebook';
import { DocsBody, DocsPage } from 'fumadocs-ui/layouts/notebook/page';
import { MarkdownCopyButton, ViewOptionsPopover } from 'fumadocs-ui/layouts/docs/page';
import { Suspense, use } from 'react';
import { docs, source } from '@/lib/source';
import { baseOptions } from '@/lib/layout.shared';
import { encodeMarkdownUrl, gitConfig } from '@/lib/shared';
import { useMDXComponents } from '@/components/mdx';
import { DocsSidebarTools } from '@/components/docs-sidebar-tools';

export function loadDocsPage(slugs: string[]) {
  const page = source.getPage(slugs);
  if (!page) return null;

  const content = docs.getPage(page.path);
  void content?.preload();

  return {
    path: page.path,
    markdownUrl: encodeMarkdownUrl(page.slugs, page.locale),
  };
}

function Content({ path, markdownUrl }: { path: string; markdownUrl: string }) {
  const page = docs.getPage(path);
  if (!page) throw new Error(`unknown page: ${path}`);

  const { toc } = use(page.load());
  const MDX = page.body;
  const actions = (
    <div className="mt-4 flex flex-row items-center gap-2 border-t pt-4">
      <MarkdownCopyButton markdownUrl={markdownUrl} />
      <ViewOptionsPopover
        markdownUrl={markdownUrl}
        githubUrl={`https://github.com/${gitConfig.user}/${gitConfig.repo}/blob/${gitConfig.branch}/discord/coolbot/apps/site/content/docs/${path}`}
      />
    </div>
  );

  return (
    <DocsPage toc={toc} breadcrumb={{ enabled: false }} tableOfContent={{ style: 'clerk', footer: actions }}>
      <DocsBody><MDX components={useMDXComponents()} /></DocsBody>
    </DocsPage>
  );
}

export function Docs({ path, markdownUrl }: { path: string; markdownUrl: string }) {
  const options = baseOptions();

  return (
    <DocsLayout
      {...options}
      nav={{ ...options.nav, mode: 'top' }}
      searchToggle={{ enabled: false }}
      sidebar={{ banner: <DocsSidebarTools /> }}
      links={[]}
      tree={source.getPageTree()}
    >
      <Link to={markdownUrl} hidden />
      <Suspense><Content path={path} markdownUrl={markdownUrl} /></Suspense>
    </DocsLayout>
  );
}
