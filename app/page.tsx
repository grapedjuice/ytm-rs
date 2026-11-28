import { AppShell } from '@/components/AppShell';
import { AppProvider } from '@/lib/store';

export default function HomePage() {
  return (
    <AppProvider>
      <AppShell />
    </AppProvider>
  );
}
