import * as React from 'react';
import * as Dialog from '@radix-ui/react-dialog';
import { cn } from '@/lib/utils';

/** Boîte de dialogue shadcn (du bas sur mobile, centrée sur grand écran). */
export function Sheet({ open, onOpenChange, title, children, action }: {
  open: boolean;
  onOpenChange: (o: boolean) => void;
  title: string;
  children: React.ReactNode;
  action?: React.ReactNode;
}) {
  return (
    <Dialog.Root open={open} onOpenChange={onOpenChange}>
      <Dialog.Portal>
        <Dialog.Overlay className="fixed inset-0 z-40 bg-black/40" />
        <Dialog.Content
          className={cn(
            'fixed z-50 flex max-h-[88vh] w-full flex-col overflow-hidden border bg-background shadow-lg outline-none',
            'inset-x-0 bottom-0 rounded-t-lg sm:inset-auto sm:left-1/2 sm:top-1/2 sm:max-w-lg sm:-translate-x-1/2 sm:-translate-y-1/2 sm:rounded-lg',
          )}
        >
          <div className="flex items-center justify-between px-4 py-3">
            <Dialog.Close className="min-h-10 text-sm text-link">Fermer</Dialog.Close>
            <Dialog.Title className="text-base font-semibold">{title}</Dialog.Title>
            <div className="min-w-14 text-right">{action}</div>
          </div>
          <Dialog.Description className="sr-only">{title}</Dialog.Description>
          <div className="overflow-y-auto px-4 pb-8">{children}</div>
        </Dialog.Content>
      </Dialog.Portal>
    </Dialog.Root>
  );
}
