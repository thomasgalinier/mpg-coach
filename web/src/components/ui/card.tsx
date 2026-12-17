import * as React from 'react';
import { cn } from '@/lib/utils';

/** Carte « inset grouped » façon Réglages iOS. */
export const Card = ({ className, ...p }: React.HTMLAttributes<HTMLDivElement>) => (
  <div className={cn('overflow-hidden rounded-xl bg-card text-card-foreground', className)} {...p} />
);
export const CardContent = ({ className, ...p }: React.HTMLAttributes<HTMLDivElement>) => <div className={cn('p-4', className)} {...p} />;

/** Section de liste groupée : en-tête discret, carte, pied de note. */
export function Section({ title, footer, children, className }: { title?: React.ReactNode; footer?: React.ReactNode; children: React.ReactNode; className?: string }) {
  return (
    <section className={className}>
      {title && <h3 className="section-header">{title}</h3>}
      <Card>{children}</Card>
      {footer && <p className="section-footer">{footer}</p>}
    </section>
  );
}

/** Ligne de liste avec séparateur fin en retrait (sauf la dernière). */
export function Row({ className, children, ...p }: React.HTMLAttributes<HTMLDivElement>) {
  return (
    <div
      className={cn(
        'relative flex min-h-11 items-center gap-3 px-4 py-2.5 after:absolute after:bottom-0 after:left-4 after:right-0 after:h-px after:bg-border last:after:hidden',
        className,
      )}
      {...p}
    >
      {children}
    </div>
  );
}
