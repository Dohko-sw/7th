# tools/rd : rapport A/B a partir de `play.log.err`

`rd_report.py` lit un ou deux `play.log.err` (le fichier `logs\play.log.err`
de l'installation, ou une copie de `logs-archive\`) et imprime, par fenetre de
temps, les mesures qui servent a juger un reglage. Python 3 et bibliotheque
standard seulement.

## Usage

```
python -I tools\rd\rd_report.py <A.log.err> [<B.log.err>] [options]

--window N      largeur des fenetres en secondes (defaut 60)
--start M       minutes depuis le debut du log a exclure (defaut 3 : le chargement)
--end M         fin en minutes depuis le debut du log (defaut : tout le fichier)
--fields a,b*   champs de vram_minute_summary a montrer : noms exacts ou prefixes
                termines par `*` (defaut : local_usage_mib, local_accounted_mib,
                nonlocal_usage_mib, mips_kept_mib, depth_uav, depth_uav_*, rr_*,
                shadow_*, mips_hits, mips_misses, mips_rereads, mips_evictions,
                mips_limit_mib ; les compteurs cumules rr_*, mips_hits, mips_misses,
                mips_rereads, mips_evictions et mips_limit_mib quittent la table
                et paraissent dessous en deltas debut/fin de l'intervalle)
--threshold P   seuil du verdict p99 en pour cent (defaut 5)
--top N         zones LARP_CARD_TIMES a lister (defaut 10)
--csv           sortie CSV (une ligne par fenetre et par fichier, puis les deltas)
```

Tests : `cd tools\rd` puis `python -I -m unittest`.

## Ce que montre une ligne de la table

Une ligne par fenetre (`win` : debut de la fenetre en minutes:secondes depuis la
premiere ligne du log ; `n` : lignes d'image de 5 s lues).

| Colonne | Source | Calcul |
|---|---|---|
| `fps` | ligne `{fps} fps, {ms} ms/frame ...` | moyenne des lignes de 5 s |
| `p50` `p95` `p99` | ligne `times between presents over N frames: ... median, 95th percentile, 99th` | moyenne des percentiles des fenetres de 5 s, ponderee par leur nombre d'images (un p99 moyenne n'est pas le p99 global, mais il se compare d'un log a l'autre) |
| `max` | `longest` de la meme ligne | le plus long de la fenetre |
| `draws` | `N draws/frame` | moyenne |
| `prep` | `({ms} ms preparing: ...)` | moyenne, ms CPU de preparation par image |
| `busy` | `the card about N% busy` (LARP_CARD_CLOCK, par defaut ON depuis le lot E1) | moyenne ; `-` si le log dit `busy share unknown (no card clock)` |
| `focused` | `focused=0/1` en queue de ligne d'image | part des lignes avec le focus (1.00 = toujours) |
| `cap` | `cap=none`, `cap=<fps>`, `cap=unfocused:<fps>`, `cap=shown:<fps>` | la valeur la plus frequente ; dans les deltas, `A>B` si elle change |
| `fg` | `fg=<n>x` | multiplicateur FG effectif (images montrees par image du titre) |
| `lists` | `lists/frame=` | listes de commandes soumises par image (ExecuteCommandLists, toutes files) |
| `barriers` | `barriers/frame=` | appels `Barrier` enregistres par image (`barriers.rs`) |
| `ecl` | `ecl/frame=` | appels `ExecuteCommandLists` par image (build du 2026-12-27 ; 50 a 80 us d'ordonnancement OS chacun) |
| `idle_behind` | `idle_behind_us=` | ms par image ou rien n'est en file sur la carte pendant que le thread de soumission prepare encore (build du 2026-12-27) |
| `idle_title` | `idle_title=` | ms par image ou rien n'est en file sur la carte parce que le titre n'a pas soumis (build du 2026-12-27) |
| `cores` | `cpu_minute_summary process_cores=` | moyenne des minutes de la fenetre |
| champs VRAM | `vram_minute_summary` | dernier echantillon de la fenetre (valeur avant le `/` s'il y en a un) |
| `top_threads` | `cpu_minute_summary top="..."` | les trois threads les plus occupes (ms cumulees sur la fenetre) |

Si le log contient les lignes `the card's time by what ran (LARP_CARD_TIMES)`,
les `--top` zones les plus lourdes (ms par image, moyenne sur l'intervalle) sont
listees sous la table.

Un log d'une version sans la queue de ligne d'image (avant le lot E1) se lit
quand meme : les colonnes `busy`, `focused`, `cap`, `fg`, `lists`, `barriers`
affichent `-`.

## Avec deux fichiers

Le script imprime la table de A, celle de B, puis `B - A` par fenetre (meme
index de fenetre dans les deux logs : les deux sessions doivent suivre le meme
trajet au meme rythme), puis une ligne par fichier sur tout l'intervalle et le
verdict :

```
verdict : p99 40.58 -> 36.10 ms (-11.0 %, seuil 5 %) : MIEUX ; fps moyen 29.2 -> 31.4 (+7.5 %)
```

`MIEUX` si le p99 de B baisse d'au moins `--threshold` pour cent, `PIRE` s'il
monte d'autant, `EGAL` entre les deux. Le fps moyen est rappele a titre
d'information : un plafond actif (`cap`) le rend muet.

## Protocole A/B

1. Un seul reglage change entre A et B (variable `LARP_*`, cle de `lmb.toml`,
   fichier de remplacement). Tout le reste identique : build, pilote, profil.
2. Fenetre au premier plan pendant toute la mesure et `LARP_UNFOCUSED_FPS=0`
   (ou non defini). La colonne `focused` doit rester a 1.00 et `cap` a `none`
   (ou au plafond voulu, le meme dans A et B). Une session a `cap=unfocused:30`
   ne vaut pas comme reference.
3. Generation d'images fixe : meme reglage FG dans A et B, et la colonne `fg`
   identique. Comparer un `fg=1x` a un `fg=2x` compare le FG, pas le reglage.
4. Dix minutes de jeu au moins par session, meme trajet, meme heure du jour dans
   le jeu, memes conditions (meteo, densite). Exclure le chargement : le defaut
   `--start 3` ignore les trois premieres minutes ; ajuster si le chargement est
   plus long (regarder la colonne `draws` : elle est basse pendant les menus).
5. Pour savoir si la limite est CPU ou GPU : `busy` proche de 100 et `prep`
   faible = GPU ; `busy` bas et `cores` ou `prep` hauts = CPU. `LARP_CARD_TIMES=1`
   ajoute les zones GPU (intrusif : a reserver aux sessions de diagnostic, pas
   aux mesures de reference).
6. Garder une copie du `play.log.err` de chaque session (`logs-archive\<date>-<reglage>\`)
   avant de relancer le jeu : le fichier est ecrase au lancement suivant.
7. Juger sur `p99` et `p95` d'abord (regularite), `fps` ensuite, et verifier que
   `draws`, `lists` et `barriers` sont comparables entre A et B : un ecart
   important dit que les deux sessions n'ont pas rendu la meme chose.

## `bench_ab.py` : comparer des dossiers du benchmark natif

```
python -I tools\rd\bench_ab.py C:\Game\7th\benchmarks\<A> C:\Game\7th\benchmarks\<B> [--scenes]
```

Le premier dossier est la reference. Pour chaque autre : fps, 1 % low, p99,
CPU et GPU par image reelle (p50/p95, depuis `frames.csv`), part d'images
limitees CPU, accrocs > 50 ms, pipelines manquants, puis les deltas en pour
cent du temps d'image (negatif = plus rapide), les variables `LARP_*` qui
different entre les deux `run.json`. Si le parcours n'est pas le meme
(autre `route_hash`, par exemple 6 zones contre 10), l'ensemble est compare
sur les scenes de meme nom seulement, avec un avertissement. Tests : `cd tools\rd` puis `python -I -m unittest`.
