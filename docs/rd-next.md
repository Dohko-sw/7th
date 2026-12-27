# R&D suivante : rattraper les performances du chemin natif 0.9.0

Notes prises le 2026-12-27 pendant la première session de jeu sur le build 7th
basé sur larp-more-better 0.9.0. Objectif annoncé : notre build doit atteindre
les performances du chemin natif de la 0.9.0. Difficile, pas impossible.

## 1. Où on en est

- Base : 0.9.0 « Moonshot », disposition **hébergée** (`bin\7th.exe` + `image\`).
  Upstream ne livre plus que la disposition **native** (`larp.exe` converti,
  `larp_hal.dll`, `larp_runtime.dll`, packs `.txp` par DirectStorage, bake
  d'environ 65 Go au premier lancement).
- Ce que la disposition hébergée n'a **pas** chez nous aujourd'hui, et que le
  natif a : le PC bindless (identité du tas de vues, coupé par défaut chez nous
  depuis le 2026-12-27, voir `dohko-changes.md`), le multidraw mesh natif, les
  packs de textures `.txp` par DirectStorage, les slots dynamiques
  `larp_recomp` (`dynslots`, `sga_step4b`).
- Ce qui est commun aux deux : compute asynchrone, bindless des descripteurs
  côté hôte, économies VRAM de Ray Reconstruction, scheduling des workers,
  plafond de résidence des mips à 3 ms par image, pool de matériaux 64 MiB.
- Nos propres gains portés : attente de fence, réveil du pacer FG, tail de spin
  adaptatif, moins de réveils manette, tas libres bornés sous la cible VRAM,
  hydratation PSO étalable, biais d'ombre, correctif du résolveur GI stable.

## 2. Deux routes possibles

### Route A : passer notre build en disposition native

- Tout le chemin de performance de la 0.9.0 d'un coup, et c'est la route que
  upstream maintient.
- À faire : porter le client en ligne (`crates/larp-online`) dans
  `larp_runtime.dll` (il n'est câblé que dans le binaire hébergé,
  `apps/larp/src/run.rs`), vérifier que nos hooks de `apps/larp/src/hooks.rs`
  ont un équivalent dans `native/baked_v2.rs` (fence wait, TTAS, frame ring,
  caméra FG), ajouter « Native Setup » au launcher 7th (il vit dans l'interface
  du launcher upstream, `launcher/apps/larp-launcher/src/native_setup/`),
  prévoir 65 Go de bake et le verrou `texture_bake_lock` avant de jouer.
- Risques : le bake est long et gourmand, le profil `data-online` et la copie
  des sauvegardes doivent suivre la nouvelle disposition, les noms `7th` ne
  s'appliquent plus qu'au launcher (le jeu converti s'appelle `larp.exe` par
  construction).

### Route B : rester hébergé et porter les briques une à une

1. **Recensement du tas de vues** : publier
   `larp_gpu::pc_bindless::publish_title_census` depuis le hook
   `frame_ring_graphics_init` de `apps/larp/src/hooks.rs` avec les mêmes
   globales du titre que `native/hooks.rs::publish_view_census` (RVA
   `0x75df188`, `0x75df190`, `0x75df168`, `0xa943aa8`, `0x75e7598`, build
   1.0.2.1). Puis réactiver `LARP_PC_BINDLESS` et regarder les refus dans la
   ligne `pc bindless: draws and dispatches`.
2. **Slots dynamiques** : `name_slots()` branche `larp_recomp::dynslots` et
   `sga_step4b` (pages de descripteurs en anneau, validation de queue). Sans
   eux, l'identité tient-elle ? À tester avec `LARP_PC_DYNSLOTS=0` d'abord.
3. **Multidraw natif** et **`.txp`** : à inventorier dans `larp_gpu` et
   `larp_hle::modules::hosted_dstorage` pour voir ce qui est partagé.
4. Si une brique exige `larp_recomp` partout, la route A gagne.

## 3. Mesures à faire avant de décider

- Référence hébergée 0.9.0 : une session de 10 minutes, fenêtre au premier plan,
  `LARP_UNFOCUSED_FPS = "0"`, même scène que la référence 0.8.1 archivée dans
  `C:\Game\7th\logs-archive\2026-12-26-081-rd-build-last-session`. Comparer
  avec `tools/rd/rd_report.py`.
- Référence native 0.9.0 : installer le paquet Moonshot tel quel dans un
  dossier à part (hors `C:\Game\7th`), faire le bake une fois, jouer la même
  scène 10 minutes. C'est la cible chiffrée.
- Le premier lancement retraduit les shaders (nouveau format) : ne jamais
  mesurer la première session après un changement de `crates/larp-shader/`.

## 4. Chantiers connus à côté

- Reflets sous la pluie : A/B des commutateurs du groupe « Image »
  (`LARP_RR_WATER_CUT`, `LARP_RR_REFLECTION_CUT`, `LARP_RR_GLASS_CUT`), puis
  lecture des logs. Issues upstream 947 et 936.
- Vérifier en jeu que la traînée sombre derrière les véhicules a disparu
  (résolveur GI stable corrigé) et qu'il ne réapparaît pas de scintillement
  sur les surfaces immobiles ; régler `STEADY_STALE_REL` / `STEADY_STALE_SIGMA`
  si besoin (`crates/larp-gpu/src/shaders/steady.hlsl`).
- En ligne : touche M pour la grande carte et levée du brouillard (VI:MP le
  fait par une fonction interne du jeu dont on n'a que l'adresse), modèle du
  joueur par un nouveau ped (`SET_PLAYER_MODEL` ne fait rien en freeroam).
- Tests du launcher : `launch::` échoue en bloc quand un `7th-launcher.exe`
  tourne (mutex `Local\7th-start` partagé). Donner aux tests leur propre nom
  de mutex ou les faire passer en série. Le test
  `source_files_uses_microsoft_game_config_executable_name` échoue aussi sur la
  0.9.0 vierge (casse de nom de fichier), pas à nous.
- `launcher/target` du dossier de travail n'a pas pu être remplacé par le
  cache 0.9.0 (accès refusé, un processus le tenait) : le premier build du
  launcher depuis `C:\Game\Portage Dohko` recompile tout, environ 5 minutes.

## 5. Outil de mesure : VItals (benchmark en jeu)

Source : https://github.com/MistaOmega/VItals (MIT, Rust, « early », testé sur
Vodka). Archive 0.3.4 fournie par l'utilisateur le 2026-12-27, extraite dans
`C:\Game\DEV\vitals-0.3.4` (binaire `mods\VItals.asi` seulement, pas la source).

- Ce qu'il fait : un vol de caméra fixe au-dessus de la carte (`routes/leonida.json`),
  temps entre Presents acceptés via son propre hook DXGI, images réelles séparées
  des images générées par le compteur du jeu, 1 % low, hitches (>= 25 ms, 1,45 x
  la médiane), microstutter par l'heure d'affichage que donne Windows, cause
  nommée si le runtime la fournit. Résultats dans `%LOCALAPPDATA%\VItals\results`
  (`frames.csv`, `report.html`), comparaison d'un run à l'autre et d'un runtime
  à l'autre si même route, résolution et PC. C'est exactement l'outil pour la
  cible chiffrée de la section 3 (hébergé 7th contre natif Moonshot contre Vodka).
- Prérequis : ViceHook 0.28.1 ou plus (0.21 sans l'entrée du menu pause). Chez
  nous : VISE embarque la compatibilité ViceHook (voir `mods/inventory.rs`),
  donc VItals irait dans `mods\` avec VISE actif. À vérifier en jeu, VISE n'est
  pas cité par le README de VItals. Touche F11.
- `vitals-host` : petite bibliothèque Rust MIT sans dépendance. Mémoire partagée
  nommée `Local\VItals-1-<pid>`, anneau de 1 Mo. Le runtime appelle
  `vitals_host::init("7th", version)` au démarrage, puis
  `vitals_host::frame(&Frame { begin, end, kind: Kind::Rendered | Generated,
  gpu_us, shader_misses, .. })` autour de chaque Present réussi. Sans `init`,
  rien ne se passe. L'intégrer dans `larp_gpu::host` (là où la ligne de
  frame compte déjà les ms de préparation, les copies, les PSO en cours)
  donnerait à VItals les causes « shaders en cours », « copies », « GPU », « CPU »
  au lieu de « cause inconnue ». Chantier court et à fort rendement pour la
  R&D : il remplace le chronomètre à la main.
- Hygiène de mesure : couper le graphe en direct pour les chiffres exacts,
  fenêtre active tout le run, FG fixe, deuxième session après tout changement
  de shaders, résolution identique entre les runs comparés.
- **Installé le 2026-12-27** dans `C:\Game\7th` : VISE 1.1.0 (ViceHook ABI 0.34.0,
  `vise-mnk.asi` coupé par le launcher puisque le moteur gère clavier et souris),
  `mods\VItals.asi` (sha256 `ff774394…578d89`), moteur `bin\7th.exe` avec
  `vitals-host` (ligne `vitals: frame facts published` au démarrage).
- **Protocole d'un run** : launcher, Jouer (histoire), charger la partie, sortir
  du véhicule, attendre de pouvoir bouger, F11 (ou menu pause > VItals), lancer
  le check-up, ne pas toucher à la fenêtre jusqu'à la fin. Résultats dans
  `%LOCALAPPDATA%\VItals\results\<run>\` (`report.html`, `frames.csv`,
  `run.json`). Pour comparer : même route, même résolution, même préréglage,
  FG identique ; VItals trace le run précédent en crayon derrière le nouveau.
  Premier run après un changement de shaders = run d'échauffement, à jeter.

## 6. Cache de shaders : ce que le launcher 7th fait et ne fait pas (2026-12-27)

- Le « bake » de shaders du launcher 0.9.0 (`apps/larp-shader-baker`, étape
  Native Setup) produit le pack PC Bindless (`VPC9`). Notre disposition
  hébergée tourne avec le PC bindless coupé : ce pack n'y est jamais lu. Il
  redevient utile le jour où la route B (recensement du tas de vues sur le
  hook hébergé) rallume le bindless ; à ce moment-là brancher le baker dans
  le launcher est le bon chantier.
- En attendant, le launcher 7th offre « Préparer le cache » : un run
  `LARP_PRELOAD=1` + `LARP_PREWARM_TIER=full` qui traduit et compile tout ce
  que les runs précédents ont listé, puis quitte avant la première entrée.
  Même travail que le premier lancement, mais sans attendre devant le jeu, et
  déclenché dès qu'un nouveau `bin\7th.exe` est installé.

