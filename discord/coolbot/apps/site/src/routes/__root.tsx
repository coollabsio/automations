import { Outlet } from '@tanstack/react-router';
import { RootProvider } from 'fumadocs-ui/provider/tanstack';
import SearchDialog from '@/components/search';

export function RootComponent() {
  return (
    <RootProvider search={{ SearchDialog }}>
      <Outlet />
    </RootProvider>
  );
}
