import * as React from 'react';
import { cva, type VariantProps } from 'class-variance-authority';
import { cn } from '@/lib/utils';

const badgeVariants = cva('inline-flex items-center justify-center rounded-md px-1.5 text-[12px] font-semibold leading-5 tabular', {
  variants: {
    variant: {
      default: 'bg-input text-foreground',
      G: 'bg-[#5ac8fa]/20 text-[#0a7aa8] dark:text-[#64d2ff]',
      D: 'bg-[#34c759]/20 text-[#1b7a35] dark:text-[#30d158]',
      M: 'bg-[#ffcc00]/25 text-[#8a6d00] dark:text-[#ffd60a]',
      A: 'bg-[#ff3b30]/15 text-[#c4271e] dark:text-[#ff6961]',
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
