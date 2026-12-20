import * as React from 'react';
import { cn } from '@/lib/utils';

/** Carte shadcn. */
export const Card = ({ className, ...p }: React.HTMLAttributes<HTMLDivElement>) => (
  <div className={cn('overflow-hidden rounded-xl border bg-card text-card-foreground shadow-[0_1px_2px_rgba(15,23,42,.04),0_4px_14px_-6px_rgba(15,23,42,.08)]', className)} {...p} />
);
export const CardContent = ({ className, ...p }: React.HTMLAttributes<HTMLDivElement>) => <div className={cn('p-4', className)} {...p} />;

/** Section : titre, carte, pied de note. */
export function Section({ title, footer, children, className }: { title?: React.ReactNode; footer?: React.ReactNode; children: React.ReactNode; className?: string }) {
  return (
    <section className={className}>
      {title && <h3 className="section-header">{title}</h3>}
      <Card>{children}</Card>
      {footer && <p className="section-footer">{footer}</p>}
    </section>
  );
}

/** Ligne de liste avec séparateur (sauf la dernière). */
export function Row({ className, children, ...p }: React.HTMLAttributes<HTMLDivElement>) {
  return (
    <div
      className={cn(
        'flex min-h-11 min-w-0 items-center gap-3 border-b px-4 py-2.5 last:border-b-0',
        className,
      )}
      {...p}
    >
      {children}
    </div>
  );
}
