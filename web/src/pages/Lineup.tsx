import { useEffect, useState } from 'react';
import { Copy } from 'lucide-react';
import { toast } from 'sonner';
import { api, type League, type LineupRes, type MpgMatch, type Player } from '@/lib/api';
import { Button } from '@/components/ui/button';
import { Row, Section } from '@/components/ui/card';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select';
import { Empty, PlayerRow } from '@/components/player';
import { Input } from '@/components/ui/input';
import { Segmented } from '@/components/ui/segmented';
import { Switch } from '@/components/ui/switch';
import { cn, fmt } from '@/lib/utils';
import { useStored } from '@/lib/hooks';

const FORMATIONS = ['3-4-3', '3-5-2', '4-3-3', '4-4-2', '4-5-1', '5-3-2', '5-4-1'];
const ORDER = 'GDMA';
const ATOUTS = ['Zahia', 'Cheat code 18-26', 'Suarez', 'McDo+', 'Valise à Nanard', '4-2-4', 'Miroir', "Tonton Pat'"];

const MODES = [['ligue', 'Ligue'], ['tournoi', 'Tournoi']] as const;

export function Lineup({ squadId, league, players, squad, fixtures, stock, setStock, tournament, setTournament }: {
  /** id de l'équipe : la dernière compo copiée est retenue par équipe */
  squadId?: string;
  league: League; players: Player[]; squad: string[]; fixtures: Map<string, string>;
  /** stock d'atouts de l'équipe ; vide tant qu'il n'est pas saisi (tout est proposé) */
  stock: Record<string, number> | undefined; setStock: (s: Record<string, number>) => void;
  /** équipe de tournoi : égalités à l'attaque, départage à la moyenne, pas d'atouts (REGLES §10) */
  tournament: boolean; setTournament: (t: boolean) => void;
}) {
  const [formation, setFormation] = useState('auto');
  const [res, setRes] = useState<LineupRes | null>(null);
  // adversaire réel : seulement pour une équipe de tournoi synchronisée avec MPG (id « mpg-… »)
  const canMatch = tournament && !!squadId?.startsWith('mpg-');
  const [match, setMatch] = useState<MpgMatch | null>(null);
  const [matchErr, setMatchErr] = useState('');
  const [adapt, setAdapt] = useStored<boolean>(`adapt-${squadId ?? league}`, true);
  useEffect(() => {
    setMatch(null);
    setMatchErr('');
    if (!canMatch || !squadId) return;
    api.mpgMatch(squadId).then(setMatch).catch((e) => setMatchErr(e.message));
  }, [squadId, canMatch]);
  const opponent = adapt && match ? match.opponent.xi : [];
  const known = stock && Object.keys(stock).length > 0;
  const bonuses = res?.bonuses.filter((b) => !known || (stock[b.name] ?? 0) > 0) ?? [];
  const byId = new Map(players.map((p) => [p.id, p]));
  // dernière compo copiée (donc saisie sur MPG) : on la compare aux dernières infos d'absences
  const [sent, setSent] = useStored<{ at: string; xi: string[] } | null>(`compo-${squadId ?? league}`, null);
  const hurt = (sent?.xi ?? [])
    .map((id) => byId.get(id))
    .filter((p): p is Player => !!p && (!p.available || p.playProb < 0.5));
  const mine = squad.map((id) => byId.get(id)).filter((p): p is Player => !!p).sort((a, b) => ORDER.indexOf(a.line) - ORDER.indexOf(b.line) || b.nextIndex - a.nextIndex);

  useEffect(() => {
    if (!squad.length) return setRes(null);
    api.lineup(league, { squad, formation: formation === 'auto' ? undefined : formation, tournament, opponent }).then(setRes).catch((e) => toast.error(e.message));
  }, [league, squad.join(','), formation, tournament, opponent.join(',')]); // eslint-disable-line react-hooks/exhaustive-deps

  const name = (id: string | null) => byId.get(id ?? '')?.name ?? '';
  const subText = (s: LineupRes['subs'][number]) => `${name(s.playerIn)} pour ${name(s.playerOut)} si < ${fmt(s.below, 1)}`;

  const copy = async () => {
    if (!res) return;
    const t = `${res.formation}\n` + (['G', 'D', 'M', 'A'] as const).map((l) => `${l} : ${res.xi[l].map((p) => p.name).join(', ')}`).join('\n') + `\nBanc : ${res.bench.map((p) => p.name).join(', ')}` + (res.captain ? `\nCapitaine : ${name(res.captain)}` : '')
      + res.subs.map((s) => `\nChangement : ${subText(s)}`).join('');
    try {
      await navigator.clipboard.writeText(t);
      setSent({ at: new Date().toISOString(), xi: Object.values(res.xi).flat().map((p) => p.id) });
      toast.success('Compo copiée');
    } catch {
      toast.error('Copie refusée par le navigateur');
    }
  };

  const rows: ['A' | 'M' | 'D' | 'G', number][] = [['A', 15], ['M', 40], ['D', 65], ['G', 87]];

  return (
    <div className="grid gap-6 lg:grid-cols-[minmax(0,1.15fr)_minmax(0,1fr)]">
      <div>
        {hurt.length > 0 && sent && (
          <div role="alert" className="mb-3 rounded-xl bg-destructive/10 p-3 text-[15px]">
            <b>Ta compo n'est plus bonne.</b> Depuis que tu l'as copiée le {new Date(sent.at).toLocaleDateString('fr-FR')} :{' '}
            {hurt.map((p) => `${p.name} (${p.injury ?? (p.available ? 'incertain' : 'absent')})`).join(', ')}.
            {' '}La compo ci-dessous en tient compte : recopie-la sur MPG.
          </div>
        )}
        {canMatch && (matchErr || match) && (
          <Section title={match ? `Adversaire · ${match.opponent.name}` : 'Adversaire'} footer={match ? `Son onze sur MPG (${match.opponent.formation || 'dispositif inconnu'}, score ${match.opponent.score}). Ma compo validée : ${match.mine.formation || 'aucune'}.` : undefined}>
            {match ? (
              <>
                <Row className="justify-between text-[15px]"><span>Adapter la compo à cet adversaire</span><Switch aria-label="Adapter la compo à l'adversaire" checked={adapt} onCheckedChange={setAdapt} /></Row>
                <Row className="flex-col items-start gap-0.5"><span className="text-[13px] text-muted-foreground">Onze adverse</span><span className="text-[15px]">{match.opponent.xi.map((id) => byId.get(id)?.name ?? '?').join(' · ')}{match.opponent.unknown ? ` (+${match.opponent.unknown} inconnu(s))` : ''}</span></Row>
              </>
            ) : <Row className="text-[15px] text-muted-foreground">{matchErr}</Row>}
          </Section>
        )}
        {squad.length > 0 && <Segmented label="Type de match" value={tournament ? 'tournoi' : 'ligue'} onChange={(v) => setTournament(v === 'tournoi')} options={MODES} className="mb-3 w-full sm:w-auto" />}
        <div className="mb-3 flex items-center justify-between gap-3">
          <p className="text-[15px] text-muted-foreground">
            {res ? <>Indice moyen <b className="text-foreground tabular">{fmt(Object.values(res.xi).flat().reduce((s, p) => s + p.nextIndex, 0) / 11)}</b></> : 'Ajoutez votre effectif'}
          </p>
          <Select value={formation} onValueChange={setFormation}>
            <SelectTrigger aria-label="Formation" className="text-link"><SelectValue /></SelectTrigger>
            <SelectContent>
              <SelectItem value="auto">Meilleure formation</SelectItem>
              {FORMATIONS.map((f) => <SelectItem key={f} value={f}>{f}</SelectItem>)}
            </SelectContent>
          </Select>
        </div>
        <div className="relative mx-auto aspect-[68/92] max-h-[76vh] overflow-hidden rounded-[22px] bg-[repeating-linear-gradient(180deg,var(--pitch)_0_9%,var(--pitch-2)_9%_18%)] shadow-[0_20px_50px_-20px_rgba(0,0,0,0.45)]">
          <svg className="absolute inset-0 size-full" viewBox="0 0 68 92" preserveAspectRatio="none" aria-hidden="true" fill="none" stroke="rgba(255,255,255,.45)" strokeWidth=".35">
            <rect x="2" y="2" width="64" height="88" rx="1" /><line x1="2" y1="46" x2="66" y2="46" /><circle cx="34" cy="46" r="7.5" />
            <rect x="15" y="74" width="38" height="16" /><rect x="25" y="84" width="18" height="6" /><rect x="15" y="2" width="38" height="16" /><rect x="25" y="2" width="18" height="6" />
          </svg>
          {res && rows.map(([l, y]) => (
            <div key={l} className="absolute inset-x-0 flex -translate-y-1/2 justify-evenly" style={{ top: `${y}%` }}>
              {res.xi[l].map((p) => (
                <div key={p.id} className="flex w-[22%] max-w-28 flex-col items-center gap-1 text-center text-white">
                  <span className="relative grid size-14 place-items-center">
                    {p.clubJersey
                      ? <img src={p.clubJersey} alt="" className={cn('size-14 object-contain drop-shadow-[0_3px_4px_rgba(0,0,0,.45)]', !p.available && 'opacity-60 grayscale')} />
                      : <span className={cn('size-11 rounded-full shadow-lg ring-2', p.available ? 'ring-white/80' : 'ring-destructive ring-4', l === 'G' ? 'bg-[#5ac8fa]' : 'bg-white')} />}
                    <span className={cn('absolute -bottom-1 left-1/2 -translate-x-1/2 rounded-full px-1.5 text-[12px] font-bold leading-5 tabular shadow ring-1 ring-black/10', p.available ? 'bg-white text-black' : 'bg-destructive text-white')}>{fmt(p.nextIndex, 1)}</span>
                    {res.captain === p.id && <span aria-label="Capitaine" className="absolute -right-0.5 -top-0.5 grid size-5 place-items-center rounded-full bg-amber-400 text-[11px] font-bold text-black shadow">C</span>}
                  </span>
                  <span className="mt-0.5 max-w-full truncate rounded-full bg-black/50 px-2 py-0.5 text-[12px] font-semibold backdrop-blur">{p.name.split(' ').slice(1).join(' ') || p.name}</span>
                  <span className={cn('text-[11px]', p.available ? 'text-white/80' : 'rounded bg-destructive px-1 font-medium text-white')}>{p.available ? `${fixtures.get(p.club) ?? p.club} · ${Math.round(p.playProb * 100)} %` : (p.injury ?? p.newsFlag ?? 'indisponible')}</span>
                </div>
              ))}
            </div>
          ))}
          {!res && <p className="absolute inset-x-8 top-[42%] rounded-2xl bg-black/40 p-4 text-center text-[15px] text-white backdrop-blur">Ajoutez des joueurs, ou générez un effectif depuis Tournoi ou Enchères.</p>}
        </div>
        {res && res.missing > 0 && <p className="section-footer text-destructive">Il manque {res.missing} joueur(s) disponible(s) pour cette formation.</p>}
      </div>

      <div>
        {res && (
          <Section title="Banc" footer="7 remplaçants dont 1 gardien et au moins un D, un M et un A, dans l'ordre à saisir sur MPG (un D est le seul à pouvoir remplacer un D).">
            {res.bench.map((p) => <PlayerRow key={p.id} p={p} right={<span className="text-[15px] tabular">{fmt(p.nextIndex, 1)}</span>} />)}
          </Section>
        )}
        {res && res.subs.length > 0 && (
          <Section title="Changements tactiques" footer="À programmer sur MPG. Seuil sur la note sans bonus : le remplaçant entre si le titulaire fait moins, et s'il a joué. Le seuil retire les bonus que le titulaire perd en sortant (défense, capitaine).">
            {res.subs.map((s) => <Row key={s.playerIn} className="text-[15px]"><span><b>{name(s.playerIn)}</b> pour {name(s.playerOut)}</span><span className="ml-auto tabular text-muted-foreground">si &lt; {fmt(s.below, 1)}</span></Row>)}
          </Section>
        )}
        {res && !tournament && (
          <Section title="Atouts" footer="Points gagnés par match, simulés pour ton équipe contre un adversaire type. Un seul atout par match : joues-en un à chaque match tant qu'il t'en reste, garder le stock pour plus tard ne rapporte rien en simulation. Valise, 4-2-4, Miroir et Tonton Pat' dépendent de l'adversaire.">
            {bonuses.map((b, i) => <Row key={b.name} className="text-[15px]"><span><b>{b.name}</b>{b.target && <> sur {name(b.target)}</>}{i === 0 && <span className="ml-2 text-[13px] text-link">conseillé</span>}</span><span className="ml-auto tabular text-muted-foreground">+{fmt(b.gain, 2)} pt/match</span></Row>)}
            {!bonuses.length && <Row className="text-muted-foreground">Aucun de ces atouts en stock</Row>}
          </Section>
        )}
        {res && !tournament && (
          <Section title="Mon stock d'atouts" footer={known ? undefined : 'Non saisi : tous les atouts sont proposés.'}>
            {ATOUTS.map((a) => (
              <Row key={a} className="text-[15px]">
                <span>{a}</span>
                <Input type="number" inputMode="numeric" min={0} className="ml-auto w-20 text-right" aria-label={`Stock ${a}`} value={stock?.[a] ?? ''} placeholder="–"
                  onChange={(e) => setStock({ ...stock, [a]: Math.max(0, +e.target.value || 0) })} />
              </Row>
            ))}
          </Section>
        )}
        {res && <Button variant="tinted" className="mt-3 w-full" onClick={copy}><Copy /> Copier la compo</Button>}
        <Section title={`Mon effectif · ${mine.length}`}>
          {mine.map((p) => (
            <PlayerRow key={p.id} p={p} />
          ))}
          {!mine.length && <Row className="text-muted-foreground">Effectif vide : synchronise tes équipes MPG depuis l'accueil.</Row>}
        </Section>
        {!players.length && <Empty>Aucun joueur chargé : importez des données dans Compte › Données.</Empty>}
      </div>
    </div>
  );
}
