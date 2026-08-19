import { createFileRoute, Link } from '@tanstack/react-router';
import { HomeLayout } from 'fumadocs-ui/layouts/home';
import { ArrowRight, ChartBarTrendUp, ShieldCheck } from 'reicon-react';
import { baseOptions } from '@/lib/layout.shared';
import { DashboardPreview, FeatureGrid, Particles, Section } from '@/components/landing';
import { Logo } from '@/components/logo';

export const Route = createFileRoute('/')({ component: Home });

const footerLink = 'text-fd-muted-foreground transition hover:text-fd-primary';

function Home() {
  return (
    <HomeLayout {...baseOptions()} searchToggle={{ enabled: false }}>
      <main data-cool-docs className="mx-auto w-full max-w-6xl px-5 pb-10">
        <section className="relative">
          <div className="pointer-events-none absolute inset-x-0 -top-10 h-[560px]" style={{ background: 'radial-gradient(50% 55% at 50% 0%, rgb(124 58 237 / 0.14), transparent 70%)' }} />
          <Particles className="pointer-events-none absolute inset-0 z-0" quantity={70} />
          <div className="relative z-10 pt-28 pb-14 text-center sm:pt-36">
            <p className="mb-5 text-sm font-semibold text-fd-primary">Built for the coolLabs community</p>
            <h1 className="lp-head mx-auto max-w-4xl text-balance text-4xl font-bold tracking-tight sm:text-6xl">
              Community operations, <span className="lp-key">without the busywork</span>
            </h1>
            <p className="mx-auto mt-5 max-w-2xl text-balance text-lg leading-7 text-fd-muted-foreground">
              Coolbot powers support, moderation, member safety, and day-to-day operations for the official coolLabs Discord community.
            </p>
            <div className="mt-8 flex flex-wrap items-center justify-center gap-3">
              <Link to="/docs/$" params={{ _splat: '' }} className="hbg">
                <span className="hbg-inner">Explore the documentation <ArrowRight className="size-4" /></span>
              </Link>
              <button type="button" onClick={() => window.location.assign('/dashboard/')} className="inline-flex items-center gap-2 rounded-full border border-fd-border bg-fd-background/70 px-5 py-3 text-sm font-semibold transition hover:bg-fd-accent">
                Team dashboard
              </button>
            </div>
          </div>
          <DashboardPreview />
        </section>

        <Section className="mt-20 sm:mt-28" eyebrow="One bot, the whole community" icon={ShieldCheck} title="Everything the team needs to run support and moderation" description="Purpose-built workflows replace repetitive manual work while keeping moderators in control.">
          <FeatureGrid />
        </Section>

        <Section className="mt-10 sm:mt-16" eyebrow="Live operational visibility" icon={ChartBarTrendUp} title="Know what is happening as it happens" description="The private dashboard turns Discord activity into live support, workflow, safety, and reliability information.">
          <div className="grid gap-4 sm:grid-cols-3">
            {[['Realtime', 'WebSocket updates with polling fallback keep every operational view current.'], ['Persistent', 'Important metrics, workflow state, and audit data survive restarts in SQLite.'], ['Private', 'Discord OAuth and an explicit user allowlist keep the team dashboard restricted.']].map(([title, description]) => (
              <div key={title} className="rounded-xl border border-fd-border bg-fd-card/60 p-5">
                <div className="text-sm font-semibold">{title}</div>
                <p className="mt-2 text-sm leading-6 text-fd-muted-foreground">{description}</p>
              </div>
            ))}
          </div>
        </Section>

        <section className="pt-16 sm:pt-24">
          <div className="relative overflow-hidden rounded-3xl border border-fd-border bg-fd-background/70 px-6 py-16 text-center shadow-sm sm:px-10 sm:py-20">
            <div className="pointer-events-none absolute inset-x-0 -top-16 h-[360px]" style={{ background: 'radial-gradient(50% 60% at 50% 0%, rgb(124 58 237 / 0.14), transparent 70%)' }} />
            <Particles className="pointer-events-none absolute inset-0" quantity={50} />
            <div className="relative z-10 mx-auto max-w-2xl">
              <h2 className="lp-head text-balance text-3xl font-bold tracking-tight sm:text-[2.5rem] sm:leading-[1.1]">Learn how <span className="lp-key">Coolbot works</span></h2>
              <p className="mx-auto mt-4 max-w-lg text-pretty text-base leading-7 text-fd-muted-foreground">Read the guides for support workflows, community features, privacy, and the tools available to moderators.</p>
              <div className="mt-8 flex justify-center"><Link to="/docs/$" params={{ _splat: '' }} className="hbg"><span className="hbg-inner">Read the docs <ArrowRight className="size-4" /></span></Link></div>
            </div>
          </div>
        </section>

        <footer className="mt-10 border-t border-fd-border pt-8 text-sm text-fd-muted-foreground">
          <div className="flex flex-col gap-8 sm:flex-row sm:items-center sm:justify-between">
            <span className="inline-flex items-center gap-2 font-medium text-fd-foreground"><Logo className="size-5" /> Coolbot</span>
            <nav className="flex flex-wrap gap-x-5 gap-y-2" aria-label="Footer">
              <Link to="/docs/$" params={{ _splat: '' }} className={footerLink}>Documentation</Link>
              <button type="button" onClick={() => window.location.assign('/dashboard/')} className={footerLink}>Dashboard</button>
              <Link to="/terms" className={footerLink}>Terms</Link>
              <Link to="/privacy" className={footerLink}>Privacy</Link>
            </nav>
          </div>
          <div className="mt-8 border-t border-fd-border pt-6 text-xs">Built by coolLabs for the coolLabs community.</div>
        </footer>
      </main>
    </HomeLayout>
  );
}
