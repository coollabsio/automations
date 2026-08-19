'use client';

import { FullSearchTrigger } from 'fumadocs-ui/layouts/shared/slots/search-trigger';
import { ThemeToggle } from '@/components/theme-toggle';

export function DocsSidebarTools() {
  return (
    <div className="docs-sidebar-tools flex min-w-0 flex-1 items-center gap-2">
      <FullSearchTrigger className="min-w-0 flex-1" />
      <ThemeToggle />
    </div>
  );
}
