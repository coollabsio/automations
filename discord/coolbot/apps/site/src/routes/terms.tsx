import { createFileRoute, Link } from '@tanstack/react-router';
import { HomeLayout } from 'fumadocs-ui/layouts/home';
import { baseOptions } from '@/lib/layout.shared';

export const Route = createFileRoute('/terms')({ component: Terms });

function Terms() {
  return (
    <HomeLayout {...baseOptions()}>
      <main className="mx-auto w-full max-w-3xl flex-1 px-6 py-16">
        <p className="mb-3 text-sm text-fd-muted-foreground">Legal</p>
        <h1 className="mb-6 text-4xl font-semibold tracking-tight">Terms of Service</h1>
        <p className="text-fd-muted-foreground">
          Coolbot's terms of service will be published here before the public website launches.
        </p>
        <Link to="/" className="mt-10 inline-block text-sm font-medium text-fd-primary">Return home</Link>
      </main>
    </HomeLayout>
  );
}
