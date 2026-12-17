import * as React from 'react';
import { cva, type VariantProps } from 'class-variance-authority';
import { cn } from '@/lib/utils';

const badgeVariants = cva('inline-flex items-center justify-center rounded-md px-1.5 text-xs font-semibold leading-5 tabular', {
  variants: {
    variant: {
      default: 'bg-input text-foreground',
      G: 'bg-sky-500/15 text-sky-700 dark:text-sky-300',
      D: 'bg-green-500/15 text-green-700 dark:text-green-300',
      M: 'bg-yellow-500/20 text-yellow-800 dark:text-yellow-300',
      A: 'bg-red-500/15 text-red-700 dark:text-red-300',
      warning: 'bg-warning/15 text-warning',
      destructive: 'bg-destructive/15 text-destructive',
      success: 'bg-primary/15 text-accent-foreground',
    },
  },
  defaultVariants: { variant: 'default' },
});

export function Badge({ className, variant, ...props }: React.HTMLAttributes<HTMLSpanElement> & VariantProps<typeof badgeVariants>) {
  return <span className={cn(badgeVariants({ variant }), className)} {...props} />;
}
