import { cn } from '@/lib/utils';

/** Sélecteur segmenté (style Tabs shadcn). */
export function Segmented<T extends string>({ value, onChange, options, className, label }: {
  value: T;
  onChange: (v: T) => void;
  options: readonly (readonly [T, string])[];
  className?: string;
  label: string;
}) {
  return (
    <div role="radiogroup" aria-label={label} className={cn('inline-flex rounded-md bg-muted p-1', className)}>
      {options.map(([k, text]) => (
        <button
          key={k}
          role="radio"
          aria-checked={value === k}
          onClick={() => onChange(k)}
          className={cn(
            'min-h-8 flex-1 whitespace-nowrap rounded-sm px-3 text-sm font-medium text-muted-foreground transition-all',
            value === k && 'bg-background text-foreground shadow-sm',
          )}
        >
          {text}
        </button>
      ))}
    </div>
  );
}
