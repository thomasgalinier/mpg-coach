import * as React from 'react';
import { cn } from '@/lib/utils';

export const Input = React.forwardRef<HTMLInputElement, React.InputHTMLAttributes<HTMLInputElement>>(({ className, ...props }, ref) => (
  <input
    ref={ref}
    className={cn(
      'h-10 w-full min-w-0 rounded-md border bg-background px-3 text-base sm:text-sm placeholder:text-muted-foreground tabular',
      className,
    )}
    {...props}
  />
));
Input.displayName = 'Input';
