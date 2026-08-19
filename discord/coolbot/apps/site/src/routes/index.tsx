import { createFileRoute, Link } from '@tanstack/react-router';
import { HomeLayout } from 'fumadocs-ui/layouts/home';
import { ArrowRight, Bolt, ChartBarTrendUp, ShieldCheck } from 'reicon-react';
import { baseOptions } from '@/lib/layout.shared';
import { DashboardPreview, FeatureGrid, Particles, Section } from '@/components/landing';
import { Logo } from '@/components/logo';
import { DashboardButton } from '@/components/dashboard-button';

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
              <DashboardButton />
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

        <Section className="mt-10 sm:mt-16" eyebrow="From Discord event to completed workflow" icon={Bolt} title="Automation that stays understandable" description="Coolbot handles the repetitive steps, records what happened, and leaves the decisions that matter with the team.">
          <div className="grid gap-4 lg:grid-cols-3">
            {[
              ['01', 'Listen in the right places', 'Events are accepted only from the configured server, products, forums, categories, and feature channels.'],
              ['02', 'Apply the workflow', 'Coolbot updates Discord, stores durable state, and gives the member or moderator immediate feedback.'],
              ['03', 'Keep the team informed', 'Realtime dashboard updates and structured operational logs make every important outcome visible.'],
            ].map(([number, title, description]) => (
              <article key={number} className="relative overflow-hidden rounded-2xl border border-fd-border bg-fd-background/70 p-6">
                <span className="font-mono text-xs font-semibold text-fd-primary">{number}</span>
                <h3 className="mt-5 text-base font-semibold">{title}</h3>
                <p className="mt-2 text-sm leading-6 text-fd-muted-foreground">{description}</p>
                <div className="absolute -right-5 -top-8 text-[7rem] font-bold leading-none text-fd-primary/[0.035]">{number}</div>
              </article>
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

        <footer className="coolbot-footer mt-10 overflow-hidden rounded-2xl border border-fd-border text-sm text-fd-muted-foreground">
          <div className="grid gap-10 border-b border-fd-border px-6 py-10 sm:px-8 lg:grid-cols-[1.4fr_2fr] lg:px-10">
            <div className="max-w-sm">
              <span className="inline-flex items-center gap-2.5 text-base font-semibold text-fd-foreground"><Logo className="size-7" /> Coolbot</span>
              <p className="mt-4 text-sm leading-6">Support, moderation, member safety, and community operations for the official coolLabs Discord server.</p>
              <div className="mt-5"><DashboardButton compact /></div>
            </div>
            <div className="grid grid-cols-2 gap-8 sm:grid-cols-3">
              <div>
                <h3 className="text-xs font-semibold uppercase tracking-wide text-fd-foreground">Product</h3>
                <ul className="mt-4 flex flex-col gap-2.5"><li><Link to="/docs/$" params={{ _splat: '' }} className={footerLink}>Documentation</Link></li><li><a href="https://coollabs.io/discord" target="_blank" rel="noreferrer" className={footerLink}>Discord community</a></li></ul>
              </div>
              <div>
                <h3 className="text-xs font-semibold uppercase tracking-wide text-fd-foreground">coolLabs</h3>
                <ul className="mt-4 flex flex-col gap-2.5"><li><a href="https://coollabs.io" target="_blank" rel="noreferrer" className={footerLink}>Website</a></li><li><a href="https://github.com/coollabsio" target="_blank" rel="noreferrer" className={footerLink}>GitHub</a></li><li><a href="https://coolify.io" target="_blank" rel="noreferrer" className={footerLink}>Coolify</a></li></ul>
              </div>
              <div>
                <h3 className="text-xs font-semibold uppercase tracking-wide text-fd-foreground">Legal</h3>
                <ul className="mt-4 flex flex-col gap-2.5"><li><Link to="/terms" className={footerLink}>Terms of Service</Link></li><li><Link to="/privacy" className={footerLink}>Privacy Policy</Link></li></ul>
              </div>
            </div>
          </div>
          <div className="flex flex-col gap-2 px-6 py-5 text-xs sm:flex-row sm:items-center sm:justify-between sm:px-8 lg:px-10">
            <span>Built by coolLabs for the coolLabs community.</span>
            <span>Coolbot v5</span>
          </div>
        </footer>
      </main>
    </HomeLayout>
  );
}
