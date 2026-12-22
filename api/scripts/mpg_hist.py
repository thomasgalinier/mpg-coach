#!/usr/bin/env python3
"""Saisons passées de l'API MPG (fiches joueur `championship-player-stats/{id}/{saison}`) converties au format
JSON de MPG Stats, pour le banc d'essai : python3 mpg_hist.py <fiches> <sortie>
<fiches>/{saison}/{id}.json -> <sortie>/{saison}/{Ligue-1,Premier-League,Liga,Serie-A}.json
Cote à chaque journée dans `rh`, notes / buts / CSC / minutes par match, saison d'avant pour `prev_season`."""
import json, os, sys
from datetime import datetime

CHAMPS = {"1": "Ligue-1", "2": "Premier-League", "3": "Liga", "5": "Serie-A"}
POS = {10: "G", 20: "DC", 21: "DL", 30: "MD", 31: "MO", 40: "A"}
num = lambda s: int(s.rsplit("_", 1)[-1])
ts = lambda s: int(datetime.fromisoformat(s.replace("Z", "+00:00")).timestamp())
src, out = sys.argv[1], sys.argv[2]

def load(season):
    d = f"{src}/{season}"
    if not os.path.isdir(d):
        return {}
    res = {}
    for f in os.listdir(d):
        j = json.load(open(f"{d}/{f}"))
        if j:
            res[f[:-5]] = j
    return res

def season_part(j, champ, season, sign):
    """(événements, perfs, club, cotes) d'un joueur pour un championnat et une saison."""
    c = (j.get("championships") or {}).get(champ)
    if not c:
        return {}, [], None, []
    ev, perfs, club, quots = {}, [], None, []
    for cid, cl in (c.get("clubs") or {}).items():
        for m in cl.get("matches", []):
            i, gw = num(m["matchId"]), m["gameWeekNumber"]
            h, a = m["home"], m["away"]
            ev[i] = {"i": i, "d": gw, "s": season, "dB": ts(m["date"]), "t1": num(h["clubId"]), "t2": num(a["clubId"]),
                     "t1s": h.get("score"), "t2s": a.get("score")}
            p = m.get("playerPerformance") or {}
            if p.get("status") == 1:
                perfs.append({"n": p.get("rating"), "e": i, "D": sign * gw, "s": 1 if p.get("compositionStatus") == 2 else 0,
                              "g": p.get("goals", 0), "a": p.get("ownGoals", 0), "m": p.get("minutesPlayed", 0)})
            club = num(cid)
        quots += [(ts(q["date"]), q["quotation"]) for q in cl.get("quotations", [])]
    return ev, perfs, club, sorted(quots)

for season in sorted(os.listdir(src)):
    cur, prev = load(int(season)), load(int(season) - 1)
    for champ, name in CHAMPS.items():
        events, players, clubs = {}, [], set()
        for pid, j in cur.items():
            ev, perfs, club, quots = season_part(j, champ, int(season), 1)
            if club is None or not quots:
                continue
            events.update(ev)
            pev, pperfs, _, _ = season_part(prev.get(pid) or {}, champ, int(season) - 1, -1)
            events.update(pev)
            rh = [{"d": d, "f": f, "t": t} for (_, f), (d, t) in zip(quots, quots[1:]) if f != t]
            pos = POS.get(j.get("ultraPosition"))
            if not pos:
                continue
            players.append({"k": num(pid), "n": pid, "fp": pos, "c": club, "r": quots[-1][1], "rh": rh, "p": perfs + pperfs})
        cur_ev = [e for e in events.values() if e["s"] == int(season)]
        if not cur_ev:
            continue
        for e in cur_ev:
            clubs |= {e["t1"], e["t2"]}
        dump = {"mL": {"aS": {"i": int(season), "c": sorted(clubs), "cD": {"d": max(e["d"] for e in cur_ev)}}},
                "c": [{"i": c, "n": str(c), "a": str(c)} for c in sorted(clubs)],
                "p": players, "e": list(events.values())}
        os.makedirs(f"{out}/{season}", exist_ok=True)
        json.dump(dump, open(f"{out}/{season}/{name}.json", "w"))
        print(season, name, len(players), "joueurs", len(cur_ev), "matchs")
