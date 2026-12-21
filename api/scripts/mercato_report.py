#!/usr/bin/env python3
"""Rapport sur les vrais mercatos (`mercato_log`) : estimation des prix et marge d'enchères.

    python3 api/scripts/mercato_report.py                 # lit la base de prod par ssh
    python3 api/scripts/mercato_report.py export.json     # ou un export déjà fait

Estimation de base = `market_ratio` et `auctionAvg` d'`estimate_prices` (optimizer.rs), sans la marge
ni l'historique de la ligue. À garder en phase si l'estimateur change.
"""
import json, os, statistics as st, subprocess, sys

QUERY = r"""
const out={sales:[],plans:[],players:{},mine:[]};
db.mercato_log.find({kind:"sales"}).sort({at:1}).forEach(d=>{ if((d.sales||[]).length) out.sales.push({league:d.league,src:d.src,round:Number(d.round),managers:Number(d.managers),at:d.at,sales:d.sales}); });
db.mercato_log.find({kind:"plan"}).sort({at:1}).forEach(d=>out.plans.push({league:d.league,at:d.at,style:d.style,budgetLeft:d.budgetLeft,bids:d.bids}));
db.drafts.find({mpg:true}).forEach(d=>(d.owned||[]).forEach(o=>out.mine.push(o.id)));
const ids=new Set(); out.sales.forEach(s=>s.sales.forEach(x=>ids.add(x.id))); out.plans.forEach(p=>p.bids.forEach(x=>ids.add(x.id)));
db.players.find({id:{$in:[...ids]}}).forEach(p=>out.players[p.id]={pos:p.position,cote:p.cote,aa:p.auctionAvg,name:p.name});
print(JSON.stringify(out));
"""
SSH = ["ssh", "-i", os.path.expanduser("~/.ssh/id_ed25519_perso"), "root@217.154.117.179"]

if len(sys.argv) > 1:
    d = json.load(open(sys.argv[1]))
else:
    js = QUERY.replace("\n", " ")
    raw = subprocess.run(SSH + [f"docker exec mpg-coach-mongo-1 mongosh mpg --quiet --eval '{js}'"],
                         capture_output=True, text=True, check=True).stdout
    d = json.loads(raw)
P = d["players"]
LINE_RATIO = {"G": 1.07, "D": 1.10, "M": 1.12, "A": 1.28}


def base(p):
    r = LINE_RATIO[p["pos"][0]] * (1.3 if p["cote"] >= 40 else 1.1 if p["cote"] >= 30 else 1.0)
    if p.get("aa") and p["cote"] > 0:
        r = 0.3 * r + 0.7 * p["aa"] / p["cote"]
    return p["cote"] * r


def q(xs):
    xs = sorted(xs); n = len(xs)
    return f"n={n:3d} méd={st.median(xs):.2f} moy={st.mean(xs):.2f} σ={st.pstdev(xs):.2f} p90={xs[min(n - 1, 9 * n // 10)]:.2f}"


for src in dict.fromkeys(s["src"] for s in d["sales"]):
    snaps = [s for s in d["sales"] if s["src"] == src]
    first, final = {}, {}
    for s in snaps:
        for x in s["sales"]:
            first.setdefault(x["id"], s["round"] - 1)  # vu au tour r = acheté au tour r-1
            final[x["id"]] = x
    mine = {i for i, x in final.items() if x.get("mine")} | (set(d["mine"]) & set(final))
    last = snaps[-1]
    print(f"\n=== {last['league']} {src} : {len(final)} ventes, {last['managers']} managers, tour {last['round']}, "
          f"dépensé {sum(x['price'] for x in final.values()):.0f} sur {500 * last['managers']}")
    rows = [(i, x["price"], P[i]) for i, x in final.items() if i in P]
    print("prix/cote      ", q([pr / p["cote"] for _, pr, p in rows]))
    print("prix/estimation", q([pr / base(p) for _, pr, p in rows]))
    for L in "GDMA":
        r = [(pr, p) for _, pr, p in rows if p["pos"][0] == L]
        if r:
            print(f"  {L} prix/cote", q([pr / p["cote"] for pr, p in r]), f"| /estim {st.median([pr / base(p) for pr, p in r]):.2f}")
    for R in sorted(set(first.values())):
        r = [(final[i]["price"], P[i]) for i in final if first[i] == R and i in P]
        print(f"  acheté au tour ≤{R}:", q([pr / p["cote"] for pr, p in r]), f"| /estim {st.median([pr / base(p) for pr, p in r]):.2f}")
    if mine:
        print(f"  mes achats : {len(mine)} pour {sum(final[i]['price'] for i in mine):.0f}")
    top = sorted(rows, key=lambda r: -r[1] / base(r[2]))[:6]
    print("  surenchères :", ", ".join(f"{p['name']} {pr:.0f} (cote {p['cote']}, estim {base(p):.0f})" for _, pr, p in top))
    # marge : mise = marge × estimation, contre le prix gagnant des autres au premier tour vu
    r0 = min(first.values())
    others = [(final[i]["price"], P[i]) for i in final if first[i] == r0 and i in P and i not in mine]
    if others:
        print(f"  marge, contre {len(others)} prix gagnants des autres au tour ≤{r0} :")
        for m in (1.0, 1.1, 1.2, 1.3):
            won = [(round(m * base(p)), pr) for pr, p in others if round(m * base(p)) > pr]
            print(f"    {m} : gagnées {len(won) / len(others):.0%}, payé {st.mean([b / pr - 1 for b, pr in won] or [0]):+.0%} au-dessus du prix gagnant")
