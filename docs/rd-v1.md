# R&D moteur 7th 1.0 : journal

Objectif fixé par l'utilisateur, non négociable : 60 images par seconde
réelles (sans génération d'images) dans les scènes de rue lourdes, 1080p,
DLSS balanced + Ray Reconstruction, RTX 5070 Ti, sans régression visuelle ;
et mieux là où la qualité pèche (grain des reflets sur route mouillée,
vitrines et eau ; ombres bruitées ou instables ; accrocs en conduite).

Ce journal tient, par lot : la piste, la source, le changement
(`fichier:ligne`), la mesure (fps moyen, 1 % low, hitches, VRAM) ou l'échec
et pourquoi. Les notes brutes des explorations sont dans le dossier de notes
partagé de la session (`side-session-notes/.../rd-v1-*.md`). Round précédent
(base 0.8.1) : `docs/rd-moteur.md`. Agenda de départ : `docs/rd-next.md`.

## 1. Point de départ mesuré (27/12, build 05:05, base 0.9.0)

Source : `C:\Game\7th\logs-archive\2026-12-27-090-first-session\play.log.err`
et `C:\Game\7th\logs\play.log.err.prev` (même journée). Lignes
`larp_gpu::host: ... fps` en rue, fenêtre au premier plan (`focused=1
cap=none`), FG 2x via Streamline, 49 fenêtres de 5 s au-dessus de 5000 draws :

| Mesure | Valeur |
|---|---|
| fps réels (moyenne des fenêtres) | 27,2 (21 à 32) |
| temps d'image | 37,3 ms |
| draws par image | 8 900 (7 000 à 12 300) |
| `preparing` (thread de soumission) | 4,8 ms (max 9,3) |
| carte occupée (`LARP_CARD_CLOCK`) | 57 % (46 à 72) |
| listes / barrières par image | 191 / 834 |
| `process_cores` (20 threads logiques) | 13 à 15 |

Lecture : la carte attend 43 % du temps, soit environ 16 ms par image où
rien de nôtre n'est en file. Si la carte était seule limite, le GPU
donnerait environ 47 fps. Le goulot est côté CPU : 93 % du temps processeur
est sur les threads du titre (`cpu_minute_summary` : `unnamed_ms` 733 s
contre `named_ms` 57 s par minute), et c'est sur ces threads que notre
traduction D3D12 s'exécute, en ligne, au moment où le titre enregistre ses
listes. Le seul profil complet du dépôt (Ryzen 5700X3D, `docs/rea-cpu-handoff.md`)
donnait titre 49,8 %, couche 25,8 %, pilote NVIDIA 10,5 %, noyau 7,2 %.

Deux corrections au brief, relevées dans les logs et la configuration :

- Le `lmb.toml` installé dit `launcher_preset = "series_x"`,
  `upscaler_mode = "quality"`, `rr_mode = "default"` ; le log dit
  `Ray Reconstruction: off -> off` et un rendu 1280x720. Les 25 à 38 fps
  ci-dessus sont donc mesurés SANS Ray Reconstruction. Question posée à
  l'utilisateur ; la configuration de référence doit être fixée avant le
  run VItals de référence.
- Sur la disposition hébergée de la 0.9.0, la chaîne de guides de Ray
  Reconstruction n'a plus de producteur : `register_front_door_guides`
  n'est appelé que par `apps/larp/src/native/reflection_cut.rs`, module de
  la disposition native. RR activé retomberait en Super Resolution
  (`crates/larp-gpu/src/upscaler/control.rs:1580`, ligne « Super Resolution
  fallback (no native guides) »). C'est une régression du portage 0.9.0 par
  rapport à la 0.8.1, qui faisait tourner RR en hébergé. Confirmé en jeu le
  27/12 à 05:43 (session series_x / quality 1280x720 -> 1920x1080, RR « on ->
  on », FG `dlss_streamline 2x`, Reflex boost) : `DLSS Ray Reconstruction:
  Super Resolution fallback (no native guides)` seize secondes après le
  premier Present, puis « sustained Super Resolution fallback; title
  reflection denoisers restored ». Corrigé par le lot RR.

Décision de l'utilisateur (27/12, relayée par la session coordinatrice) :
d'abord « ps5_pro + RR » (préréglage `ps5_pro`, DLSS balanced, Ray
Reconstruction activée, FG 2x, 1080p), puis, mot pour mot, « j'ai créé un
réglage donc ça sera avec lui » : la référence est son propre réglage du
launcher, à relever dans `play.log.err` (lignes `settings lmb.toml: LARP_*`,
`Ray Reconstruction:`, `DLSS:`) à sa prochaine session. Les deux runs VItals
ci-dessous (series_x / quality / RR off) ne sont que des points de
comparaison ; la référence définitive se fait une fois le lot RR installé
(sinon RR retombe en Super Resolution) et le lot V en place (sinon les faits
ne couvrent pas les images).

### 1.1 Run VItals de comparaison (27/12 05:19, `%LOCALAPPDATA%\VItals\results\20261227-051914`)

Route « Leonida », 115 s, build 0.9.0-7th+5b30a02, series_x / quality /
RR off / FG 2x, graphe en direct activé (surcoût), un point de caméra sans
sol (run marqué non comparable par VItals). Images réelles : 4218.

| Mesure | Valeur |
|---|---|
| fps moyen (images réelles) | 36,7 |
| 1 % low / 0,1 % low | 20,3 / 17,6 |
| p50 / p95 / p99 | 31,1 / 39,9 / 45,6 ms |
| pire image | 67,8 ms |
| accrocs (> 50 ms sans Present) | 8, tous « cause inconnue » |
| par scène (fps / 1 % low) | Star Island en vitesse 30,0 / 17,9 (6 accrocs) ; Ocean Beach 34,5 ; Bayside pluie 34,1 ; Key Lento 33,8 ; marais 53,0 |
| faits vitals-host (1303 lignes) | `runtime_cpu_ms` médian 28,8 contre `runtime_gpu_ms` 20,7 ; draws médian 5392 (max 8615) ; `shader_misses` 0 à 3 ; copies 0,09 ms |

Second run (05:29, `20261227-052927`, même route, même build) : 4980 images
réelles, 43,3 fps moyen, 1 % low 21,6, p99 43,1 ms, pire 78,6 ms ; VItals
note que la fenêtre n'avait pas toujours le focus et compte 931 accrocs dont
583 dans le marais (à prendre avec prudence) ; couverture des faits
2611/13019, toujours partielle.

Lecture : CPU-bound confirmé (28,8 ms de CPU pour 20,7 de GPU par image).
Problème de mesure : les faits n'étaient attachés qu'à 1303 des 14571
lignes de `frames.csv`, aucune des six images les plus lentes, et VItals
notait « VItals and the game counted different numbers of frames » :
corrigé par le lot V.

