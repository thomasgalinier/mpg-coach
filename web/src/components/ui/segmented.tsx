import { cn } from '@/lib/utils';

/** Contrôle segmenté iOS : pastille blanche sur fond gris. */
export function Segmented<T extends string>({ value, onChange, options, className, label }: {
  value: T;
  onChange: (v: T) => void;
  options: readonly (readonly [T, string])[];
  className?: string;
  label: string;
}) {
  return (
    <div role="radiogroup" aria-label={label} className={cn('inline-flex rounded-[9px] bg-input p-[2px]', className)}>
      {options.map(([k, text]) => (
        <button
          key={k}
          role="radio"
          aria-checked={value === k}
          onClick={() => onChange(k)}
          className={cn(
            'min-h-8 flex-1 whitespace-nowrap rounded-[7px] px-3 text-[13px] font-medium transition-all',
            value === k ? 'bg-card font-semibold shadow-[0_3px_8px_rgba(0,0,0,0.12),0_3px_1px_rgba(0,0,0,0.04)] dark:bg-[#636366]' : 'text-foreground/80',
          )}
        >
          {text}
        </button>
      ))}
    </div>
  );
}
