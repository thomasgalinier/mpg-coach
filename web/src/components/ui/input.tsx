import * as React from 'react';
import { cn } from '@/lib/utils';

export const Input = React.forwardRef<HTMLInputElement, React.InputHTMLAttributes<HTMLInputElement>>(({ className, ...props }, ref) => (
  <input
    ref={ref}
    className={cn(
      'h-11 w-full min-w-0 rounded-[10px] bg-input px-3 text-[17px] placeholder:text-muted-foreground focus-visible:ring-4 focus-visible:ring-ring/40 outline-none tabular',
      className,
    )}
    {...props}
  />
));
Input.displayName = 'Input';