Pour atteindre 60 fps il faut à la fois une image CPU sous 16,7 ms (contre
37 aujourd'hui, dont une grande part dans le titre lui-même) et une image GPU
sous 16,7 ms (environ 21 ms de travail GPU aujourd'hui à 1280x720 sans RR, FG
compris). Les deux sont nécessaires ; le CPU est le premier mur.

### 1.2 Run de référence (27/12 06:33Z, build 06:04Z = commit 4a70f97, `results\20261227-063346`)

Réglage de l'utilisateur (bloc `Settings pipeline` du log) : DLSS, Ray
Reconstruction on, génération d'images `dlss_streamline 2x`, Reflex boost,
1920x1080, VItals 0.3.4 avec le graphe en direct (note du rapport). Durée
115 s, cinq scènes (Ocean Beach, Bayside in the rain, Star Island at speed,
Key Lento at sunset, Swamp at dawn). Le rapport VItals lui-même est à
écarter (« counted different numbers of frames ») : il compte 7 228 images
réelles là où le jeu en compte ~3 600, voir lot V. Chiffres recalculés à
partir de `frames.csv` (lignes réelles dédoublonnées, soit 3 807 images) :

| Scène | images | fps moyen | 1 % low | p99 | pire |
|---|---|---|---|---|---|
| Ocean Beach | 776 | 31,6 | 21,6 | 44,5 ms | 48,9 ms |
| Bayside in the rain | 816 | 33,2 | 25,5 | 36,9 ms | 42,5 ms |
| Star Island at speed | 564 | 28,6 | 18,8 | 50,8 ms | 55,6 ms |
| Key Lento at sunset | 780 | 31,7 | 22,0 | 43,8 ms | 48,9 ms |
| Swamp at dawn | 871 | 44,4 | 27,4 | 35,2 ms | 38,7 ms |
| **Toutes** | 3 807 | **33,7** | **20,8** | **44,7 ms** | 55,6 ms |

Faits du runtime (3 803 enregistrements d'images réelles distincts, 97 % des
lignes couvertes contre 9 % avant le lot V) : CPU p50/p90/p99 = 30,5 / 36,0 /
42,3 ms ; GPU p50/p90/p99 = 18,8 / 22,2 / 25,5 ms ; 98 % des images sont
limitées par le CPU ; 6 100 draws par image en médiane ; ~14 soumissions
(`ecl/frame`) par image. Les six pires images (50 à 56 ms, toutes à Star
Island en conduite) ont un CPU de 33 à 50 ms pour un GPU de 15 à 25 ms et
aucun shader manquant : accrocs CPU, pas de compilation.

RR n'était **pas** active pendant ce run : repli SR dès 06:30:50 pour
« ambiguous plane-0 layout (diffuse albedo) » (voir lot RR, 2e partie). La
référence « réglage de l'utilisateur avec RR » reste donc à faire sur le
build suivant.

### 1.3 Runs sur le build 1b (27/12, fins à 08:09Z et 08:12Z, binaire e81983c + overlay v2 de la coordination)

Même réglage (DLSS, RR on, FG Streamline 2x demandé, 1080p), mêmes cinq
scènes, 115 s chacun. **RR active pour la première fois** (lot RR, 2e
partie) : le log porte `rr guides: ... evaluate entry is detoured`, la mise en
place du décodage des guides (`guide decode pass is made toksvig_strength=1.0`,
filtre de distance de hit, masque de biais, exposition du titre) et aucun
`Super Resolution fallback` ni `no known layout for a guide input` sur toute
la session. Le run 08:12 s'est fait **sans génération d'images** : l'utilisateur l'a
coupée en jeu entre les deux (`Streamline: DLSS Frame Generation switched
on=false` à 08:09:40Z, puis un Present par image, `dlssg_shown_per_frame=1`). Rapports VItals toujours à écarter
(double comptage, lot V) ; chiffres recalculés sur `frames.csv` :

| | 06:33 (RR en repli, FG 2x) | 08:09 (RR active, FG 2x) | 08:12 (RR active, sans FG) |
|---|---|---|---|
| fps moyen réel | 33,7 | 35,6 | 35,3 |
| 1 % low | 20,8 | 20,1 | 23,2 |
| p99 / pire image | 44,7 / 55,6 ms | 47,7 / 53,9 ms | 40,9 / 48,7 ms |
| images > 50 ms | 7 | 13 | 0 |
| CPU p50 / p99 | 30,5 / 42,3 ms | 28,7 / 41,7 ms | 27,7 / 39,9 ms |
| GPU p50 / p99 | 18,8 / 25,5 ms | 20,1 / 26,2 ms | 18,8 / 25,0 ms |
| images limitées CPU | 98 % | 85 % | 92 % |
| Star Island (conduite) | 28,6 fps, 1 % low 18,8 | 29,3 / 18,9 | 29,1 / 21,2 |
| Marais | 44,4 fps | 46,9 | 47,3 |

Lecture : RR coûte ~1,3 ms de GPU par image (20,1 contre 18,8 ms à FG
égale) et ne change pas le fps réel, qui reste tenu par le CPU (28 à 30 ms
médians, 6 000 draws). La génération d'images coûte ~1 ms de CPU et ~1,3 ms
de GPU par image réelle et double les accrocs au-dessus de 50 ms (13 contre
0) ; sans elle le 1 % low monte de 20 à 23. L'écart vers 60 fps est inchangé :
tout est dans le CPU.

### 1.4 Référence 1.0 : benchmark natif sans génération d'images (27/12 10:36Z, `C:\Game\7th\benchmarks\20261227-103640`)

Direction fixée par l'utilisateur le 27/12 : la 1.0 doit apporter un vrai
gain **sans génération d'images** et sans perte de qualité ; la FG n'est
plus qu'un confort optionnel. Toutes les comparaisons se font désormais sur
le benchmark natif de la coordination (parcours scripté `leonida-7th`, six
zones de 15 s, une ligne par image réelle au niveau du moteur, dossiers
`run.json` / `frames.csv` / `rapport.txt`), à réglage égal : DLSS qualité +
RR, FG off, Reflex boost, 1080p 240 Hz, PC bindless off, build ae27db2.

| Scène | images | fps | CPU p50 / p95 (ms) | GPU p50 / p95 (ms) | draws p50 | images CPU > GPU |
|---|---|---|---|---|---|---|
| Autoroute sous la pluie | 495 | 33,0 | 28,3 / 38,0 | 19,4 / 25,0 | 6 403 | 99 % |
| Centre-ville, jour vers nuit | 460 | 30,7 | 31,3 / 36,6 | 19,2 / 22,6 | 6 084 | 100 % |
| Plage et océan | 540 | 35,9 | 26,2 / 31,1 | 22,0 / 25,2 | 7 113 | 96 % |
| Port à l'aube | 543 | 36,2 | 25,7 / 32,8 | 19,2 / 23,4 | 6 540 | 99 % |
| Ruelle de nuit, orage | 434 | 28,9 | 32,5 / 40,8 | 19,3 / 23,1 | 5 998 | 100 % |
| Néons du club, nuit pluvieuse | 505 | 33,7 | 30,2 / 35,1 | 18,5 / 22,1 | 5 068 | 99 % |
| **Ensemble** | 2 977 | **33,1** | **28,9 / 36,1** | **19,6 / 24,1** | 6 328 | 99 % |

1 % low 21,6, 0,1 % low 17,0, p99 42,6 ms, pire 61,6 ms, 4 accrocs
(> 50 ms, aucun lié à un pipeline manquant : `shader_misses` 2 sur le run,
`pso_blocked_ms` 16 ms en tout), 252 micro-saccades. Temps d'image moins
max(CPU, GPU) : 1,2 ms en médiane, 5,6 ms au p95, donc l'image est le CPU
plus une marge de synchronisation. Lecture : **le mur est le CPU sur 99 %
des images**, 29 ms médian là où 60 fps en demandent 16,7 ; le GPU est à
19,6 ms avec RR, soit lui aussi 3 ms au-dessus de la cible, mais caché
derrière le CPU. La ruelle de nuit sous l'orage (32,5 ms CPU, 5 998 draws)
et le centre-ville (31,3 ms) sont les scènes à suivre pour les lots CPU ;
la plage (22 ms GPU, 7 113 draws) pour les lots GPU. Le log de ce run porte
RR active (détour de `evaluate` en place, aucun repli) et la trace VItals
`presents_ours=13424, autre chaîne 0, imbriqués 0`.

### 1.5 Référence 1.0 sur le build c73877f, parcours à 10 zones (27/12 11:38Z, `benchmarks\20261227-113839`)

Le build c73877f (benchmark à phases, parcours étendu à 10 zones de 15 s)
remplace ae27db2 ; le parcours change d'empreinte, donc nouvelle référence,
même réglage (DLSS qualité + RR, FG off, Reflex boost, 1080p). Le premier run
sur ce build (`113424`) a reconstruit 19 pipelines et la caméra est restée
bloquée 1 373 images : jeté. Le second (`113839`) est la référence.

| Scène | fps | CPU p50 (ms) | dont fenêtre d'envoi | GPU p50 (ms) | draws p50 | 1 % low |
|---|---|---|---|---|---|---|
| Autoroute sous la pluie | 33,1 | 28,7 | 27,2 | 21,1 | 6 463 | 23,8 |
| Centre-ville, jour vers nuit | 31,4 | 30,6 | 29,1 | 20,8 | 5 994 | 25,4 |
| Plage et océan | 36,1 | 26,4 | 26,0 | 23,6 | 6 967 | 27,9 |
| Port à l'aube | 35,4 | 26,3 | 25,7 | 20,1 | 6 537 | 25,3 |
| Ruelle de nuit, orage | 31,5 | 30,4 | 29,5 | 20,2 | 6 397 | 26,4 |
| Néons du club, nuit pluvieuse | 34,0 | 29,4 | 28,7 | 19,1 | 5 077 | 24,0 |
| Balcon, fougères et arbres | 33,9 | 28,2 | 27,9 | 21,1 | 8 506 | 29,3 |
| **Miroirs du centre-ville, orage** | **26,0** | **37,0** | 36,7 | 17,1 | **4 505** | 21,9 |
| Belvédère, soleil et ombres | 50,6 | 18,6 | 18,5 | 13,8 | 2 087 | 41,8 |
| Autoroute à pleine vitesse | 30,0 | 30,6 (p95 43,4) | 28,7 | 21,5 | 6 519 | 20,2 |
| **Ensemble** | **34,2** | **28,4** (p95 37,5) | 27,5 | 20,2 (p95 25,1) | 6 315 | 22,1 |

5 139 images en 150 s, 0,1 % low 20,2, p99 42,5 ms, pire 50,6 ms, 3
accrocs, 289 micro-saccades, 5 images sur pipeline manquant, VRAM 7,3 à
7,4 Go (budget 14,9), RAM 21,6 à 22,3 Go. Phases du moteur par image :
jeu 0,9 ms (début des phases du titre jusqu'au premier envoi), fenêtre
d'envoi 27,2 ms (du premier au dernier `Host::submit` de l'image), attente
du Present 1,1 ms ; PSO 0,0, streaming 0,3 ; 10 envois par image, le plus
long 1,2 ms en médiane (4,2 au p95) ; `preparing` 2,2 ms dans la ligne
d'image. Lecture :

- Contre la référence ae27db2 sur les six scènes communes (`bench_ab.py`) :
  -1,6 % de temps d'image, CPU -0,2 ms, **GPU +1,1 ms** sur toutes les
  scènes (+0,5 à +1,6), à variables `LARP_*` identiques. Le CPU cache cet
  écart GPU ; à surveiller sur le prochain build de la coordination (panneau
  F10 v3, enregistrement du benchmark) : variance d'un run à l'autre ou
  coût réel, un second run de référence le dira.
- **La fenêtre d'envoi couvre 96 % du CPU** : les threads du titre
  enregistrent et soumettent des listes pendant tout le temps d'image ; le
  travail « jeu » avant le premier envoi est négligeable. Cette fenêtre ne
  dit pas ce qui est dedans (enregistrement du titre, notre traduction en
  ligne, notre soumission) : la somme des durées d'envoi n'est pas
  enregistrée, seulement le maximum (1,2 ms) et `preparing` (2,2 ms). Ce
  qu'il manque reste la chronologie par image (`LARP_PHASE_LOG`), §4 lot 3
  point 7.
- **Les miroirs du centre-ville sous l'orage sont la scène à expliquer** :
  37 ms de CPU pour 4 505 draws, GPU 17 ms. Le CPU n'y suit pas les draws
  (corrélation CPU/draws 0,54 sur le run, 0,63 avec le GPU) : quelque chose
  que la scène à miroirs demande plus que les autres (listes, barrières,
  instances RT, lectures de ressources) coûte 8 à 10 ms de plus. Première
  cible de la chronologie par image.
- Le belvédère (2 087 draws) tient 50,6 fps avec 18,6 ms CPU : même à un
  tiers des draws, le CPU reste au-dessus de 16,7 ms, donc une part fixe
  d'au moins ~12 ms par image ne dépend pas du nombre de draws.
- Contre `113424` (même build, pipelines en reconstruction, caméra bloquée
  1 373 images) : +3,6 % fps, accrocs 3 contre 13 ; les 19 pipelines
  manquants du premier run expliquent ses accrocs : règle confirmée, le
  premier run après un nouveau build se jette.

## 2. Recherche (sources et pourquoi elles s'appliquent)

Soumission et CPU :

- NVIDIA, « Advanced API Performance: Command Buffers »
  (https://developer.nvidia.com/blog/advanced-api-performance-command-buffers/) :
  viser 5 à 10 `ExecuteCommandLists` par image ; l'OS met 50 à 80 µs à
  ordonnancer la soumission suivante, une liste plus courte que cela laisse
  une bulle dans la file matérielle. Chez nous : 191 listes par image ; le
  nombre d'appels ECL n'était pas dans la ligne d'image (ajouté, lot 0).
- AMD, « Practical DX12 Programming Model » (GDC 2016,
  https://gpuopen.com/wp-content/uploads/2016/03/Practical_DX12_Programming_Model_and_Hardware_Capabilities.pdf) :
  15 à 30 listes et 5 à 10 ECL par image, au moins 200 µs de travail GPU par ECL.
- NVIDIA, « Advanced API Performance: Descriptors »
  (https://developer.nvidia.com/blog/advanced-api-performance-descriptors) :
  tables bindless, descripteurs persistants à décalage connu, « virtually
  eliminates the need for copying descriptors » ; constantes racine plus
  rapides que les tables. C'est exactement ce que fait le mode identité du
  PC bindless de la 0.9.0 (lot 1).
- NVIDIA, « Advanced API Performance: Barriers »
  (https://developer.nvidia.com/blog/advanced-api-performance-barriers) :
  grouper les barrières en un appel, éviter les transitions lecture vers
  lecture, barrières fractionnées. Chez nous : 834 appels `Barrier` par image,
  non groupés par défaut (`LARP_DEEP_BARRIERS` fait trois choses dont une
  rétrécit les portées, refusée pour risque de corruption).
- Microsoft, « D3D12 Enhanced Barriers »
  (https://microsoft.github.io/DirectX-Specs/d3d/D3D12EnhancedBarriers.html) :
  déjà utilisées par `crates/larp-gpu/src/barriers.rs`.
- NVIDIA, « Advanced API Performance: Async Compute and Overlap »
  (https://developer.nvidia.com/blog/advanced-api-performance-async-compute-and-overlap) :
  les constructions de structures d'accélération sont le candidat type pour
  la file compute ; enregistrer `BuildRaytracingAccelerationStructure` sur
  un thread à part. Chez nous : `LARP_ASYNC_BLAS` existe, off (refuse
  compaction et requêtes post-build), environ 5 builds + 16 mises à jour +
  4 compactions par image en conduite.
- DXVK 1.2 (https://github.com/doitsujin/dxvk/releases/tag/v1.2) et
  vkd3d-proton (fils de discussion wine-devel) : soumission sur un thread à
  part, soumissions plus fréquentes pour remplir la file ; chez nous
  l'équivalent est `LARP_DEFER_LISTS` (threads de traduction) dont le mode
  `auto` choisit par la mesure (`crates/larp-gpu/src/list/thin/adapt.rs`),
  parce que les A/B de testeurs se partagent selon la machine (12 à 24 %
  d'images plus courtes là où des cœurs chôment, pire là où le titre les
  remplit). Notre machine remplit 13 à 15 threads sur 20 : à mesurer en `auto`.

Qualité et GPU :

- Streamline, « ProgrammingGuideDLSS_G.md » et « ProgrammingGuideReflex.md »
  (https://github.com/NVIDIAGameWorks/Streamline/blob/main/docs/) : l'index
  d'image doit correspondre à l'image présentée, marqueurs Reflex `ePresentStart`
  / `ePresentEnd` obligatoires, `slReflexSleep` et `slPCLSetMarker` appelés
  même Reflex coupé ; mesurer avec FrameView `MsBetweenDisplayChange`. Chez
  nous les marqueurs sont envoyés (`crates/larp-gpu/src/reflex.rs`) ;
  `LARP_SL_TAG_DROP_GRACE` vaut 0 sous Streamline (un tag manqué coupe FG et
  vide l'historique).
- Ray Reconstruction, liste des entrées (wrapper `dlss_wgpu`,
  https://docs.rs/crate/dlss_wgpu/latest/source/src/ray_reconstruction.rs) :
  albédo diffus, albédo spéculaire, normales (+ rugosité), couleur,
  profondeur, vecteurs de mouvement, et un guide spéculaire : distance de hit
  OU vecteurs de mouvement spéculaires. Chez nous (`crates/larp-gpu/src/upscaler/streamline.rs`)
  tout est câblé côté natif, distance de hit par défaut, vecteurs
  spéculaires expérimentaux off ; en hébergé rien ne produit les guides.
- NVIDIA Research, « DLSS 4 » (https://research.nvidia.com/labs/adlr/DLSS4) :
  les vecteurs de mouvement standard sont faux pour les reflets ; c'est la
  motivation des vecteurs spéculaires que RR accepte.
- Dénoiseurs d'ombres : NRD SIGMA (https://github.com/dust-engine/NVIDIA_RayTracingDenoiser)
  et brevets NVIDIA de filtrage guidé par variance ; non applicables
  directement (RR est le dénoiseur chez nous), mais la logique « rejet
  d'historique guidé par la variance » est celle du résolveur GI stable
  (`crates/larp-gpu/src/shaders/steady.hlsl`, constantes `STEADY_STALE_*`).
- Reflets demi-résolution reconstruits (Battlefield V / PICA PICA, via
  Ray Tracing Gems) : le titre trace déjà à demi-grille sous Q3 ;
  `LARP_RR_FULL_RATE=auto` passe en pleine grille et désactive le cull des
  rayons dès que RR est demandé (`crates/larp-hle/src/rtultra.rs:319`), ce
  qui fait payer les rayons pleine grille même si RR retombe en SR.

Upstream :

- larp-more-better, release 0.9.0 « Moonshot » et 0.9.1 « Hotfix » (26/12,
  https://github.com/larp-more-better/larp-more-better/releases) : gains
  mesurés sur RTX 5090 : multidraw mesh natif +3,62 fps (scène limitée CPU),
  vues bindless brutes +3,62 fps et 96 % de moins d'images 4K au-dessus de
  16,7 ms, vraie file compute +3,82 fps, budget de résidence des mips +3,65 %
  et +9,87 % de 1 % low, RR 1,94 Go de VRAM en moins. 0.9.1 : cut RR et
  override GI stable désactivés par défaut, courbe de biais de mip RR
  rétablie, sans re-bake. Issues 947 et 936 (grain sur route mouillée) :
  ouvertes, sans diagnostic du mainteneur.

## 3. Cartographie (synthèse des quatre explorations)

### 3.1 Où passe le temps CPU

- `ms preparing` (`crates/larp-gpu/src/host.rs`, `SUBMISSION_US`) ne couvre
  que les étapes différées sous le verrou de soumission ; exclut
  l'enregistrement (la traduction en ligne sur les threads du titre),
  l'attente du verrou et l'ECL lui-même. 4,8 ms en moyenne sur 37 ms.
- `the card about N% busy` (fences, `card_clock_line`) : part du temps où
  l'une des deux files a quelque chose de nôtre. La ligne debug séparait déjà
  « inactif pendant que le thread de soumission travaillait » de « le titre
  n'avait pas soumis » ; passée en INFO dans la ligne d'image (lot 0).
- Soumission : un ECL du titre devient un ECL hôte plus un Signal, coupé à
  chaque liste finissant par une écriture qu'une autre file attend ;
  `LARP_WDDM_BATCH` (on) colle les préludes graphiques. `LARP_ECL_COALESCE`
  ne réduit pas le nombre d'ECL (évite une copie de Vec). Verrou tenu de la
  planification à l'enregistrement du vol ; `LATE_MOST` = 256 listes en l'air,
  soit à peine plus d'une image (190 à 200 listes).
- Descripteurs : chaque draw passe par `bind_stages` (`draw.rs:7073`),
  tables en mots de 32 bits en mémoire de liste, cache « fast bind » étroit
  dont la clé contient des compteurs globaux (`stage::seq()`,
  `tablefill::any_writes()`), donc invalidé par n'importe quel worker. Pas de
  `CopyDescriptors` par table ; les spins mesurés sont négligeables.
- Barrières : Enhanced Barriers, un appel par `BarrierX` du titre, dédoublonnage
  des globales ; pas de groupement par défaut. Coût CPU probable sous 1 ms ;
  le gain d'un groupement serait surtout GPU.
- Commutateurs existants, tous off : `LARP_DEFER_LISTS=auto`,
  `LARP_SENDPREP`, `LARP_HOST_OFFLOCK_PREP`, `LARP_COPY_BATCH_BARRIERS`,
  `LARP_SUBMIT_PHASE_CLOCKS` (21 étapes, cumulatif), `LARP_PHASE_LOG=<fichier>`
  (chronologie par image : Update, Render, workers, Submit, Present : le seul
  qui couvre les 85 % hors `preparing`).
- Déjà tenté et annulé par upstream (`docs/rea-cpu-handoff.md`) :
  micro-réglages de `draw.rs` (0,04 à 0,07 ms), futex des jobs, tri LPT des
  workers. Ne pas refaire sans profil.

### 3.2 Route B : PC bindless sur la disposition hébergée

- Mode identité (`crates/larp-gpu/src/pc_bindless/`, `descriptor/host/identity.rs`) :
  second tas shader-visible d'un million de vues où le slot N est l'enregistrement
  N du titre ; passes compilées SM 6.6 avec signature racine universelle ;
  `bind_pc` (`draw/pc_pass.rs:1415`) envoie des index 32 bits au lieu de
  préparer les tables (`bind_stages`). Les écritures de vues du titre restent
  mirorées (deux copies de plus par écriture).
- Recensement : `publish_title_census(TitleViewCensus { heap_base, record_bytes,
  ring_bytes, index_base, null_constant })`, refus `NoHeap` / `Unaligned` /
  `IndexBaseMoved`, seule la première publication compte. Le natif le lit dans
  cinq globales du titre après `rdev_graphics_init_q` (`apps/larp/src/native/hooks.rs:289`).
  Mêmes RVA sur hébergé (même image, `image.base() + rva`), le site 0x2478440
  et sa vérification d'octets sont partagés, le log hébergé montre
  `count=1245184` slots = 360 448 + 884 736 du test unitaire.
- Pourquoi c'était noir (27a6e97) : passes PC construites, aucun recensement,
  `attach_identity` sortait tôt, chaque draw PC refusé. Entrée manquante, pas
  bug de rendu ; rien au-delà n'a jamais tourné en hébergé.
- `larp_recomp` est déjà lié au binaire hébergé, `pc_binds::install` déjà
  appelé (`run.rs:554`) ; `name_slots()` (slots dynamiques, `sga_step4b`) n'est
  pas requis pour une image correcte (banc de test identité avec
  `LARP_PC_DYNSLOTS=0`, `LARP_PC_NATIVE_EMIT=0`).
- Écarts qui feront que l'hébergé sous-performera le natif : plages de
  constantes CPU certifiées non publiées en hébergé (`inline_copy` au lieu
  d'une lecture directe), multidraw mesh natif non câblé (exige l'identité
  et une propriété `FLUSH_GFX_ROOT_ARGS` revendiquée par le bake).
- Aucun gain chiffré du bindless dans le dépôt ; upstream : +3,62 fps sur 5090.

### 3.3 Où passe le temps GPU

- Passes ajoutées par la couche (hébergé, aujourd'hui) : copies FG (hudless,
  profondeur + MV), sharpen si `LARP_SHARPENING` > 0, GI stable
  (`steady.hlsl`, demi-résolution, remplace un programme du titre,
  ~0,2 à 0,3 ms), constructions BLAS/TLAS et copies de positions, plans jumeaux
  de profondeur, uploads, copie de présentation. Décodage des guides RR,
  résolutions opaque/vitre/eau : natif seulement.
- Reflets : avec RR off, le dénoiseur temporel + spatial du titre est actif ;
  `LARP_RT_ULTRA=raw` est le seul moyen hébergé de le couper (bruit sans RR).
  Les commutateurs `LARP_RR_*_CUT` que le launcher expose sont inertes en
  hébergé. Rayons hachés par image (`RrHashed`) : sélectionnés seulement dans
  le chemin de passes PC (`pipeline/host.rs:1669`) : le bindless identité les
  active aussi.
- Ombres : RT soleil, 20 programmes patchés, 8 avec variante RR (signal brut
  pour RR dans les 2 images d'une évaluation RR réelle, `rr_sun.rs`) ;
  `LARP_SUN_FULL_RATE` (on) patche deux programmes de plus : coût de la couche
  au-dessus du titre. Résolution par tuiles en `LanePairs` (anti-escalier
  16x16). Ombres locales : dénoiseurs du titre actifs, pas de chemin RR brut.
  Sources d'instabilité nommées : effacement d'une carte locale en milieu
  d'image (`LARP_LOCAL_SHADOW_ISOLATION`), tuiles en blocs au-dessus de Low.
- Zones `LARP_CARD_TIMES` : `layer: DLSS upscaling`, `layer: frame
  generation's copy...`, `layer: ray-tracing structure builds`, `layer: texture
  uploads`, hashes `34fb51b8a0312e82` (GI stable), `191ecaed66eea3b1` (tuiles
  d'ombre), reflets `7168dd78…`, `fd8393c7…`, `71883e40…`, `63381c32…`.

### 3.4 Cadence et accrocs

- Budget de résidence des mips de 3 ms par image : natif seulement
  (`native/mips.rs:640-745`) ; l'hébergé n'en avait pas (porté, lot 2).
- Pas de plafond par soumission sur les octets de textures envoyés
  (`texture_send`, `mips_send`), ni sur les builds BLAS (~5 builds, 16 mises à
  jour, 4 compactions par image en conduite ; `LARP_PTLAS` rebâtit tous les
  30 images, bascule en build complet quand le nombre d'instances change).
- PSO en jeu : budget de 1 ms par image pour les draws (`viking_drop.rs`),
  `pso_wait_ms_sum` 152 ms sur toute la session : pas la cause des accrocs.
  Pire fenêtre de la session : +14 100 textures créées et +3 135 builds en
  15 s, `flight_pre_submit_over_20ms` 6 -> 37.
- FG : Streamline rythme les images montrées ; `LARP_SL_TAG_DROP_GRACE` 0
  (1 perte, 4 coupures FG dans la session) ; `LARP_SL_BUFFERS` 2.
- Marqueurs Reflex envoyés (Sleep, SimulationStart/End, RenderSubmitStart,
  SubmitEnd, PresentStart/End : `reflex.rs`).

## 4. Lots

### Lot 0 : télémétrie de la ligne d'image (code, aucun effet perf)

- `crates/larp-gpu/src/host.rs` : `card_clock_line` rend `CardClock { busy,
  idle_behind_ms, idle_title_ms }` ; la ligne des 5 s dit `the card about N%
  busy (idle_behind_us=X idle_title=Y ms/frame)` ; nouveau compteur
  `ECL_CALLS_LINE` et `ecl/frame=` en fin de ligne. Tests :
  `the_frame_line_tail_divides_the_counts_by_the_frames_of_the_line`,
  `the_frame_line_says_how_busy_the_card_was`, `the_busy_share_is_said_unknown...`.
- `tools/rd/rd_report.py` : colonnes `ecl`, `idle_behind`, `idle_title` ;
  test `FrameV1Tests` (11 tests OK).
- Pourquoi : décide entre « la soumission retient la carte » et « le titre
  n'a pas soumis », et dit si 191 listes partent en 191 ECL ou en 10.

### Lot 1 : recensement du tas de vues sur la disposition hébergée (route B, étape 1)

Opt-in : `LARP_PC_BINDLESS=identity` (défaut inchangé : off sur hébergé).

- `crates/larp-game/src/hooks.rs` : `ViewCensus` (cinq RVA u64 du build
  1.0.2.1 : `0x75DF188`, `0x75DF190`, `0x75DF168`, `0xA943AA8`, `0x75E7598`),
  champ `Hooks::view_census`. Test
  `the_view_census_agrees_with_the_material_tables_index_base` (même global
  `g_desc_view_index_base` que les tables de matériaux).
- `apps/larp/src/hooks.rs` : `FrameRingAt.cfg` devient optionnel et porte
  `census` ; `frame_ring_wants` arme le détour de `rdev_graphics_init_q` pour
  le ring, le recensement ou les deux ; `publish_view_census` lit les globales
  juste après `orig()` et appelle `larp_gpu::pc_bindless::publish_title_census` ;
  `refuse_identity` publie un recensement vide (-> `NoHeap` -> passes legacy,
  plus d'écran noir) quand la table n'a pas le build, que les octets du site
  diffèrent ou que le détour échoue. Pas de `name_slots()` (slots dynamiques)
  à cette étape. Tests : `the_graphics_init_hook_is_wanted_for_the_ring_or_the_census_or_both`,
  `the_view_census_is_read_from_the_builds_globals`.
- Ordre attendu dans le log quand ça marche : `PC_IDENTITY_CENSUS ...
  record_count_N=360448`, puis `pc identity heap: made`, puis à la sortie
  `pc_draws` très au-dessus de 0 et `rejects` proche de 0. Première session :
  reconstruction complète des pipelines, à jeter.
- Risques : chemin jamais exercé en hébergé (bugs visuels possibles) ; second
  tas d'un million de vues + 64 Mio d'enregistrements en VRAM ; les
  remplacements de shaders par fichier sont refusés en mode PC (le GI stable
  embarqué a sa variante PC).
- Mesure : à faire (A/B VItals, même route, `LARP_PC_BINDLESS=identity` +
  `LARP_PC_DYNSLOTS=0` + `LARP_PC_NATIVE_EMIT=0` contre défaut).

### Lot 2 : budget de 3 ms par image pour la résidence des mips (hébergé)

- `apps/larp/src/mips_budget.rs` (nouveau, logique pure + 3 tests),
  `apps/larp/src/mips.rs` : `residency_update` chronomètre `update_residency`
  et, le budget de l'image dépassé, repousse le job en attente suivant à
  l'image d'après (`job + 0x88`) ; `log_budget_summary` à la sortie
  (`run.rs`). `LARP_MIPS_FRAME_BUDGET_US` (défaut 3000, 0 = illimité),
  mêmes globales du titre (`render_frame`, `jobs_pending`) que le natif.
- Source : larp-more-better 0.9.0, +3,65 % de moyenne et +9,87 % de 1 % low
  (scène mixte, RTX 5090) attribués au chemin natif dont ce budget fait partie.
- Mesure : à faire (1 % low, hitches VItals en conduite).

### Lot 3 : A/B sans code (à faire par l'utilisateur, un à la fois, `[overrides]` du `lmb.toml`)

Ordre proposé, chacun contre la référence §1.4 (benchmark natif du lanceur,
même parcours, FG off ; un dossier `benchmarks\<id>` par essai, `run.json`
porte les `LARP_*` actives, donc A et B sont identifiables) :

1. `LARP_DEFER_LISTS = "auto"` : la seule piste existante visant le coût
   dominant ; `auto` décide par la mesure, repli automatique.
2. `LARP_SENDPREP = "1"` : la carte démarre sur la première moitié d'une
   soumission tardive ; plafond ~la moitié de `preparing` ; lire
   `sendprep per frame` (refus).
3. `LARP_HOST_OFFLOCK_PREP = "1"` : utile seulement si
   `LARP_SUBMIT_PHASE_CLOCKS=1` montre du temps dans `lock`, `ask_once`, `most`.
4. `LARP_COPY_BATCH_BARRIERS = "1"` : fusionne les barrières autour des copies.
5. `LARP_SL_TAG_DROP_GRACE = "1"` : une image sans tag ne coupe plus FG.
6. `LARP_PTLAS_REBUILD_EVERY = "60"`, puis `LARP_RT_OWN_COMPACTION = "0"` :
   moins de travail RT par image en conduite (VRAM monte sans compaction).
7. Session de mesure : `LARP_SUBMIT_PHASE_CLOCKS = "1"`, `LARP_CARD_TIMES = "1"`,
   `LARP_PHASE_LOG = "C:\Game\7th\logs\phase.log"` (une fois, pour attribuer
   les 85 % hors `preparing`).

### Lot 4 : la traduction des listes quitte les threads du titre par défaut (`LARP_DEFER_LISTS` = `auto`)

Direction de l'utilisateur (27/12 13:10) : plus de mesures préalables, un
vrai gain sans génération d'images ; les lots se jugent sur un benchmark
natif chacun.

- Pourquoi ce lot d'abord : la référence §1.5 montre 99 % des images
  limitées par le CPU, une fenêtre d'envoi qui couvre tout le temps d'image,
  les huit ouvriers de rendu du titre à ~60 % d'un cœur chacun sans qu'aucun
  sature, et un processus à 11,4 cœurs sur 20 logiques. Le module
  `crates/larp-gpu/src/list/thin.rs` dit lui-même ce qu'il règle : « les
  ouvriers de rendu du titre passent l'essentiel de leur temps CPU à traduire
  les appels de liste D3D12.X » ; son mode `auto` (`list/thin/adapt.rs`) a
  été écrit pour trancher par la mesure entre deux populations de machines
  (larpcity/larp#2837 : -12 à -24 % de temps d'image là où des cœurs
  chôment, instabilité là où le titre occupe déjà tous les cœurs). Cette
  machine est du premier type. Upstream laisse le défaut à OFF parce que
  ses testeurs se partagent ; ici il n'y a qu'une machine.
- Changement : `DeferMode::parse` rend `Auto` quand la variable est absente
  ou vide (le bouton « Défaut » du lanceur retire la clé) ; `0|off|false|no`
  et tout mot inconnu gardent la traduction sur les threads du titre ;
  `1|on` force les threads de traduction ; `auto` explicite inchangé. Une
  ligne de log dit le mode retenu au premier appel (`deferred lists: auto by
  default` ou `deferred lists: off`). Quatre threads de traduction sur 20
  logiques (`LARP_DEFER_THREADS`, défaut `min(4, max(2, logiques / 4))`).
  Le mode `auto` essaie chaque voie une seconde, six paires, garde la
  meilleure soixante secondes, et recommence ; score = temps d'image moyen
  + moitié de la variation image à image + quart de l'écart de la pire
  image ; seules des fenêtres de charge voisine (draws à 20 %) se comparent.
- Vérifications : `rr_frontdoor` lit déjà `tail_layout0` des fronts fins
  pour RR, et le détour `evaluate` du lot RR fixe `readable` sur le thread
  du titre au moment du `dispatch`, donc avant toute traduction différée ;
  `global_table_bound` (apps/larp/src/hooks.rs) passe au verrou global sous
  fronts fins comme prévu par upstream. Test :
  `defer_lists_defaults_to_auto_and_parses_overrides`.
- Risque : des plantages rapportés dans un fork externe sous `=1` ; ici
  `auto` et l'opt-out `LARP_DEFER_LISTS = "0"` dans `[overrides]`. Si le
  benchmark montre des images alternativement longues et courtes, c'est le
  signe du second type de machine : revenir à `0`.
- Mesure : à faire sur un benchmark natif, contre la référence §1.5
  (`bench_ab.py`), log à lire : `deferred lists (auto): ... translate for
  the next 60 s` (quelle voie gagne, et de combien, `score_ours_over_titles`).
- Documentation : `docs/environment-variables.md` est en cours d'édition
  par la coordination ; la ligne « `LARP_DEFER_LISTS` : `auto` par défaut
  sur 7th, `0` pour la traduction sur les threads du titre, `1` pour forcer
  les threads de traduction » lui est transmise pour qu'elle l'ajoute.

### Lot V : couverture des faits VItals sous génération d'images (mesure, aucun effet perf)

Diagnostic, à partir du code source de VItals 0.3.4
(https://github.com/MistaOmega/VItals, `crates/vitals-asi/src/present.rs`,
`flight.rs`, `crates/vitals-core/src/real.rs`) :

- VItals patche les entrées `Present` (8) et `Present1` (22) de la table de
  méthodes que toutes les swap chains DXGI partagent (trouvée via une chaîne
  de composition jetable), chronomètre l'appel externe (garde thread-local
  contre `Present` qui appelle `Present1`), et ne garde que les Present
  réussis (`S_OK`, sans `DXGI_PRESENT_TEST`) de la première chaîne à fenêtre
  non superposée.
- La jointure avec nos faits : pour chaque Present à lui, l'enregistrement
  du runtime dont le `begin` est le plus proche, accepté seulement si l'écart
  est inférieur à 2 ms (`frequency()/500`). Ni l'`id` ni `end` ne comptent.
- Les images réelles : `generated == Some(false)` termine une image réelle,
  `Some(true)` jamais (joint à la suivante), `None` → heuristique de cadence
  à partir du compteur d'images du jeu (native `FRAME_COUNT`), avec les seuils
  1,1 Present par image, 0,35 du temps d'image, 10 %. L'avertissement « counted
  different numbers of frames » tombe quand le fps calculé s'écarte de plus de
  5 % du compteur du jeu.
- Chez nous, derrière le proxy Streamline, DLSS-G présente la chaîne native
  depuis son propre « SL pacer » (`ProgrammingGuideDLSS_G.md` §12-13 : Present
  n'est plus sur le thread appelant quand DLSS-G est actif), à des instants
  sans rapport avec notre appel au proxy : les 1303 lignes couvertes
  (9 %, dont 570 en séquences continues = passages FG en pause) sont du hasard.
  Les lignes de `frames.csv` vont par paires à 0,3-0,8 ms d'écart toutes les
  16 ms, 4 lignes par image réelle de 32 ms, alors que DLSS-G rapporte
  `presented_per_real=2.00` : à élucider avec la ligne de diagnostic du lot.

Changement :

- `crates/larp-gpu/src/vitals_presents.rs` (nouveau) : quand le mod VItals
  est chargé (`VItals.asi`) ou `LARP_VITALS_PRESENTS=1`, pose nos propres
  entrées dans les deux mêmes emplacements de la table de la chaîne native
  (obtenue via l'interface native du proxy Streamline, GUID documenté, ou
  `slGetNativeInterface`), en appelant ce qui s'y trouvait (le hook VItals et
  le nôtre s'emboîtent dans n'importe quel ordre) ; chaque Present natif
  réussi vers notre fenêtre est transmis avec son `begin`/`end`.
- `crates/larp-gpu/src/vitals.rs` : `present_begins` marque le début du
  cycle (premier appel de l'image) ; `frame(facts)` vide les Present natifs
  commencés avant le début du cycle courant, publie un enregistrement par
  Present (même `begin` que VItals à quelques µs près), le dernier du cycle
  `Rendered` et les autres `Generated`, tous porteurs des faits de l'image
  précédente ; sans observateur, comportement d'avant (un enregistrement à
  notre Present). Ligne toutes les 5 s : `vitals: native presents per
  frame=N (fewest .. most ..) bursts=.. cycles=..` avec `dlssg_shown_per_frame`.
- `crates/larp-gpu/src/dlssfg.rs` : `present_begins()` avant les Present de
  notre propre génération d'images (hors Streamline).
- `crates/larp-gpu/src/slfg.rs` : `native_interface()` (`slGetNativeInterface`,
  export optionnel).
- Tests : `vitals::tests` (cycle, classement, tally), `vitals_presents::tests`
  (voulu ou non, ce qui compte, échange d'entrée, imbrication).
- Résultat sur le run de référence (§1.2) : entrées posées
  (`vitals: the native swap chain's Presents are watched ... proxied=true`),
  faits sur 14 790 lignes sur 15 209 (97 %), `native presents per frame=2.00
  (fewest 1 most 3) bursts=0` sous FG 2x : nos entrées voient bien une image
  générée puis une image réelle par cycle. Mais VItals voit toujours deux
  lignes à 0,4-0,8 ms d'écart par Present que nous voyons une fois (7 317
  lignes sur 15 209 à moins de 2 ms de la précédente, motif `0011` / `1001`
  sur `generated`), les deux jointes au même enregistrement : chaque image
  réelle est comptée deux fois (7 228 contre ~3 600 pour le compteur du jeu),
  d'où l'avertissement et un p50 à 19,7 ms sans valeur. Le 1 % low, le p99 et
  les faits par image restent exploitables (§1.2 les dédoublonne).
- Diagnostic ajouté pour le run suivant (`vitals_presents.rs`) : compteurs de
  ce que les entrées voient (`presents_ours`, `presents_other_chain`,
  `presents_nested`, `presents_untimed`) sur la ligne des 5 s ; module des
  entrées trouvées dans la table à l'installation (`present_was`,
  `present1_was` : dxgi.dll ou VItals.asi, qui dit qui emballe qui) ; et les
  24 premiers appels vus une fois que DLSS-G montre deux images par image
  (`vitals: a native Present seen under frame generation` : slot, objet,
  flags, hr, thread, résultat, écart avec l'appel précédent). Hypothèses à
  départager : un second Present d'une autre chaîne (fenêtre différente :
  rejeté chez nous, compté chez VItals), un appel `Present1` emboîté que la
  garde de VItals ne couvre pas, ou un appel en échec / `DXGI_PRESENT_TEST`.
  Tests : `every_call_falls_under_one_outcome`.
- Verdict (runs 08:09 et 08:12) : les entrées trouvées dans la table à
  l'installation sont celles de **`NvPresent64.dll`** (pilote NVIDIA :
  `present_was="0x7ffed6505d80 (NvPresent64.dll)"`), pas celles de VItals ni
  de dxgi.dll ; la chaîne est donc la nôtre → NvPresent64 → VItals → DXGI.
  Nos entrées voient exactement un Present par image montrée (24 appels
  tracés : même objet, même thread, `flags=512` = ALLOW_TEARING, `hr=0`,
  19 à 44 ms d'écart ; sur 43 600 appels : 0 autre chaîne, 0 imbriqué, 0
  en échec), et VItals, en dessous de NvPresent64, en voit deux à ~0,6 ms
  d'écart par appel, **avec ou sans DLSS-G** (run 08:12 sans FG : 8 001
  lignes pour ~4 000 images, 4 003 à moins de 2 ms de la précédente). Le
  doublement se fait dans NvPresent64. Sur Linux, NVIDIA nomme `nvpresent`
  la couche de présentation de **NVIDIA Smooth Motion** (génération d'images
  par le pilote, README chapitre 39,
  https://download.nvidia.com/XFree86/Linux-x86_64/595.84/README/nvpresent.html) ;
  `NvPresent64.dll` en est l'équivalent Windows d'après les forums
  (https://www.guru3d.com/publish/comments/nvidia-geforce-58088-whql-driver-download/).
  Réponse de l'utilisateur (27/12) : **Smooth Motion est désactivé** pour
  7th.exe. L'hypothèse est donc fausse ; la suite ci-dessous l'a remplacée.
- Sonde (`tools/rd/present-probe/`, 27/12 09:30 locale) : programme D3D12
  autonome qui met deux couches de comptage dans la table partagée des swap
  chains, l'une installée depuis une chaîne de composition jetable avant
  toute chaîne de fenêtre (la place de VItals), l'autre après la chaîne de
  fenêtre (la place du moteur), puis présente 2 × 240 images (sync 0 +
  ALLOW_TEARING, puis sync 1). Résultats :
  - sous son propre nom : `NvPresent64.dll` n'est jamais chargé, les deux
    couches voient 240 Present pour 240 appels, les entrées trouvées sont
    celles de dxgi.dll ;
  - renommée `7th.exe` : le pilote charge `NvPresent64.dll` dès
    `D3D12CreateDevice` (profil pilote associé au nom de l'exécutable),
    mais ne touche pas la table : toujours 240 pour 240, entrées dxgi.dll ;
  - renommée `7th.exe` avec Reflex (NvAPI_D3D_SetSleepMode low latency +
    boost, marqueurs par image) : identique, aucun crochet, aucun doublon.
  Le module n'est donc pas, à lui seul, ce qui double les Present ; ni
  Reflex. Dans le jeu, le crochet de NvPresent64 est déjà en place quand le
  moteur installe le sien (08:02:59, `proxied=true`), **avant** le premier
  `DLSS Frame Generation switched on` (08:03:25) : il se pose à la création
  de la chaîne par Streamline avec `sl.dlss_g` chargé, ce que la sonde ne
  reproduit pas en fenêtre normale.
- Verdict final (sonde étendue, 27/12 11:50 locale, et run natif 10:36Z) :
  le run sans génération d'images lancé depuis le lanceur montre **encore**
  `present_was="... (NvPresent64.dll)"` avec `proxied=false` (aucune chaîne
  Streamline) : ni DLSS-G ni Streamline n'y sont pour rien, pas plus que
  Reflex. La sonde en fenêtre **sans bordure plein écran** (`--borderless`,
  chaîne flip à trois tampons comme le moteur) renommée `7th.exe` reproduit
  le crochet et le doublement : 240 Present en haut, 480 en bas, avec ou
  sans Reflex, avec ou sans objet d'attente, sync 0 comme sync 1. Même
  résultat sous le nom `larp.exe` ; rien sous `present-probe.exe` ni
  `zzprobe.exe`. `--drs` lit les profils pilote : `7th.exe` et `larp.exe`
  appartiennent au profil utilisateur « Larp (shader heap) » que le lanceur
  crée pour le tas de shaders (`0x001ABC0F` = 2048 Mio) ; le réglage flip
  metering `0xF3148C42` n'existe ni dans ce profil ni dans le profil de
  base (`status -160`). Conclusion : le pilote 621.47 attache sa couche de
  présentation `NvPresent64.dll` (pacer, strings « NVP_Pacer », « Smooth
  Motion ») à tout exécutable qui a un profil pilote, et elle crochète la
  chaîne dès qu'elle présente en flip plein écran sans bordure ; elle
  re-présente alors chaque image une seconde fois ~0,6 ms plus tard. Smooth
  Motion est bien désactivé (réponse de l'utilisateur) et le doublement n'en
  dépend pas. Conséquences : VItals, en dessous, compte deux lignes par
  image ; le benchmark natif de la coordination compte au-dessus (une ligne
  par image, 2 977 images = 33,1 fps, cohérent avec le log) et remplace
  VItals pour toutes les comparaisons. Coût perf de ce pacer inconnu (il ne
  se coupe qu'en retirant 7th.exe du profil, donc en perdant le tas de
  2048 Mio) : noté, pas poursuivi. Rien à corriger dans le moteur.
  Sources : https://download.nvidia.com/XFree86/Linux-x86_64/595.84/README/nvpresent.html,
  https://www.nvidia.com/en-us/geforce/forums/game-ready-drivers/13/581019/issue-with-g-sync-and-frame-generation-in-driver-v/3612511/,
  https://en.gamegpu.com/News/zhelezo/rtss-7-3-7-beta-8-with-dlss-4-support-and-new-presentmon-from-nvidia-came-out.

### Lot RR : guides G-buffer pour Ray Reconstruction sur le hosted (qualité, prérequis de la référence)

- `crates/larp-game/src/hooks.rs` : `RrGuides` (trois globales de vues du
  build 1.0.2.1, `0x9188B40` albédo (kind 29), `0x9188B48` normale,
  `0x9188B50` spéculaire (kind 28)), champ `Hooks::rr_guides`, test
  `the_rr_guides_are_three_consecutive_view_globals`.
- `apps/larp/src/rr_guides.rs` (nouveau) : `install(hash, base)` branche le
  `refresh` de `larp_gpu::rrdecode::frontdoor` ; à chaque évaluation RR il lit
  les trois vues (kind à +0x13, texture à +8, ressource à +0x20, comme
  `native/reflection_cut.rs:337`) et appelle `register_front_door_guides`,
  ou efface les guides si une vue manque (G-buffer en reconstruction).
  Appelé depuis `run.rs` à côté de `camera_source`. Tests
  `the_guides_are_the_resources_behind_the_three_view_globals`,
  `a_missing_view_or_one_of_another_kind_publishes_nothing`.
- Non porté : la « coupe RR » (13 sites de code du titre, `pt_frontdoor`,
  `rtultra`), désactivée par défaut par upstream 0.9.1 ; les switches
  `LARP_RR_*_CUT` restent inertes en hébergé.
- Résultat sur le run de référence (§1.2) : guides publiés (`rr guides: the
  title's G-buffer views are published ... albedo=title+0x9188b40`), plus de
  « no native guides », mais repli SR pour `ambiguous plane-0 layout (diffuse
  albedo)` (17 avertissements, `tail=None contract=None in_list=KEEP
  submitted=Some(6)`) puis « sustained Super Resolution fallback; title
  reflection denoisers restored ».

**2e partie : la barrière de lecture avant le dispatch.** Cause, lue dans
`rr_frontdoor.rs:655` (`guide_layout`) : l'évaluation ne fait jamais
confiance au layout enregistré d'un guide (`submitted=6` = SHADER_RESOURCE
était pourtant juste) ; elle n'accepte que (a) le layout de queue
`tail_layout0`, rempli seulement quand l'évaluation est différée dans la
queue RR d'une liste fine (`LARP_DEFER_LISTS`, off), (b) le « contrat » du
titre `GuideRequest.prefix`, soit `TitleFrame::readable`, ou (c) une
barrière du titre dans la liste même. La disposition native remplit (b) et
(c) à la fois : son `record` (`native/upscaler_vtable.rs:589`) prend les
trois guides et la profondeur en état de lecture par l'appel de barrière du
titre lui-même (fonction `title+0x4dbce00`, contexte du bloc de rendu) sur la
liste du titre, juste avant le dispatch, et passe `readable=[true;4]`. Le
chemin hébergé (`upscaler/hosted_shim.rs`, dispatch FidelityFX du titre)
passait `readable=[false;4]` et n'avait pas de barrière locale.

Changement :

- `apps/larp/src/rr_guides.rs` : détour de la seule entrée `evaluate` (slot
  12, `title+0x6300bb0`, attendu `title+0x28ef700`) de la table de l'objet
  upscaler du titre, posé à l'installation avant le départ des threads du
  titre (écriture protégée, échec si la table ne contient pas l'entrée
  attendue). Le détour lit le contexte du bloc TLS (`hooks::title_tls_block`,
  `+0x12a8`), prend la profondeur du dispatch et les trois vues guides en
  état `0x103` (lecture) par l'appel du titre, exactement comme `record`,
  publie `[albédo, normale, spéculaire, profondeur]` dans
  `larp_gpu::upscaler::set_hosted_readable`, puis appelle l'entrée du titre,
  qui enregistre le dispatch sur la même liste.
- `crates/larp-gpu/src/upscaler/mod.rs` : `set_hosted_readable` /
  `hosted_readable` (thread-local) ; `hosted_shim.rs` : la trame du dispatch
  les prend. Tests : `a_title_s_dispatch_takes_what_the_detoured_evaluate_made_readable`,
  `tracked_resources_are_numbered_from_one`,
  `the_detour_takes_the_twelfth_entry_of_the_title_s_table`.
- ABI du titre reprise de `native/upscaler_vtable.rs` (mêmes constantes,
  même build) ; la lib native (`larp_runtime`, cdylib) n'est pas liable
  depuis `7th.exe`, d'où la copie.
- Verdict (runs 08:09 et 08:12, §1.3) : détour posé, décodage des guides en
  place, aucun repli SR sur la session ; seuls restent huit avis
  `the title took a guide target to the undefined layout ... kept=true`
  (le titre jette l'albédo après usage, le layout est gardé pour RR : prévu).
  Coût mesuré : +1,3 ms de GPU par image, fps réel inchangé (CPU). Qualité
  des reflets à juger par l'utilisateur (grain route mouillée / vitres / eau)
  ; si le grain persiste, pistes : distance de hit (`LARP_RR_HIT_FILTER`,
  Bilateral3 par défaut) et vecteurs spéculaires (§5 ligne 3).

### Installation (27/12 07:04 locale, 06:04Z)

Build release du commit 4a70f97 (`cargo build --release -p larp`, 4 min 18 s,
42 049 536 octets) copié dans `C:\Game\7th\bin\7th.exe`, ancien moteur gardé
en `7th.exe.prev-rd1`, première ligne de `BUILD.txt` mise à jour. Aucun
fichier de `crates/larp-shader/`, `shaders/` ni `shader_cache.rs` touché :
le cache de shaders reste valide, pas de retraduction au prochain lancement.
Lots actifs par défaut : 0, 2, V (dès que `VItals.asi` est chargé), RR ;
lot 1 opt-in (`LARP_PC_BINDLESS=identity`). Retour arrière : recopier
`7th.exe.prev-rd1` sur `7th.exe`.

Mesures attendues de l'utilisateur (route Leonida, VItals F11, graphe en
direct coupé, fenêtre au premier plan) : run de référence avec son réglage
(RR active cette fois), puis A/B du lot 3 un à un, puis
`LARP_PC_BINDLESS=identity` (première session à jeter : pipelines refaits).

### Installation 1b (27/12 08:06 locale, 07:06Z)

Build release du code du commit 014893e (`cargo build --release -p larp`,
8 min 53 s, 42 000 384 octets ; la chaîne de version du binaire nomme le
HEAD au moment du build, 9f22652) copié dans `C:\Game\7th\bin\7th.exe`,
moteur du round 1 gardé en `7th.exe.prev-rd1b`, première ligne de
`BUILD.txt` mise à jour. Aucun fichier du cache de shaders touché. Tests :
`rr_guides` 4/4, `upscaler::hosted_shim` 5/5, `vitals` 5/5,
`vitals_presents` 5/5 ; `cargo check -p larp` propre.

À mesurer par l'utilisateur sur ce build (route Leonida, VItals F11,
graphe en direct coupé, fenêtre au premier plan) :

1. Run de référence avec son réglage : vérifier dans le log `rr guides: ...
   evaluate entry is detoured` puis `DLSS Ray Reconstruction: active` (sinon
   la nouvelle raison du repli), et noter les reflets (grain) ; relever les
   lignes `vitals: a native Present seen under frame generation` (24) et la
   ligne des 5 s avec `presents_other_chain` / `presents_nested`.
2. Puis les A/B du lot 3, un à la fois, `LARP_DEFER_LISTS=auto` en premier
   (il attaque le mur CPU de 30 ms et change aussi le chemin RR : queue de
   liste fine).

### Installation lot 4 (27/12 12:58 locale, 11:58Z)

`bin\7th.exe` = moteur du commit 5973760 (listes différées `auto` par
défaut), compilé dans un worktree propre sur 0720c65 + le même patch
(l'arbre principal portait des modifications non commises de la
coordination, panneau donc identique à c73877f) ; ancien binaire gardé en
`bin\7th.exe.prev-lot4` (= c73877f), `BUILD.txt` ligne 1 mise à jour, 22
tests `list::thin` verts avec le runtime Agility 1.621 à côté du binaire de
test. Mesure attendue : un benchmark natif sans `[overrides]`, comparé à la
référence §1.5 avec `bench_ab.py` ; dans le log, les lignes `deferred
lists (auto): ... translate for the next 60 s` disent quelle voie gagne.
Premier run après ce build : pas de pipelines à reconstruire (aucun
shader ni clé de pipeline touchés), le run compte.

### Mesure du lot 4 (27/12 14:30Z, `benchmarks\20261227-143024`, lancé par la session via le lanceur `--bench`)

| | référence c73877f | lot 4 (5973760) | écart |
|---|---|---|---|
| fps moyen | 34,2 | 38,1 | **−10,1 % de temps d'image** |
| 1 % low | 22,1 | 22,4 | = |
| p99 | 42,5 ms | 41,7 ms | −0,8 |
| CPU p50 | 28,4 ms | 25,0 ms | **−3,4 ms** |
| GPU p50 | 20,2 ms | 18,2 ms | −1,9 ms |
| images CPU-bound | 100 % | 96 % | |

Réserve : la fenêtre n'avait pas le focus pendant 45 images et la caméra
est restée immobile 1 239 images (aucun tick de script), ce que la
référence n'avait pas dans les scènes de conduite. Comparaison honnête sur
les images où la caméra bouge (frames.csv, position inchangée = immobile) :
autoroute pluie 30,2 → 26,2 ms (−13 %), centre-ville 31,8 → 29,5 (−7 %),
plage 27,7 → 23,8 (−14 %), port 28,2 → 26,2 (−7 %), ruelle 31,6 → 27,3
(−14 %), néons 29,4 → 25,8 (−12 %), balcon 29,6 → 28,1 (−5 %), miroirs
38,3 → 35,8 (−6,5 %), belvédère 19,7 → 19,3 (−2 %), autoroute vitesse
33,4 → 31,0 (−7 %). Gain net d'environ 9 % de temps d'image, 37 fps
attendus sur un run propre : **lot 4 retenu**.

Ce que l'auto a choisi (`play.log.err`) : nos threads traducteurs
gagnent 3 décisions sur 4 avec un score de 0,81 à 0,95 ; une fois les
threads du titre ont repris pour 60 s (score 1,012, à la marge) ; au
démarrage deux décisions « pairs=0 » (pas assez de draws) ont laissé les
threads du titre 60 s. Piste 4b : raccourcir cette première période et
mettre un biais en faveur de la voie qui a gagné la dernière fois.

### Correction de la mesure du lot 4 (27/12, trois runs de plus)

La conclusion « gain net d'environ 9 %, lot 4 retenu » était prématurée.

- **Bruit.** Le même build (ea2b7b0, auto) donne 38,7 puis 36,2 fps
  (`20261227-150705`, `20261227-151239`). Le premier contient environ 500
  images presque vides (moins de 1 000 draws, plus de 200 fps) en scène 1,
  comme le run PGO `20261227-145951` : 35,8 et 36,2 fps sans elles.
- **PGO.** 36,2 fps sans les images vides : aucun gain démontré.
- **Caméra figée.** Environ 27 % des images de conduite gardent la même
  position. Ce n'est pas le lot 4 : `20261227-113424` (c73877f, sans lot 4)
  montre la même chose, `20261227-113839` (même binaire) non. L'état change
  d'un lancement à l'autre. Cause inconnue ; comparer des runs de même état.
- **Fluidité.** Dans les mêmes runs (bascules datées par le log, un des
  quatre runs pollué par une compilation), nos threads donnent une image
  plus courte dans les dix scènes, mais 30 pics pour mille contre 6 avec
  les threads du titre, et un écart moyen d'une image à l'autre de 4,5
  contre 2,1 ms. **Le lot 4 gagne en moyenne et perd en fluidité.**
- **Erreur corrigée.** Après une décision « pairs=0 », l'essai reprend au
  bout de 5 s (`RETRY`), pas 60 : la ligne de log dit toujours « 60 s ».
- Le lanceur retire les `LARP_*` héritées : un A/B passe par
  `[overrides]` ou par un build.

Critère 1.0 fixé par l'utilisateur : plus rapide et plus fluide que la
0.9, au moins 35 fps de moyenne ; les 60 fps sont pour la v2.

### Lissage des images et clôture de la 0.9.5 (27/12)

A/B propre sur ea2b7b0 (build de test, un run par ligne, images vides
retirées, aucune compilation vue pendant les runs) :

| Lot 4 | Run | fps | p99 | 1 % low | Écart image à image | Pics pour mille |
|---|---|---|---|---|---|---|
| coupé | `20261227-154708` | 36,2 | 41,9 ms | 21,7 | 1,96 ms | 5,7 |
| 4 threads forcés | `20261227-153641` | 40,5 | 40,6 ms | 23,2 | 5,84 ms | 12,3 |
| 8 threads forcés | `20261227-154156` | 42,8 | 39,4 ms | 23,4 | 6,16 ms | 44,1 |
| auto (livré) | deux runs auto | 35,8 et 36,1 | | | 3,07 et 2,94 ms | |

- **Aucun gain de fps démontré pour la 0.9.5.** L'auto fait comme le lot
  coupé ; le forcé gagne environ 4 fps sur un seul run, et le même build
  varie de 36 à 39 fps. La 0.9.0 n'a jamais été mesurée avec ce benchmark.
- **Lissage** (69b84cc, `LARP_EVEN_FRAMES`) : retient une image en avance
  vers la moyenne des 8 dernières. Pas encore mesuré en A/B.
- **Interface** (96db212) : `LARP_BENCH_UPLOAD` et `LARP_BENCH_KEY`
  éteignaient F9, F10 et l'écran des pipelines.

**Validation en jeu par l'utilisateur** (96db212, 16:20 à 16:24 Z) :
interface revenue, conduite jugée fluide, deux ou trois saccades. Mesuré
pendant la conduite, 16:21:52 à 16:23:13 : environ **26 fps** (22,6 à 34,6
par tranche de 5 s), 4 900 à 11 100 draws par image, carte occupée à 50 à
68 %, dont 7 à 14 ms par image à attendre les threads du titre. Minute de
conduite : écart 2,97 ms, 85 sauts pour mille, 25 % des images retenues,
1,2 ms de retenue par image.

**La ville réelle est donc sous les 35 fps du critère** et plus lourde que
le benchmark (33 à 40 fps). Le mur est le CPU, pas la carte.

**Premier benchmark du moteur livré** (`20261227-173425`, a47ff78) :
37,5 fps, 1 % low 24,5, p99 37,8 ms, écart 1,77 ms, 4,6 pics pour mille,
aucune image de caméra manquée sur 5 631. C'est le run le plus régulier à
ce jour, mais il était **bridé à 40 fps** (`frame_rate = 40`, 38 % des
images à 25 ms) : ni la moyenne ni le temps CPU ne se comparent aux runs
précédents, et limiteur, lissage et caméra corrigée ont changé ensemble.
La référence 0.9.6 demande un run sans limite.

### Objectifs 0.9.6 (fixés par l'utilisateur)

1. Réduire le temps d'image, d'abord en ville dense (point de départ :
   38 ms par image en conduite). Première piste : la préparation des
   descripteurs à chaque draw ; puis 4 ou 8 threads forcés avec le lissage.
2. Lire les premiers benchmarks des autres PC (a private script).

Reste ouvert : flocons de pixels dans le reflet de la vitre du balcon
(scène 7), à comparer entre `rt_ultra = "rr"` et `crisp`.

### Lot 5 : le mode automatique choisit aussi le nombre de threads (28/12)

La 0.9.6 publiée le 27/12 au soir ne contient aucun travail CPU ; ce lot
vise la version suivante.

**Piste abandonnée avant code** : la préparation des descripteurs à chaque
draw (objectif 1 ci-dessus). Le profil d'amont (`docs/rea-cpu-handoff.md`
§10) ne montre aucune instruction du moteur au-dessus de 0,5 % du CPU et son
essai sur ce chemin a rendu 0,07 ms.

**Constat, sur les logs déjà faits** (`cpu_minute_summary`) : quand nos
threads traduisent, les 4 sont occupés à 90-95 % chacun ; avec 8, chacun est
à 50-58 %. Quatre threads sont donc le goulot. Temps moyen par scène, un run
par colonne :

| Scène | Threads du titre (`154708`) | 4 (`153641`) | 8 (`154156`) |
|---|---|---|---|
| Autoroute sous la pluie | 26,9 ms | 24,0 | 22,6 |
| Centre-ville | 32,1 | 28,8 | 27,4 |
| Plage | 27,3 | 24,2 | 22,5 |
| Port | 27,3 | 24,0 | 21,6 |
| Ruelle de nuit | 29,3 | 27,0 | 25,7 |
| Néons du club | 28,6 | 26,1 | 26,4 |
| Balcon | 27,7 | 26,0 | 23,6 |
| Miroirs | 35,4 | 27,0 | 25,5 |
| Belvédère | 18,2 | 17,1 | 16,8 |
| Autoroute, pleine vitesse | 31,3 | 27,6 | 26,0 |

131 des 199 pics du run à 8 viennent des miroirs, où images courtes et
longues alternent (97 % des pas, 21 ms de pas moyen) ; le run à 4 y alterne
autant. Ces runs datent d'avant le lissage (69b84cc).

**Changement** (`list/thin.rs`, `list/thin/adapt.rs`) : trois façons au lieu
de deux, threads du titre, 4 threads, 8 threads. Un essai compare deux
façons voisines ; la large n'est essayée qu'après la victoire de l'étroite,
5 s plus tard, et doit gagner avec la même marge (3 %, irrégularité et pire
image comptées). Seulement à partir de 16 threads logiques : 2/5 des
threads, 8 au plus. Les threads en trop dorment sur un signal à part.
`LARP_DEFER_WIDE=0` revient au comportement 0.9.6, `LARP_DEFER_WIDE=n` fixe
la largeur ; `LARP_DEFER_THREADS` impose toujours un seul nombre.

**Premier run, inutilisable** (`20261228-044747`, sans limite d'images) :
33,6 fps, 1 % low 20,9, GPU 19,7 ms contre 17,8 à 17,9 sur les runs du 27/12.
- Jeu hors focus pendant la scène 6 (04:45:34 à 04:45:59 Z), donc bridé à
  30 fps ; launcher, serveur et `larp_online` compilés par une autre session
  entre 05:39 et 05:46 locales, soit pendant les scènes 1 à 7.
- Les scènes 8 à 10, après la compilation et au premier plan, restent 10 à
  14 % plus lentes que `20261227-164409`. **Pas expliqué** : reste de charge
  (tests, capture vidéo Medal ouverte) ou régression entre f08d13b et 0.9.6.
- Le mode auto a gardé 4 threads aux trois essais 8 contre 4 (2 paires sur
  5, 2 sur 4, 0 sur 6). Le gain des 8 threads n'est donc pas confirmé.

**Défaut trouvé dans le mode auto** (présent depuis le lot 4) : hors focus,
le plafond de 30 fps rend toutes les façons égales, et l'essai gardait les
threads du titre 60 s, retour au premier plan compris. Dans la session de
jeu d'avant le run, quatre verdicts sur cinq en monde ouvert sont tombés
ainsi. Corrigé : hors focus, l'essai est abandonné et repris 1 s après le
retour ; la façon trouvée auparavant est gardée.

**Mesure alternée 0.9.6 / lot 5 (28/12, 05:04 à 05:40 Z)**, sans
compilation ni Medal, une vidéo Netflix sur un autre écran pendant les
quatre runs, aucune scène hors focus :

| Ordre | Moteur | Run | fps | 1 % low | p99 | Pics pour mille |
|---|---|---|---|---|---|---|
| 1 | 0.9.6 | `20261228-052019` | 34,6 | 21,2 | 43,9 ms | 12,9 |
| 2 | 513e9e1 | `20261228-052709` | 36,3 | 22,5 | 41,0 ms | 10,5 |
| 3 | 513e9e1 | `20261228-053342` | 34,8 | 21,1 | 44,0 ms | 12,1 |
| 4 | 0.9.6 | `20261228-054006` | 34,9 | 20,6 | 45,1 ms | 17,2 |

- **Aucun gain démontré** : +2,3 % en moyenne, mais les deux runs du lot 5
  diffèrent entre eux de 4 %. Pas de perte non plus.
- Le run 2 est le seul où l'auto a gardé 8 threads (à partir de 05:25:02 Z,
  scènes 7 à 10) : 25,3 ms contre 27,2 ms au run 3, resté à 4. Indice, un
  seul run.
- La 0.9.6 est sous les 38,8 fps de `20261227-164409` (f08d13b) : 34,6 et
  34,9, GPU 20 ms contre 17,9. Netflix et Chrome étaient ouverts ;
  régression ou charge, **pas départagé**.
- **Piste suivante, non mesurée** : le lissage (`LARP_EVEN_FRAMES`) retient
  1,4 à 2,3 ms par image en moyenne pendant ces runs. Les runs forcés du
  27/12 (40,5 et 42,8 fps) étaient sans lissage. À tester en coupant le
  lissage, toutes choses égales.

### Pause du travail moteur (28/12), point de reprise

L'utilisateur donne la priorité au mode en ligne ; aucun benchmark ni lot
moteur avant son accord. État : 987291b et 513e9e1 sont dans `merged` et dans
le moteur installé. Aucun gain de fps prouvé.

À la reprise, dans l'ordre :

1. **Coût du lissage** : quatre runs alternés, `LARP_EVEN_FRAMES` actif et
   coupé, même source. Le lanceur retire les `LARP_*` hérités : passer par
   deux builds de test. Demandé à l'utilisateur, reporté.
2. **4 contre 8 threads à façon fixe** (`LARP_DEFER_THREADS`), lissage dans
   l'état retenu au point 1 : l'auto n'a choisi 8 que dans un run sur deux.
3. **0.9.6 contre f08d13b** au repos (34,6 et 34,9 fps contre 38,8) :
   régression ou charge.
4. Profil CPU de ce PC avec `LARP_REA_PROFILE=<fichier>`
   (`crates/larp-loader/src/rea_prof.rs`), avant tout autre lot CPU.
5. Benchmarks des autres PC (a private script), aucun reçu au 28/12.

Conditions d'une mesure : PC au repos, jeu au premier plan, `frame_rate = 0`,
Medal et lanceur fermés, aucune compilation. Script des runs alternés
(`abba.sh`, `abba.py`) gardé dans le dossier de notes partagé des sessions,
hors dépôt.

## 5. Pistes classées par rendement attendu (après les lots 0 à 2)

| # | Piste | Gain attendu | Risque | Cache |
|---|---|---|---|---|
| 1 | Bindless identité en hébergé (lot 1) mesuré, puis constantes CPU certifiées et `native emit` | le plus gros gain structurel CPU ; upstream +3,6 fps sur 5090 | élevé (chemin neuf) | non (premier lancement rebâtit les pipelines) |
| 2 | `LARP_DEFER_LISTS=auto` **par défaut (lot 4, à mesurer)** | 12 à 24 % d'image en moins si des cœurs chôment, sinon rien | moyen (plantages signalés dans un fork externe, pas dans cette copie) | non |
| 3 | RR en hébergé : guides faits (lot RR) ; reste à mesurer, puis distance de hit / vecteurs spéculaires si le grain persiste | prérequis de toute qualité de reflets ; coûte des fps (RR plus lourd que SR) | moyen | non |
| 4 | Groupement des barrières sans rétrécissement (items 1-2 de DEEP) + `COPY_BATCH` | GPU surtout, < 1 ms CPU | moyen | non |
| 5 | Cache fast-bind : compteurs par tas ou par liste au lieu de globaux ; ajouter un compteur de hits d'abord | inconnu | moyen (effets de layout `draw.rs`) | non |
| 6 | Plafond d'octets de textures par soumission | accrocs en conduite | moyen-élevé (ordre, slots) | non |
| 7 | `LARP_ASYNC_BLAS=1` élargi (compaction) | ~16 mises à jour/img hors graphics | moyen-élevé | non |
| 8 | Route A (disposition native) si le lot 1 montre peu | tout le chemin natif | élevé (bake 65 Go, client en ligne à porter) | n/a |

## 6. Écart restant vers 60 fps

Chiffré sur les deux runs de comparaison (RR en repli SR, FG 2x, quality),
sur la référence 08:09 du build 1b (§1.3) et sur la référence 1.0 du
benchmark natif sans FG (§1.4), qui fait foi désormais :

| | Comparaison 05:19 / 05:29 | Référence 08:09 (RR active, FG 2x) | **Référence 1.0, §1.4 (natif, RR active, FG off)** | Cible 60 fps | Écart |
|---|---|---|---|---|---|
| fps moyen (images réelles) | 36,7 à 43,3 | 35,6 | **33,1** (28,9 ruelle de nuit, 36,2 port) | 60 | -45 % de temps d'image |
| image CPU (médian) | 28,8 ms | 28,7 ms | **28,9 ms** (p95 36,1) | < 16,7 ms | -12,2 ms (-42 %) |
| image GPU (médian) | 20,7 ms | 20,1 ms | **19,6 ms** avec RR (p95 24,1) | < 16,7 ms | -2,9 ms (-15 %) |
| 1 % low | 20,3 à 21,6 | 20,1 | **21,6** (0,1 % low 17,0) | > 45 | 4 accrocs > 50 ms, 252 micro-saccades |

Lecture : le CPU est le premier mur, et 93 % de son temps est sur les threads
du titre où tourne notre traduction en ligne ; aucune piste à code unique ne
rend 12 ms. L'ordre du tableau §5 tient : (1) bindless identité (supprime la
préparation des tables de descripteurs à chaque draw, 5 400 à 10 500 draws
par image) puis les constantes certifiées et le multidraw natif ; (2)
`LARP_DEFER_LISTS=auto` (traduction sur des threads à part, 5 cœurs
logiques libres sur 20) ; (4) barrières groupées et (7) BLAS en file compute
pour le GPU ; (6) plafond d'octets de textures par soumission pour les
accrocs. Si après (1) et (2) le CPU reste au-dessus de 20 ms, la route A
(disposition native, §5 ligne 8) devient la seule voie vers 60 fps.

## 28/12 : carrés clairs dans les vitres (vitre du balcon)

Demande directe de l'utilisateur, hors pause des performances. Des carrés
clairs clignotent dans le reflet des vitres, quel que soit le mode RR.

- **Cause.** Les six programmes `sr_tracing:CS_RaytraceVBuffer_*` testent la
  transparence du triangle touché en lisant les UV de son maillage. L'adresse
  passe par un `v_readfirstlane_b32` : sur PC, des rayons voisins d'une même
  vague touchent des maillages différents, et tous prenaient les UV du
  premier. Des rayons traversaient un mur plein ou s'arrêtaient sur un trou,
  par blocs, différemment à chaque image. Le défaut est dans le tracé, donc
  avant toute la chaîne RR.
- **Correctif.** Ces lectures sont inscrites dans `own_lanes` : chaque rayon
  prend sa propre valeur (mécanisme déjà utilisé par trois programmes
  d'ombre). Repris de la pull request 459 du projet d'origine, de ZakME,
  fermée là-bas et absente de notre base. Programmes : `6d7fe7745ab9c6d8`,
  `41d9434155880e8a`, `0fa0a1fcb90a8d21`, `08e50a381bf0a55d`,
  `381ef16494cc782d`, `8e5d070d8d4793ea`.
- **Vérifié.** 838 tests de `larp-shader` verts. Sur les programmes du jeu :
  6 sur 6 acceptés par `check_all`, validés par `dxil.dll`, pipelines créés
  sur la RTX 5070 Ti ; DXIL 384 896 puis 384 556 octets.
- **Pas vérifié.** Le rendu en jeu : l'utilisateur doit regarder la vitre du
  balcon. Pas de mesure de fps (pause). Pas d'essai sur AMD.
- **Cache.** Seuls ces six programmes sont retraduits. Pas de levier `LARP_*` :
  c'est une correction de justesse ; retour arrière par le moteur précédent.
- Si un grain fin reste dans les vitres, ce sera un autre défaut : les guides
  de RR décrivent la surface derrière la vitre (pistes : pull requests 1139 et
  1176 du projet d'origine).

## 29/12 : carrés clairs dans les vitres, suite (toujours là avec 6a6bf69)

- **Configuration lue.** Couche hébergée, vagues de 32, rendu 1120 x 624,
  reflets à la moitié : 1 texel de reflet = 3,4 pixels d'écran, 5 texels =
  17 pixels, la taille des carrés.
- **Écarté.** Les six traceurs corrigés sont dans la clé du cache avec leurs
  `own_lanes` : l'ancienne traduction ne peut pas resservir. Traduits comme
  sur la carte (`LARP_PC_BINDLESS=0 LARP_HOST_MAX_WAVE=32`), le rangement
  des rayons et la résolution temporelle des vitres ont leurs barrières au
  bon endroit ; rien d'anormal vu dans le pré-passage. Les lectures de première voie relues dans
  les traceurs de voxels et dans `CS_ResolveVBuffer` (cascades) portent sur
  des valeurs uniformes ; `RayMiss`, `ResolveGBuffer_Alpha` et
  `DeferredFallbacksAlpha` n'ont été que survolés.
- **Mécanisme.** `CS_TemporalResolve1_Alpha` (`34992f2b65a789a5`) range
  (0, 0, 0) pour un texel sans rayon, puis traite tout noir exact comme un
  trou, y compris un rayon tracé revenu noir. Un seul rayon éclairé dans une
  zone noire donne alors sa couleur entière à toute la fenêtre : un carré
  uniforme de 5 texels. Sans échantillon, l'historique n'est pas borné : les
  copies décalées qui s'effacent.
- **Correctif.** Un rayon tracé et noir compte comme un échantillon (vert
  relevé à 2^-63, invisible) ; un rayon retiré par le budget reste un trou.
  C'est un écart voulu avec le code de la console, qui a la même règle.
- **Pas prouvé.** Que les voisins soient bien des rayons tracés et noirs dans
  la scène du balcon. `tools/rd/glass_fill.py <moteur> show <copie>` écrit
  une copie qui les peint en vert ; `title` remet le code de la console. Du
  vert à la place des carrés confirme la cause, des carrés sans vert
  l'écartent.
- **Vérifié.** Programme du jeu validé et pipeline créé sur la RTX 5070 Ti en
  vagues de 32 (DXIL 33 516 puis 33 556 octets) ; validé en vagues de 64
  (33 416 puis 33 452), sans pipeline possible sur cette carte. Rendu en jeu
  et coût non mesurés ; aucune lecture ni écriture de texture en plus.
- **Cache.** Un seul programme retraduit. Pas de levier `LARP_*` : le lire
  changerait `by_hash.rs`, donc la clé de tous les programmes.

## 29/12 : reprise des performances, deux moteurs à essayer

Demande de l'utilisateur : reprendre la R&D avec les benchmarks reçus, au
moins 3 % de mieux, plus de fluidité, et deux moteurs à essayer. Base e699002.

- **Lecture des sept runs reçus (trois PC).** Le processeur limite partout :
  25,0 fps (i9-11900K, RTX 4070 SUPER), 31,3 à 36,3 (i9-10900K, RTX 5070 Ti),
  42,5 (Ryzen 7 8700F, RTX 5070, 1440p).
- **Perte 1 : les essais du mode automatique.** Dans les journaux, nos 4
  threads gagnent les 20 essais exploitables sur 20 (médiane 0,899), les 8
  battent les 4 dans 10 sur 13 (médiane 0,953). Pourtant 34 à 45 % du temps
  de jeu partait en essais, et un essai sans résultat remettait les threads
  du titre. Un essai attend maintenant le monde, s'arrête dès qu'il est net,
  ne change rien s'il ne trouve rien, se souvient des paires passées et
  s'espace jusqu'à 240 s.
- **Perte 2 : le lissage.** Il retenait un tiers des images. Rejoué sur neuf
  scènes enregistrées (4 threads, sans lissage 24,97 ms, 133 sauts de plus de
  8 ms pour 1000 images) : ancienne règle 1,05 ms par image et 24 sauts,
  nouvelle 0,36 ms au plus et 43 sauts. C'est un rejeu, pas une mesure en jeu.
- **Perte 3 : des vues relâchées alors qu'elles servent** (usage noté toutes
  les 8 images, relâchées après 4). Notées toutes les 3 images. Pull request
  877 du projet d'origine. Et les mêmes tampons d'entrée posés de nouveau
  gardent leur enregistrement (pull request 815).
- **Écarté.** Le compactage du ray tracing va avec les images longues, mais
  pour environ 1 ms sur 8 % des images. L'attente de Reflex ne coûte rien ici.
- **Moteur A :** tout ce qui précède. **Moteur B :** le même sans lissage et
  avec le profil `dist` (LTO complète, une seule unité de code).
- **Tests.** 38 échecs et 4 arrêts brutaux (`texevents`), exactement les mêmes
  sur e699002 sans ces changements.
- **Pas mesuré.** Aucun gain en jeu n'est établi avant les essais.
- La ligne `even frames: this minute` du journal dit aussi combien de temps
  les soumissions attendent nos threads (`submit_wait_ms_per_frame`).

## 29/12, 12 h : benchmark refait, et la vraie cause des écarts

Nouveau parcours `leonida-7th-v2` : sept scènes de 10 s mesurées, vitesses de jeu, rien ne change en pleine scène, 2 s d'élan non mesurées par scène, 2 s d'attente de textures au plus (10 s avant, toujours épuisées). Un passage dure environ 3 min, chargement compris. Les anciens passages ne se comparent pas (`route_hash` différent).

Première série annulée : la génération d'images 2x était active. L'utilisateur la veut coupée pendant les essais ; le script met `fg_multiplier` à `off` puis remet la valeur d'origine.

Série de six (O = moteur installé c98230f avec le nouveau parcours, A = engine-rd, B = A sans lissage, profil `dist`) :

| Passage | i/s | 1 % bas | écart d'une image à l'autre |
|---|---|---|---|
| 1 O | 34,2 | 22,7 | 2,91 ms |
| 2 A | 35,8 | 22,5 | 4,54 ms |
| 3 B | 38,5 | 23,2 | 7,60 ms |
| 4 B | 32,6 | 22,0 | 2,55 ms |
| 5 A | 37,7 | 24,5 | 4,65 ms |
| 6 O | 37,1 | 23,4 | 3,45 ms |

Aucun gain prouvé pour A ni B : O varie de 7,8 % entre ses deux passages. La cause est le choix du mode automatique des listes différées. Temps d'image par scène, tous passages réunis :

| Scène | nos threads | threads du jeu |
|---|---|---|
| Autoroute | 25,3 ms | 30,6 ms |
| Centre-ville, vitres | 28,8 ms | 31,9 ms |
| Plage | 25,1 ms | 29,1 ms |
| Balcon | 27,1 ms | 30,8 ms |
| Port | 25,2 ms | 29,5 ms |
| Club | 27,6 ms | 32,0 ms |
| Miroirs | 26,2 ms | 35,6 ms |

Le premier essai du mode automatique tombe pendant que le monde se charge encore, conclut mal, et garde les threads du jeu une à deux minutes (le passage 4 en entier). À mode égal, A n'est pas plus rapide que O, et son lissage à 6 ms est moins régulier.

Moteur C (commit 2b94b1d) : là où il y a la place pour huit threads, on part avec les nôtres, et une perte nette rend la main au jeu dès le premier essai ; lissage d'origine remis. Pas encore mesuré en jeu.

Reste ouvert : dans les miroirs, avec nos threads, une image longue (33 à 37 ms) alterne avec une courte (16 à 22 ms).

## 29/12, 19 h 30 : moteur C mesuré contre la base, moteur D compilé

Huit passages de `leonida-7th-v2`, génération d'images coupée, ordre O C C O O C C O. O est c98230f avec le nouveau benchmark, C est 2b94b1d (nos threads traduisent dès le départ, sans l'essai de début de partie).

| | O (4 passages) | C (4 passages) |
|---|---|---|
| images par seconde | 36,3 (34,9 à 37,6) | 38,6 (38,1 à 39,0) |
| 1 % des images les plus lentes | 23,4 i/s | 25,5 i/s |
| images de plus de 50 ms, en tout | 10 | 3 |
| écart moyen d'une image à la suivante | 3,41 ms | 3,50 ms |
| mémoire vidéo | 7328 Mo | 7360 Mo |

Temps d'image sur les sept scènes : 6,5 % de moins, les quatre passages de C au-dessus des quatre de O. La régularité d'une image à la suivante ne change pas. Dans la scène des miroirs, un passage de O à 38,9 ms grossit le gain.

Moteur D (a9d1e1d) : C, plus le moteur en ligne 61cd1d4, plus trois propositions de larp-more-better (809, 811, 1348), plus `LARP_DEFER_SPILL` (coupé par défaut). Compilé et testé (seuls des tests déjà rouges ou instables sous charge échouent), **pas mesuré** : la fenêtre du jeu a été fermée pendant le chargement du premier passage. Options à essayer, un passage chacune : 8 threads, `LARP_DEFER_SPILL=2`, `LARP_SENDPREP=1`, un groupe verrous, un groupe attentes.

### 19 h 37 : moteur D, un passage

38,7 i/s, 6,7 % de temps d'image en moins que la base (moyenne de quatre passages), 25,5 i/s pour le 1 % le plus lent, une image de plus de 50 ms, 7351 Mo de mémoire vidéo, aucune erreur au journal du jeu. Même niveau que C : les trois propositions de larp-more-better n'apportent rien de visible. Un seul passage, à la demande de l'utilisateur. Les options n'ont pas été essayées.

### 30/12 : correction de la mesure de C et D

La base O était compilée avec `--release` (LTO légère), C et D avec `--profile dist` (LTO complète, une seule unité). Les 38,7 contre 36,3 i/s mélangent donc le code et la compilation, et la part de chacun n'est pas mesurée. Le gain du mode « nos threads » (10 à 26 % de temps d'image selon la scène, première série) ne dépend pas de cela : il compare les deux modes à l'intérieur des mêmes passages. Règle pour la suite : comparer deux moteurs compilés avec le même profil.

## 30/12, 17 h 30 : moteur natif, première version plus rapide que D

Le jeu est converti une fois en `larp.exe` + `larp_hal.dll` + `larp_runtime.dll` (même principe que le mode natif de larp-more-better 0.9.0 et de Tequila 1.0.0), dans `C:\Game\7th-native`, à part du jeu installé. Un run par version, sans génération d'images, profil `dist` partout.

| version | i/s | 1 % bas | images > 50 ms | processeur | carte |
|---|---|---|---|---|---|
| D (installé, référence `20261229-183723`) | 38,7 | 25,5 | 1 | 24,7 ms | 17,8 ms |
| natif, traduction par le jeu (`20261230-154857`) | 34,1 | 22,5 | 3 | 28,0 ms | 18,5 ms |
| natif 5ee9657, réglage auto (`20261230-161449`) | 40,3 | 23,9 | 1 | 23,4 ms | 17,9 ms |
| natif 5ee9657, 8 threads fixes (`20261230-161820`) | 43,0 | 25,7 | 0 | 21,8 ms | 17,0 ms |

Cause de la lenteur d'origine : chaque `flush_roots` et chaque lot de mailles faisait attendre le thread du jeu jusqu'à la fin de la traduction (`thin::for_external`). Les deux sont maintenant des commandes de la liste (`NATIVE_FLUSH`, `MESH_BATCH`), avec les valeurs lues au moment de l'appel.

Tests : 17 échecs dans `pc_native`, `mesh_producer` et `lazy_spare_tests` avant et après, les mêmes ; la suite native passe aussi par le nouveau chemin avec `LARP_TEST_RECORDED_FLUSH=1`. Images vues dans six scènes sur sept.

Ce qui reste : 7,5 ms par image à attendre nos threads à la soumission (occupés à moitié : c'est l'enchaînement des listes, pas leur nombre) ; un lot de mailles refusé une fois par lancement (`Dropped`, déjà là avant ce changement avec la traduction différée) ; pas de mode en ligne ; paquets de textures (65 Go) non faits.

## 30/12, 18 h 25 : moteur natif installé dans le launcher

Demande : remplacer l'ancien moteur par le natif (43,0 i/s contre 38,7 pour D, un essai chacun, sans génération d'images), mode en ligne compris.

- `bin\7th-natif.exe`, `larp_hal.dll`, `larp_runtime.dll` et `larp-manifest.json` sont à côté de `7th.exe`, qui n'est pas modifié. Le launcher démarre le natif quand les trois fichiers et le jeu correspondent au manifeste, sinon `7th.exe` avec un avertissement. `[launcher] native = "off"` dans `lmb.toml` revient à l'ancien.
- La version mesurée à 43,0 n'avait pas le vrai mode en ligne : il a été ajouté depuis (05f3abe, 8b162a4). La version installée n'a pas été mesurée.
- Vu en ligne sur un serveur local, en invité, avec la version précédente (05f3abe) : connexion, monde, carte, chat, F9, F10. Environ 35 à 38 i/s affichées sur la plage.
- Corrigé ensuite et pas revu en jeu : bibliothèques du moteur prises pour des mods, vêtements, passants et formes des maisons coupés. 565 tests de larp-online passent.
- Pas vu : F2, F5, F6 (un invité n'y a pas accès), l'histoire avec cette version, le lancement par le launcher. Vérifié à blanc sur une copie du dossier installé : le launcher choisit bien `7th-natif.exe`.
- Le jeu converti vient de la copie de l'utilisateur : il ne se partage pas.

## 31/12, matin : reflets, ombres et brouillard pixelisés

Constat en jeu (capture de la voiture noire, 1280x720 vers 1920x1080) : points blancs dans les reflets des vitres et de la carrosserie, ombres grossières, brouillard en carrés. La carte est occupée à 60 ou 75 % à ce moment : il reste de la marge.

| Défaut | Cause retenue | Correction |
|---|---|---|
| Points blancs sur les surfaces brillantes | Ray Reconstruction recevait les rayons bruts des surfaces opaques ; l'amont a coupé cela par défaut en 0.9.1 | `LARP_RR_REFLECTION_CUT` à 0 par défaut (vitres et eau inchangées) |
| Anneaux sur les surfaces courbes | biais de textures trop faible sous Ray Reconstruction | courbe de NVIDIA reprise de 0.9.1 |
| Vitres qui grouillent | la vitre était décrite par ce qui est derrière elle, sans mémoire d'une image à l'autre | PR amont 1176 (contient 1139) : `LARP_RR_GLASS_GUIDES`, `LARP_RR_GLASS_MEMORY` |
| Carrés dans le ciel et le brouillard, vignettage coupé | la correction du vignettage n'était pas appliquée aux pipelines du moteur natif | PR amont 1048 |
| Brouillard quadrillé tous les 4 points | le jeu ne trace qu'un point sur quatre par image | filtre après la PR amont 1403, réécrit et compilé par nous : `LARP_FOG_SMOOTHING` |
| Brouillard et ombres en basse définition | valeurs de la console : brouillard à résolution bridée, ombres transparentes à la moitié | plancher de qualité, cartes de 12 Go et plus : `LARP_PICTURE_FLOOR` |
| Arrêt de 2 s à la première surface mouillée | passe compilée pendant l'image | PR amont 1334 |

Aucun fichier de shaders touché : rien à refaire de ce côté. Le plancher ne baisse jamais une valeur du jeu et laisse la main aux choix du joueur.

Vérifié sans lancer le jeu : le filtre du brouillard sur la carte (le quadrillage disparaît, un bord à 5 m devant un fond à 50 m reste net), les guides et la mémoire des vitres, le vignettage. À voir en jeu : tout le rendu, et le coût en images par seconde, qui n'est pas mesuré.

Non prouvé : une partie des points sur la capture est posée sur la voiture (toit, capot, aileron, mais pas le toit ouvrant), ce qui ressemble à des gouttes plus petites qu'un point calculé. Si des points restent sous la pluie, c'est la piste suivante.

## 31/12, après-midi : benchmark refait, avec un écran de chargement

Ce que montraient les anciens passages : dans les 7 scènes, l'attente des textures allait jusqu'à sa limite, donc la caméra partait pendant que le monde se chargeait encore. 17 des 38 images en retard des quatre passages du 29/12 tombaient dans la première seconde d'une scène. Ces saccades venaient du parcours, pas du moteur.

| Avant | Maintenant |
|---|---|
| attente de 3 s, départ même si ça charge encore | écran de chargement, départ dès que le monde est calme |
| les textures du trajet arrivent pendant la mesure | tout le trajet est parcouru une fois derrière l'écran |
| génération d'images selon le réglage du joueur | coupée pendant la mesure, puis remise |
| scène des miroirs, caméra immobile | centre-ville sous l'orage, caméra en mouvement |
| rien ne dit si une scène est partie trop tôt | chargement noté par scène, avertissement dans le rapport |

« Calme » : sol présent, aucun pipeline en attente, aucun accroc, et moins de 5 % du débit de textures le plus fort vu pendant ce chargement, pendant 1 s. Limite de 25 s par scène.

Les nouveaux passages ne se comparent pas aux anciens : le parcours a changé (`leonida-7th-v3`).

Pas encore vu en jeu : la durée réelle des chargements et le seuil des textures. La ligne « loaded in » du journal donne les deux.

### Premier passage en jeu (20261231-112505, 0.9.9.5)

37,1 i/s, 1 % low 22,3, 16 accrocs, pire image 51 ms, caméra jamais retenue, 0 image sur pipeline manquant.

L'attente était mal réglée. Quatre scènes sur sept sont allées à la limite de 25 s, les autres à 10 et 22 s. Une rue chargée continue de créer 40 à 150 textures par seconde, caméra immobile, alors que le seuil était à 40. Maintenant : moins de 5 % du débit le plus fort du chargement et un débit qui ne baisse plus. Le journal note les textures de chaque seconde, pour vérifier au prochain passage. Le parcours est inchangé, ce passage reste comparable.

Le rapport accusait la carte graphique pour les 16 accrocs. Sur les images lentes, le processeur met presque toujours plus de temps que la carte (par exemple 42,9 ms contre 34,5) : la cause est maintenant la plus longue des deux.

Comparé à la version native du 30/12 (20261230-161820), médianes par image sur les six scènes communes :

| | 30/12 | 31/12 |
|---|---|---|
| Image | 21,6 à 26,8 ms | 24,1 à 29,2 ms |
| Carte graphique | 15,1 à 20,2 ms | 20,3 à 24,6 ms |
| Envoi (processeur) | 19,4 à 23,6 ms | 19,5 à 25,6 ms |

La carte travaille 4 à 5 ms de plus par image. Suspect principal : le lot image du 31/12 (reflets, vitres, brouillard, ombres), dont le coût n'avait pas été mesuré. Pas prouvé : un seul passage de chaque, parcours légèrement différent, et Medal était ouvert juste après celui du 31/12.

## 31/12, soir : lot stabilité et petites cartes (correctifs publics)

19 correctifs proposés sur larp-more-better, relus un par un puis repris. Auteurs et numéros dans les commits. Aucun fichier de shader touché : rien à refaire chez les joueurs. Pas encore vu en jeu, aucun gain mesuré chez nous.

**Pris**

| Sujet | Numéros |
|---|---|
| Plantages et blocages | 1184, 1371, 1412, 1413, 1414, 1274, 1346, 1186 |
| Images par seconde qui restent basses | 1142 (après un feu ou une explosion), 998, 1339 |
| Cartes de 8 Go | 854 (3 à 5 i/s après un changement de réglage), 879, 885, 884 (« sauvegarde impossible ») |
| Attentes en moins | 868, 890, 878 |
| Journal plus clair | 876 |

Le 998 touche aussi ce PC : le passage du 31/12 a compté 225 371 refus de place dans la mémoire des matériaux, avec 43 Mo utilisés sur 128. La mémoire était en miettes. À relire au prochain passage : `pc_records_refused` doit tomber à 0 ou presque.

**Laissés**

- 877 : déjà chez nous (18a623c). 1334 : déjà chez nous. 1339 remplace 875.
- 887 : fait double emploi avec `LARP_STREAM_OUTPUT_MIPS`, et prend de la mémoire vidéo.
- 1348 : n'apporte plus rien, le même code est déjà là.
- 1185, 1390, 1391 : gros et éteints par défaut, personne n'en profiterait.
- 1345 : nos limites de mémoire vidéo couvrent déjà le cas.
- 1358 : touche le cache des pipelines pour corriger un compteur.
- 883 : une seule carte mesurée (+5 %, 3060 Ti), à essayer avec `LARP_ONE_QUEUE=1`.
- 1246 : path tracing, pas utilisé.
- 842 : la mesure de l'auteur ne montre pas l'effet.

**À part, sur `engine-shaders`** : 934 (carrés d'ombre sur Radeon) et 1224 (ombres des feuillages). Ils obligent tout le monde à refaire ses shaders : pas d'installation sans prévenir.

**Radeon RX 6000** (874, plantage à l'entrée dans le monde) : pas de moteur à changer. `LARP_NO_LIVE_QUADS=all`, posé par le launcher pour ces cartes seulement, à la préparation des shaders comme au lancement.

## 31/12, 20 h 30 : lecture du passage du lot réuni (20261231-184348)

**La fenêtre a perdu le focus pendant la mesure**, et le jeu s'est bridé tout seul à 30 images par seconde (`cap=unfocused:30` au journal) : 103 images à la fin du club, 88 au début de l'orage. La pire image du passage, 68 ms, est la première de ces images. Sur les images avec focus, comparées aux mêmes images du matin :

| | Matin | Lot réuni |
|---|---|---|
| Moyenne | 37,6 i/s | 41,4 i/s |
| 1 % bas | 22,7 | 25,3 |
| Pire image | 51 ms | 55 ms |

Un seul passage de chaque côté, et 11,6 Go de mémoire vidéo disponibles le matin contre 15,2 le soir. Le plafond ne s'applique plus pendant un benchmark.

**Les refus de place.** Le compteur ajoutait un refus par taille essayée (1 Mio, puis 512 Kio, etc.). En vrai, 10 demandes ont échoué pendant le benchmark, toutes derrière l'écran de chargement du club, et 3 410 dans les 4 dernières secondes, avant la fermeture. Un dessin refusé prend l'ancien chemin, plus lent : il n'est pas perdu.

La place n'était pas trop petite, elle était prise par du vide. Chaque liste de commandes réserve une page de 64 Kio à 1 Mio et la gardait entière jusqu'à la fin de son passage sur la carte. À environ 270 listes par image, les 120 Mio partaient, pour 1 à 4 Mio écrits par image (compte minimal, à 256 octets par bloc). Une liste qui se ferme rend maintenant la fin de sa page. Pas de mémoire vidéo en plus, donc rien à régler sur les cartes de 8 Go. Le compteur ne compte plus que les demandes sans aucune taille possible : ne pas le comparer à 17 460.

**Le lot de dessins perdu** (18:44:32) tombe 44 s après la fin du benchmark. Il ne vient pas des refus : aucun entre 18:43:11 et 18:44:38, et ce chemin sort avant toute demande de place. Le lot n'a pas touché ces fichiers. Cause probable : un pipeline pas encore prêt à son premier dessin, une fois.

**Les autres accrocs du club** (39 et 55 ms) ne tombent pas pendant un refus. Deux images lentes sont aussi présentes le matin près des mêmes endroits (47 et 41 ms). Cause non trouvée.
