import { useState } from 'react';
import { ExternalLink, X } from 'lucide-react';
import { api, type League as L } from '@/lib/api';
import { useLoad } from '@/lib/hooks';
import { Badge } from '@/components/ui/badge';
import { Card, Row, Section } from '@/components/ui/card';
import { Segmented } from '@/components/ui/segmented';
import { ClubLogo, Empty } from '@/components/player';

const TAGS = [['', 'Toutes'], ['blessure', 'Blessures'], ['suspension', 'Suspensions'], ['retour', 'Retours'], ['compo', 'Compos']] as const;
const tagTone: Record<string, 'destructive' | 'warning' | 'success' | 'default'> = { blessure: 'destructive', suspension: 'destructive', incertain: 'warning', retour: 'success' };
const pct = (x: number) => `${Math.round(x * 100)} %`;

export function League({ league }: { league: L }) {
  const round = useLoad(() => api.nextRound(league), [league]);
  const table = useLoad(() => api.standings(league), [league]);
  const [tag, setTag] = useState<(typeof TAGS)[number][0]>('');
  const [club, setClub] = useState('');
  const news = useLoad(() => api.news(league, `?${new URLSearchParams({ tag, club })}`), [league, tag, club]);
  const logo = (code?: string) => table.data?.find((t) => t.mpgCode === code)?.logo as string | undefined;

  return (
    <div>
      <h2 className="text-[22px] font-bold tracking-tight">Journée {round.data?.matchday ?? '–'}</h2>
      <p className="text-[15px] text-muted-foreground">Probabilités tirées des cotes des bookmakers (via MPG Stats). À défaut, estimées à partir des points et de la différence de buts par match.</p>
      {round.data && !round.data.matches.length && <div className="mt-3"><Empty>Calendrier non chargé : lance un rafraîchissement dans Compte › Données, ou pas de match à venir.</Empty></div>}
      <div className="mt-3 grid gap-3 sm:grid-cols-2 xl:grid-cols-3">
        {round.data?.matches.map((m) => (
          <Card key={m.id} className="p-4">
            <div className="flex justify-between gap-3 text-[15px] font-semibold">
              <span className="flex items-center gap-2"><ClubLogo src={logo(m.homeCode)} className="size-6" />{m.homeName}</span>
              <span className="flex items-center gap-2 text-right">{m.awayName}<ClubLogo src={logo(m.awayCode)} className="size-6" /></span>
            </div>
            <div className="mt-2.5 flex h-2 gap-0.5 overflow-hidden rounded-full">
              <span className="block h-full bg-primary" style={{ width: `${m.probs.home * 100}%` }} /><span className="block h-full bg-muted-foreground/30" style={{ width: `${m.probs.draw * 100}%` }} /><span className="block h-full bg-link" style={{ width: `${m.probs.away * 100}%` }} />
            </div>
            <div className="mt-1.5 flex justify-between text-[13px] text-muted-foreground tabular">
              <span className="text-accent-foreground">{pct(m.probs.home)}</span>
              <span>nul {pct(m.probs.draw)} · {new Date(m.utcDate).toLocaleString('fr-FR', { weekday: 'short', day: 'numeric', hour: '2-digit', minute: '2-digit' })}</span>
              <span className="text-link">{pct(m.probs.away)}</span>
            </div>
          </Card>
        ))}
      </div>

      <div className="mt-2 grid gap-6 lg:grid-cols-2">
        <Section title="Classement" footer="Touche un club pour filtrer ses actus.">
          {table.data?.map((t) => (
            <Row key={t.clubId} className="cursor-pointer tabular" onClick={() => setClub(t.mpgCode)}>
              <span className="w-6 text-right text-muted-foreground">{t.position}</span>
              <ClubLogo src={t.logo} className="size-5" />
              <span className="flex-1 truncate">{t.shortName || t.name}</span>
              <span className="w-12 text-right text-[13px] text-muted-foreground">{t.goalDiff > 0 ? '+' : ''}{t.goalDiff}</span>
              <span className="w-10 text-right font-semibold">{t.points}</span>
            </Row>
          ))}
          {table.data && !table.data.length && <Row className="text-muted-foreground">Pas encore de classement</Row>}
        </Section>
        <div>
          <div className="section-header flex items-center justify-between">
            <span>Actus{club && ` · ${club}`}</span>
            {club && <button className="flex items-center gap-1 normal-case text-link" onClick={() => setClub('')}><X className="size-4" /> Tous les clubs</button>}
          </div>
          <Segmented label="Type d'actu" value={tag} onChange={setTag} options={TAGS} className="mb-2 w-full" />
          <Card>
            {news.data?.map((n) => (
              <a key={n.link} href={n.link} target="_blank" rel="noreferrer" className="block active:bg-input">
                <Row className="items-start">
                  <div className="min-w-0 flex-1">
                    <div className="text-[15px] font-medium leading-snug">{n.title}</div>
                    <div className="mt-1 flex flex-wrap items-center gap-1.5 text-[13px] text-muted-foreground">
                      {n.source} · {new Date(n.publishedAt).toLocaleDateString('fr-FR', { day: 'numeric', month: 'short' })}
                      {n.tags.map((t: string) => <Badge key={t} variant={tagTone[t] ?? 'default'}>{t}</Badge>)}
                    </div>
                  </div>
                  <ExternalLink className="mt-1 size-4 shrink-0 text-muted-foreground" />
                </Row>
              </a>
            ))}
            {news.data && !news.data.length && <Row className="text-muted-foreground">Pas d'actu pour ce filtre</Row>}
          </Card>
        </div>
      </div>
    </div>
  );
}
