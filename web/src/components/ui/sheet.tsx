import * as React from 'react';
import * as Dialog from '@radix-ui/react-dialog';
import { cn } from '@/lib/utils';

/** Feuille modale iOS (monte du bas sur mobile, centrée sur grand écran). */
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
            'fixed z-50 flex max-h-[88vh] w-full flex-col overflow-hidden bg-background shadow-2xl outline-none',
            'inset-x-0 bottom-0 rounded-t-[14px] sm:inset-auto sm:left-1/2 sm:top-1/2 sm:max-w-lg sm:-translate-x-1/2 sm:-translate-y-1/2 sm:rounded-[14px]',
          )}
        >
          <div className="mx-auto mt-2 h-[5px] w-9 rounded-full bg-muted-foreground/40 sm:hidden" />
          <div className="flex items-center justify-between px-4 py-3">
            <Dialog.Close className="min-h-11 text-[17px] text-link">Fermer</Dialog.Close>
            <Dialog.Title className="text-[17px] font-semibold">{title}</Dialog.Title>
            <div className="min-w-14 text-right">{action}</div>
          </div>
          <Dialog.Description className="sr-only">{title}</Dialog.Description>
          <div className="overflow-y-auto px-4 pb-8">{children}</div>
        </Dialog.Content>
      </Dialog.Portal>
    </Dialog.Root>
  );
}
