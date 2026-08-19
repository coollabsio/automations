import { createFileRoute, Link } from '@tanstack/react-router';
import { HomeLayout } from 'fumadocs-ui/layouts/home';
import { baseOptions } from '@/lib/layout.shared';

export const Route = createFileRoute('/privacy')({ component: Privacy });

function Privacy() {
  return (
    <HomeLayout {...baseOptions()}>
      <main className="mx-auto w-full max-w-3xl flex-1 px-6 py-16">
        <p className="mb-3 text-sm text-fd-muted-foreground">Legal</p>
        <h1 className="mb-6 text-4xl font-semibold tracking-tight">Privacy Policy</h1>
        <p className="text-fd-muted-foreground">
          Coolbot's privacy policy will be published here before the public website launches.
        </p>
        <Link to="/" className="mt-10 inline-block text-sm font-medium text-fd-primary">Return home</Link>
      </main>
    </HomeLayout>
  );
}
