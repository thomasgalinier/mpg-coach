import * as React from 'react';
import { Slot } from '@radix-ui/react-slot';
import { cva, type VariantProps } from 'class-variance-authority';
import { cn } from '@/lib/utils';

const buttonVariants = cva(
  'inline-flex items-center justify-center gap-2 whitespace-nowrap rounded-[10px] text-[17px] font-semibold transition-[opacity,transform,background] active:scale-[0.98] active:opacity-80 disabled:pointer-events-none disabled:opacity-40 [&_svg]:size-[18px] [&_svg]:shrink-0',
  {
    variants: {
      variant: {
        default: 'bg-primary text-primary-foreground',
        tinted: 'bg-accent text-accent-foreground',
        secondary: 'bg-input text-foreground',
        destructive: 'bg-destructive text-white',
        plain: 'text-link px-0 hover:opacity-70',
        ghost: 'hover:bg-input text-foreground',
      },
      size: {
        default: 'h-11 px-5',
        sm: 'h-9 px-3 text-[15px] rounded-[8px]',
        lg: 'h-[50px] px-6 rounded-[12px]',
        icon: 'size-11',
      },
    },
    defaultVariants: { variant: 'default', size: 'default' },
  },
);

export interface ButtonProps extends React.ButtonHTMLAttributes<HTMLButtonElement>, VariantProps<typeof buttonVariants> {
  asChild?: boolean;
}

export const Button = React.forwardRef<HTMLButtonElement, ButtonProps>(({ className, variant, size, asChild = false, ...props }, ref) => {
  const Comp = asChild ? Slot : 'button';
  return <Comp className={cn(buttonVariants({ variant, size, className }))} ref={ref} {...props} />;
});
Button.displayName = 'Button';
export { buttonVariants };
