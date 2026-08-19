import { useId } from 'react';

export function Logo({ className = 'size-6' }: { className?: string }) {
  const id = `coolbot-logo-${useId().replace(/:/g, '')}`;
  return (
    <svg viewBox="0 0 32 32" className={className} aria-hidden xmlns="http://www.w3.org/2000/svg">
      <defs>
        <linearGradient id={id} x1="0" y1="0" x2="1" y2="1">
          <stop offset="0" stopColor="#8b73ff" />
          <stop offset=".5" stopColor="#6f50e8" />
          <stop offset="1" stopColor="#5c38d5" />
        </linearGradient>
      </defs>
      <rect width="32" height="32" rx="8" fill={`url(#${id})`} />
      <path d="M9 11.5A3.5 3.5 0 0 1 12.5 8h7A3.5 3.5 0 0 1 23 11.5v7a3.5 3.5 0 0 1-3.5 3.5H15l-4.5 3v-3A3.5 3.5 0 0 1 9 18.5v-7Z" fill="white" />
      <circle cx="13.5" cy="15" r="1.25" fill="#6f50e8" />
      <circle cx="18.5" cy="15" r="1.25" fill="#6f50e8" />
    </svg>
  );
}
