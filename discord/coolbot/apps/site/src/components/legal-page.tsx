import type { ReactNode } from 'react';
import { Link } from '@tanstack/react-router';
import { HomeLayout } from 'fumadocs-ui/layouts/home';
import { baseOptions } from '@/lib/layout.shared';

const effectiveDate = 'August 19, 2026';

type LegalPageProps = {
  title: string;
  summary: string;
  children: ReactNode;
  relatedHref: '/terms' | '/privacy';
  relatedLabel: string;
};

export function LegalPage({ title, summary, children, relatedHref, relatedLabel }: LegalPageProps) {
  return (
    <HomeLayout {...baseOptions()}>
      <main className="mx-auto w-full max-w-3xl flex-1 px-5 py-14 sm:px-6 sm:py-20">
        <header className="border-b border-fd-border pb-10">
          <p className="text-sm font-semibold text-fd-primary">Legal</p>
          <h1 className="mt-3 text-4xl font-semibold tracking-tight sm:text-5xl">{title}</h1>
          <p className="mt-5 max-w-2xl text-base leading-7 text-fd-muted-foreground">{summary}</p>
          <p className="mt-5 text-sm text-fd-muted-foreground">Effective {effectiveDate}</p>
        </header>

        <article className="legal-content py-10">{children}</article>

        <footer className="flex flex-col gap-3 border-t border-fd-border pt-8 text-sm sm:flex-row sm:items-center sm:justify-between">
          <Link to={relatedHref} className="font-medium text-fd-primary hover:underline">{relatedLabel}</Link>
          <Link to="/" className="text-fd-muted-foreground transition hover:text-fd-foreground">Return home</Link>
        </footer>
      </main>
    </HomeLayout>
  );
}
