import type { BaseLayoutProps } from 'fumadocs-ui/layouts/shared';
import { appName } from './shared';
import { Logo } from '@/components/logo';
import { ThemeToggle } from '@/components/theme-toggle';
import { DashboardButton } from '@/components/dashboard-button';

export function baseOptions(): BaseLayoutProps {
  return {
    nav: {
      title: (
        <span className="inline-flex items-center gap-2 font-semibold">
          <Logo className="size-6" />
          {appName}
        </span>
      ),
    },
    links: [
      { text: 'Docs', url: '/docs', active: 'nested-url' },
      {
        type: 'custom',
        secondary: true,
        children: <DashboardButton compact />,
      },
      { type: 'custom', secondary: true, children: <ThemeToggle /> },
    ],
    themeSwitch: { enabled: false },
  };
}
