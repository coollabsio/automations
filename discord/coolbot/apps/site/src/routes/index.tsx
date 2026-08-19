import { createFileRoute, Link } from '@tanstack/react-router';
import { HomeLayout } from 'fumadocs-ui/layouts/home';
import { baseOptions } from '@/lib/layout.shared';

export const Route = createFileRoute('/')({ component: Home });

function Home() {
  return (
    <HomeLayout {...baseOptions()}>
      <main className="mx-auto flex w-full max-w-5xl flex-1 flex-col justify-center px-6 py-24">
        <p className="mb-4 text-sm font-medium text-fd-primary">coolLabs Community</p>
        <h1 className="max-w-3xl text-5xl font-semibold tracking-tight sm:text-6xl">
          Community operations, without the busywork.
        </h1>
        <p className="mt-6 max-w-2xl text-lg text-fd-muted-foreground">
          Coolbot helps the coolLabs team run support workflows, moderation, verification, and community operations from Discord.
        </p>
        <div className="mt-10 flex flex-wrap gap-3">
          <Link to="/docs/$" params={{ _splat: '' }} className="rounded-lg bg-fd-primary px-4 py-2.5 text-sm font-medium text-fd-primary-foreground">
            Read the docs
          </Link>
          <a href="/dashboard/" className="rounded-lg border border-fd-border px-4 py-2.5 text-sm font-medium">
            Open dashboard
          </a>
        </div>
      </main>
    </HomeLayout>
  );
}
