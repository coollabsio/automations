'use client';

import { ArrowRight, WindowPointer } from 'reicon-react';

export function DashboardButton({ compact = false }: { compact?: boolean }) {
  return (
    <button
      type="button"
      onClick={() => window.location.assign('/dashboard/')}
      className={compact ? 'dashboard-nav-button' : 'dashboard-hero-button'}
    >
      <WindowPointer className="size-4" weight="Filled" />
      <span>{compact ? 'Dashboard' : 'Team dashboard'}</span>
      {!compact && <ArrowRight className="size-3.5" />}
    </button>
  );
}
