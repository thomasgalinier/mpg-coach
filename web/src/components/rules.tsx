import type { Line, Rules } from '@/lib/api';
import { Row, Section } from '@/components/ui/card';
import { Button } from '@/components/ui/button';
import { Stepper } from './player';

const LINES: [Line, string][] = [['G', 'Gardiens'], ['D', 'Défenseurs'], ['M', 'Milieux'], ['A', 'Attaquants']];

/** Min/max par ligne + taille d'effectif, en liste groupée, avec retour aux valeurs par défaut. */
export function RulesEditor({ rules, set, defaults }: { rules: Rules; set: (r: Rules) => void; defaults: Rules }) {
  const changed = JSON.stringify(rules) !== JSON.stringify(defaults);
  return (
    <Section title="Effectif" footer="MPG exige au moins 2 G, 6 D, 6 M et 4 A.">
      {LINES.map(([l, label]) => (
        <Row key={l} className="flex-wrap justify-between">
          <span>{label}</span>
          <div className="flex flex-wrap items-center gap-1 text-[13px] text-muted-foreground">
            min <Stepper label={`${label} minimum`} value={rules.min[l]} min={0} max={rules.max[l]} onChange={(v) => set({ ...rules, min: { ...rules.min, [l]: v } })} />
            <span className="ml-2">max</span> <Stepper label={`${label} maximum`} value={rules.max[l]} min={rules.min[l]} max={12} onChange={(v) => set({ ...rules, max: { ...rules.max, [l]: v } })} />
          </div>
        </Row>
      ))}
      <Row className="flex-wrap justify-between">
        <span>Taille totale</span>
        <div className="flex flex-wrap items-center gap-1 text-[13px] text-muted-foreground">
          min <Stepper label="taille minimum" value={rules.sizeMin} min={11} max={rules.sizeMax} onChange={(v) => set({ ...rules, sizeMin: v })} />
          <span className="ml-2">max</span> <Stepper label="taille maximum" value={rules.sizeMax} min={rules.sizeMin} max={30} onChange={(v) => set({ ...rules, sizeMax: v })} />
        </div>
      </Row>
      <Row className="justify-end">
        <Button size="sm" variant="plain" disabled={!changed} onClick={() => set(defaults)}>Réinitialiser</Button>
      </Row>
    </Section>
  );
}
