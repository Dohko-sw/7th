# R&D moteur 7th : réflexions, ombres, rendu, performance

Fork privé de larp-more-better 0.8.1 (`docs/dohko-changes.md` liste les autres changements du fork). Date : 2026-12-26. Matériel de référence : RTX 5070 Ti 16 Go, 20 threads, 240 Hz, profil Series X, DLSS balanced + Ray Reconstruction (RR), FG 2x, `rt_ultra = "crisp"`, `rr_raw = true`.

Chemins relatifs à la racine du dépôt ; `gpu/` = `crates/larp-gpu/src/`, `hle/` = `crates/larp-hle/src/`.

## 1. Résumé

| Axe | Changement livré | Variable (défaut) | Gain | Mesure |
|---|---|---|---|---|
| Réflexions | Les éclats d'eau et de verre sont bornés à 48 au lieu d'être mis à zéro | `LARP_RR_RAW_PEAK` (`clamp`) | reflets de soleil conservés sur l'eau et les vitres | test GPU du shader ; scène coucher de soleil |
| Réflexions | Distance de trace réglable en mode raw (où `crisp` n'agissait pas) | `LARP_RR_RAW_TRACE_SCALE` (`1.0`) | immeubles lointains tracés dans les vitres à `1.5` | `LARP_CARD_TIMES` : poste trace, +5 à 15 % attendu |
| Ombres | Biais constant et de pente des PSO d'ombre réglables | `LARP_SHADOW_BIAS_SCALE`, `LARP_SHADOW_SLOPE_SCALE` (`1.0`) | acné / peter-panning ajustables sans toucher au titre | A/B visuel soleil rasant |
| Rendu | Cache de mips 950 Mio au lieu de 512 sur 16 Go | `LARP_KEPT_MIPS_WIDE` (on) | moins de textures floues au retour dans une zone | `mips_kept_mib`, `mips_misses` par minute |
| Rendu | État de la netteté exact sous RR dans le menu | aucune | exactitude | menu F10 |
| Performance | Rapport 5 s écrit hors du `Present` | `LARP_ASYNC_METER` (on) | `longest` de la ligne frame-time | ligne `times between presents` |
| Performance | Cadence de l'hydratation PSO réglable | `LARP_PSO_HYDRATE_GAP_MS` (`8`) | CPU des 3 premières minutes étalable | `larp-pipelines-1` dans `cpu_minute_summary` |
| Mesure | Occupation GPU par défaut, focus / plafond / FG / listes / barrières dans la ligne d'image | `LARP_CARD_CLOCK` (on) | tranche CPU vs GPU, repère un plafond caché | ligne d'image |
| Mesure | `translate` imprime la durée et les octets DXIL | aucune | mesures avant/après exigées par le dépôt | section 8 |
| Mesure | Compteurs minute : shadow maps, cache de mips, couverture des guides RR | aucune | prouve l'effet de chaque réglage | `vram_minute_summary` |
| Outil | `tools/rd/rd_report.py` : tableau par minute et comparaison A/B de deux logs | | | |
| Robustesse | Barrières de copie carte légales sur une source sans UAV ; commutateurs des allocateurs lus hors des destructeurs ; `card_clock_line` muette à `LARP_CARD_CLOCK=0` | aucune | plus d'abandon silencieux du processus (`Close` refusé, destructeur de thread-local) | section 11 |

Aucun changement ne touche `crates/larp-shader/`, `shaders/` ni `gpu/shader_cache.rs` : le cache de shaders de l'utilisateur reste valide. Les PSO d'ombre sont recompilés une fois si une échelle de biais est changée (leur clé change exprès).

## 2. Méthode

Cinq agents d'exploration en lecture seule (réflexions, ombres, rendu, performance, infrastructure de mesure) ont rendu des rapports avec `fichier:ligne`, archivés dans le dossier de notes de la session (`explore-*.md`). La synthèse (`plan.md`) a classé les items par rapport gain/risque. Quatre agents d'implémentation ont travaillé en parallèle sur des fichiers disjoints (lots A à D), un cinquième sur la ligne d'image et le script (E1), un sixième a branché les compteurs dans la ligne minute (E2). Chaque lot a consigné ses gains dans `impl-<lot>.md` au fur et à mesure.

## 3. Constats transverses

1. **La session de référence ne valait rien.** `logs/play.log.err` du 26/12 tourne à 30,0 fps plafonnés : `LARP_UNFOCUSED_FPS=30` (défaut du launcher, `launcher/crates/larp-settings-core/src/registry.rs:258`) et une fenêtre probablement sans focus. La ligne d'image ne disait ni le focus ni le plafond : elle le dit maintenant (`focused=`, `cap=`).
2. **Le rendu interne est 1120x624** pour 1920x1080 de sortie (DLSS balanced). C'est la première limite de netteté, d'ombres écran et de rayons de réflexion (un rayon par pixel rendu). `rr_mode = "quality"` (1280x720, +32 % de pixels) est le levier le plus fort et ne demande aucun code.
3. **Limite CPU ou GPU inconnue** : « no card clock ». `LARP_CARD_CLOCK` est maintenant actif par défaut.
4. **`rt_ultra = "crisp"` n'agit que sur la GI en mode `rr_raw`** : `apply_tune_armed` (`hle/rtultra.rs`) saute `tune_reflections` dès que la chaîne brute est demandée. `reflection_quality` est ignoré (Ultra forcé, `hle/settings.rs:433-441`) ; `dlss_preset` est inerte sous RR (preset RR = F, `LARP_DLSS_RR_PRESET`).
5. **`LARP_NVIDIA_SHADOW_REPLACE` est inerte** : aucun shader de remplacement n'est livré (`shaders/replace/` ne contient que `README.md`, `bin\shader-replace` que `MANIFEST.json`, log `usable=0`). `191ecaed66eea3b1` (`CS_ShadowRenderTiledCascades`) est traduit.
6. **`local_shadow_quality = "medium"` est une baisse** imposée par le préréglage `ps5_pro` (`registry.rs`, `presets.rs:465`) ; le titre demande `high`.
7. **Sur le verre, 22 % des guides RR capturés sont refusés** (« glass layer has no defined layout ») et 9 % jamais consommés : RR reçoit alors les guides de la surface derrière la vitre. Compté désormais par cause (`rr_glass_dropped_layout`, `rr_layout_untracked`, `rr_layout_undefined`) pour trancher avant de coder une récupération (section 10).

## 4. Réflexions (lot A)

### 4.1 Éclats d'eau et de verre bornés (`LARP_RR_RAW_PEAK`)

- **Problème.** Un reflet de soleil sur l'eau ou une vitre devenait noir dans la chaîne brute.
- **Cause.** `gpu/rrraw/layers.rs:178` (v0.8.1), shader des couches eau et verre : `if (!all(color > -65000.0 && color < 48.0)) color = 0.0;` : tout échantillon dont un canal atteint 48 est mis à zéro.
- **Fait.** `gpu/rrraw/layers.rs:226-228` : les valeurs non finies ou aberrantes sont toujours rejetées (`!all(color > -65000.0 && color < 65000.0)`), mais un pic >= 48 est ramené à la borne (`color *= 48 / peak`) ; `zero` (bit 3 de `flags`, `FLAG_PEAK_ZERO`, `layers.rs:28-67`) restaure v0.8.1. Le bornage existant `scale > 1.0 && peak > 24.0` est intact. `bindings()` (`:143-180`) reçoit le mode, `plan()` (`:88`) lit `peak_mode()`.
- **Variable.** `LARP_RR_RAW_PEAK` = `clamp` (défaut) | `zero`.
- **Mesure.** Test GPU `rrraw_layers_scale_a_peaking_sample_down_or_zero_it_and_drop_nonfinite_ones` (`layers.rs:355`) : (100, 10, 0) -> mot RGB9E5 `0xa8004d80` = (48, 4.8, 0) en `clamp`, `0` en `zero` ; (1, 1, 1) inchangé ; NaN et +inf -> 0 dans les deux modes. En jeu : coucher de soleil sur l'eau et vitrine au soleil, A = `zero`, B = `clamp`.
- **Risque.** Faible à moyen : RR reçoit 48 là où il recevait 0, soit la même borne que celle déjà tolérée à 47,9.
- **Cache.** Aucun : HLSL de la couche compilé au démarrage (`energy.rs:347` `cached_pass`, `OnceLock` par module, rien sur disque).

### 4.2 Distance de trace en mode raw (`LARP_RR_RAW_TRACE_SCALE`)

- **Problème.** `SR_TRACE4` reste à 75/150/75/75 en mode raw : les façades lointaines ne sont pas tracées dans les vitres ; `crisp` promet x1,5 mais ne l'applique pas.
- **Cause.** `hle/rtultra.rs:723-730` (v0.8.1) : `apply_tune_armed` saute `tune_reflections` si `asked()` ; avec `LARP_RT_ULTRA=off` et sans `LARP_RR_DENOISER`, `frame()` sortait même avant.
- **Fait.** `hle/rtultra.rs:213-249` : `parse_raw_trace_scale`, `raw_trace4(scale) = STOCK_TRACE4 * scale` borné 50..600, `raw_trace_scale()`. `:761-777` `apply_tune_armed_with` : quand `asked()` est vrai et qu'une échelle est posée, écrit `SR_TRACE4` et RIEN d'autre (`min_alpha2`, `denoise`, `spatial`, `cap`, `ramp`, `min_blend` intacts, vérifié par sentinelles). `:779-838` : décision au premier `frame()` d'un boot armé, contre les globals stock ; chemin sans preset (`raw_trace_frame`) pour que la variable agisse quel que soit `LARP_RT_ULTRA` ; `restore_stock_armed` remet la distance stock.
- **Variable.** `LARP_RR_RAW_TRACE_SCALE` = `1.0` (défaut : aucune écriture, v0.8.1 strict) ; `0.5`..`4.0` ; `1.5` = valeur de `crisp` (112,5 / 225 / 112,5 / 112,5).
- **Mesure.** Tests `the_raw_trace_scale_parses_within_its_range_and_scales_the_stock_distances`, `an_asked_frame_with_a_raw_trace_scale_writes_the_trace_distance_and_nothing_else_of_the_reflections`. En jeu : `LARP_CARD_TIMES="1"`, vitrine face à une avenue, `1.0` / `1.5` / `2.0`, ligne `RT Ultra: raw reflection trace distance scale live on this armed boot`, poste trace de `the card's time by what ran`, p99.
- **Risque.** Moyen : coût GPU ; le rôle exact des quatre composantes est déduit du code de la couche, pas documenté par le titre.

### 4.3 Télémétrie des réflexions

Zones GPU `rrraw energy`, `rrraw layers`, `rrraw guides` (`gpu/rrraw.rs:805-807`, `cardzones::own`, coût nul sans `LARP_CARD_TIMES`) : le temps des passes de la couche n'est plus compté dans la zone précédente. Compteurs cumulés dans `vram_minute_summary` : `rr_frames_raw`, `rr_frames_not_raw` (`gpu/rrraw/state.rs:968-978`), `rr_glass_captured`, `rr_glass_recorded`, `rr_glass_dropped_layout`, `rr_glass_dropped_other`, `rr_glass_unused`, `rr_water_*`, `rr_layout_untracked`, `rr_layout_undefined` (`gpu/rrraw/guides/surfaces.rs:862-883`).

### 4.4 Sans code

`LARP_DLSS_RR_MASK = "off"` (le titre ne fournit aucun masque ; le masque ne contient que la détection firefly, `gpu/dlss/mask_combine.rs:138`), `rr_mode = "quality"` puis `"native"` (1,5 à 2 Gio de scratch RR en native), `LARP_DLSS_RR_PRESET = "e"` contre F.

## 5. Ombres (lot B)

### 5.1 Biais des PSO d'ombre (`LARP_SHADOW_BIAS_SCALE`, `LARP_SHADOW_SLOPE_SCALE`)

- **Problème.** Acné et peter-panning des ombres du titre non réglables : le biais constant et le biais de pente sont pris tels quels du PSO du titre.
- **Cause.** `gpu/pipeline/host.rs:184-187` (v0.8.1) : `scale_bias` ne connaissait que le x256 D16->D24 et ignorait la pente ; `host_raster` (`:297-322`) ne savait pas si le pipeline dessine des ombres ; `gpu/pipeline.rs:1714-1757` lit les sous-objets dans l'ordre du titre, le shader parfois après le rasterizer.
- **Fait.** `gpu/pipeline/host.rs:30,35` : `GraphicsState` gagne `title_slope` et `shadow` ; `:196-218` `ShadowScales::apply` (biais arrondi au plus proche et saturé, pente multipliée, `DepthBiasClamp` inchangé) ; `:228-278` parseur et `shadow_scales()` ; `:286-298` `scale_bias` applique D16 puis les échelles si `shadow` (idempotent, indépendant de l'ordre) ; `gpu/pipeline.rs:1761` `set_shadow(shaders.iter().any(|s| s.shadow))` avant `hand_out`, donc avant tout `describe()` : la clé du pipeline et le nom du blob reflètent la valeur mise à l'échelle (un blob compilé avec l'ancien biais ne peut pas être rechargé sous la même clé). `host_raster_for` (`:416-437`) couvre les états décodés depuis la liste des runs précédents.
- **Variables.** `LARP_SHADOW_BIAS_SCALE`, `LARP_SHADOW_SLOPE_SCALE` : `1.0` (défaut), `0.25`..`4.0` ; hors plage : warn et `1.0`.
- **Mesure.** Tests : `shadow_pipelines_alone_take_the_shadow_scales` (1000 / 2.0 avec 2.0 / 0.5 -> 2000 / 1.0, non shadow intact), `shadow_scales_at_one_leave_the_description_and_key_as_they_were` (bit-identique à 1.0, aussi en D16), `the_description_changes_with_the_shadow_scales`, `legacy_windows_blobs_are_ignored_and_incomplete_identity_reuses_only_memory` toujours vert. En jeu : soleil rasant sur sol plat, contact pied/sol, mur presque parallèle au soleil ; A/B/A 1.0, puis 2.0/1.0, 1.0/2.0, 0.5/0.5 ; ligne `shadow pipelines: depth bias scaled`.
- **Risque.** Moyen (acné si trop bas, décollement si trop haut). Nul à 1.0.
- **Cache.** Aucun pour les shaders ; les PSO d'ombre sont recompilés une fois quand l'échelle change.

### 5.2 Télémétrie des shadow maps

`gpu/resource.rs:476-551` : textures de profondeur avec accès non ordonné (candidates shadow maps et cibles d'éclairage) comptées à la création (`depth_uav_made`) et décomptées au `Drop` ; octets estimés par `depth_texture_bytes` (somme des mips x tranches x octets du format x échantillons) ; octets hôte réels des jumeaux couleur et plan. Champs minute : `depth_uav`, `depth_uav_mib`, `depth_uav_twin_mib`, `depth_uav_max`, `depth_uav_made`. C'est ce qui dira ce que coûte chaque niveau de `directional_shadow_quality` et `local_shadow_quality`.

### 5.3 Sans code

- `local_shadow_quality = "high"` (retour au niveau du titre).
- `[raw_block] directional_screen_space_shadow_quality = "3"`, puis `directional_shadow_quality` et `soft_shadows = "ultra"` une clé à la fois ; garder `shadow_alpha_shadow_quality = "high"` (ultra = demi-résolution, `crates/larp-game/src/settings.rs:946`).
- `rt_local_shadows = "medium"` avec `LARP_RT_LOCAL_SHADOWS_ABOVE_RETAIL = "1"` dans `[overrides]`, au démarrage seulement (`hle/settings.rs:260-266`) : le bridage visait des blocs 16x16 dont l'encodage est corrigé depuis (`crates/larp-shader/src/emit/by_hash/code.rs:1610-1629`) ; à vérifier de nuit sous un lampadaire.
- `bin\shader_overrides\ombres.json` avec `{"922e1d0ee1e19a85":{"wave_mode":"LanePairs"}}` : `CascadesAlphaCB` en paires de lanes au lieu de la forme « stripped » (dossier `shader_overrides` à côté de l'exécutable, `crates/larp-shader/src/emit/by_hash/tune_table.rs:517-549`) ; change la clé de ce seul programme ; exclu exprès en amont pour un risque de « 255-GPR cliff », donc un A/B, pas une recommandation.

## 6. Rendu général (lot C)

### 6.1 Cache de mips plus large (`LARP_KEPT_MIPS_WIDE`)

- **Problème.** Sur 16 Go le plafond des mips gardés vaut 512 Mio et le journal montre le cache plein (503,6 / 512) : relectures et textures floues au retour dans un quartier.
- **Cause.** `gpu/mips.rs:3059-3069` (v0.8.1) `kept_limit` : `(target / 24).clamp(128, 512 MiB)` hors cartes >= 19 968 Mio (2048) et < 7 Gio (192).
- **Fait.** `gpu/mips.rs:3080-3127` : palier `(target / 16).clamp(512, 1024 MiB)` si `12 GiB <= dedicated < 19 968 Mio` et pas de cap explicite ; `kept_limit` reçoit `wide: bool` (pure, testée) ; `LARP_KEPT_MIPS_MB` gagne toujours ; plancher `LARP_KEPT_FLOOR_MB` 0 : `drop_for` draine jusqu'à 0 sous pression (`:2842`, test `a_wide_ceiling_still_drains_for_the_ceiling_and_to_the_zero_floor_under_pressure`).
- **Variable.** `LARP_KEPT_MIPS_WIDE` on (défaut) ; `0` restaure 512 Mio.
- **Mesure.** Calculé par les tests : 16 Go / cible 15 200 Mio -> 950 Mio (+438) ; 12 Go / 7 680 Mio -> 512 ; 19 Gio -> 1024 ; 10 Go inchangé. En jeu : aller-retour entre deux quartiers éloignés, `mips_kept_mib` (~940 contre ~504), pente de `mips_misses` et `mips_evictions` au second passage, textures floues les deux premières secondes.
- **Risque.** VRAM +438 Mio sur 16 Go, entièrement évictable ; rien ne change sous 12 Gio ni sur les grandes cartes.
- **Compteurs.** `mips_hits` (`Store::find` `FROM_KEPT`), `mips_misses` (trois sorties `NOT_FOUND`), `mips_rereads` (nom revu dans `trimmed_recent`, sous-estime), `mips_evictions` (`take_named`), `mips_limit_mib`.

### 6.2 Netteté sous RR

`gpu/sharpen.rs:816-837` : `status()` ne matchait que `DLSS` et `FSR` ; sous RR (`dlss::upscaler() == DLSS_RR`) le menu disait « The title's own upscaler is not sharpened » alors que `sharpen::record` tourne pour SR et RR. `status_for` pure et testée (`the_status_names_the_sharpener_under_ray_reconstruction_as_under_super_resolution`) ; libellé « FidelityFX CAS (DLSS Ray Reconstruction) ». Aucun effet sur l'image.

### 6.3 Sans code

`rr_mode = "quality"` (+32 % de pixels internes) ; `sharpening = 0.2` à `0.3` (la force est appliquée deux fois dans `cas/CAS_Main.hlsl`) ; `LARP_KEPT_MIPS_MB = "1024"` contre 950 automatique ; `LARP_SL_TAG_DROP_GRACE = "1"` (une perte de tag FG en session) ; `LARP_FG_CAMERA = "synced"`.

## 7. Performance (lot D)

### 7.1 Rapport 5 s hors du `Present` (`LARP_ASYNC_METER` on)

- **Problème.** Une image sur 300 (60 fps) écrivait ~20 lignes, une requête DXGI et prenait plusieurs verrous dans `Present`.
- **Cause.** `gpu/host.rs:22063-22071` branche synchrone ; `gpu/perf_flags.rs:458` `env_bool_default_off`.
- **Fait.** Lecture du chemin asynchrone (`MeterReport` rempli sur le thread du Present, `Reporter` `try_lock` jamais bloquant, file bornée 4, thread `larp-meter-report`, arrêt propre par `finish_meter_reports`) : complet et sûr. `gpu/perf_flags.rs:464-471` défaut ON ; `:995` snapshot mis à jour. Les tests du compteur forcent le chemin synchrone (`host.rs` `meter_tests::second`, `with_forced`).
- **Mesure.** `longest` et `largest` de `times between presents` (pas les centiles) ; absence de `frame meter: N reports dropped`.
- **Risque.** Faible.

### 7.2 Hydratation PSO étalable (`LARP_PSO_HYDRATE_GAP_MS`)

- **Problème.** 27 à 48 s de CPU par minute pendant les 3 premières minutes (`larp-pipelines-1`), pour 2 048 PSO et 72,7 Mo de blobs.
- **Cause.** `gpu/pipeline/make/hydrate.rs:9` `const GAP = 8 ms`, utilisé `:142`, `:151` et `gpu/pipeline/make.rs:2361`.
- **Fait.** `hydrate.rs:19-51` `parse_gap_ms`, `gap()` ; `:183`, `:192` et `make.rs:2361` utilisent `gap()`.
- **Variable.** `1`..`1000`, défaut `8` (inchangé). Essayer `40`.
- **Mesure.** `larp-pipelines-1` dans `cpu_minute_summary` ; `pipelines: hydrated cached graphics` ; `pso_wait_ms_sum` dans `driving telemetry` pour le coût éventuel.
- **Risque.** Faible : un PSO non hydraté est créé à la demande comme avant.

### 7.3 Outillage `translate`

`apps/larp/src/translate.rs:189` `Instant` ; `:77-78` `dxil_bytes` et `dxil_stage_bytes` dans `Tally` (additionnés dans `merge` `:152-155`, comptés au `Ok(shader)` de `emit::emit` `:528-530`) ; lignes `DXIL bytes   N (M programs; vertex and pixel X, compute Y, mesh Z)` et `wall time    N.NNN s`. Tests : `merge_adds_dxil_bytes_in_all_and_by_stage_kind`, `the_wall_time_line_is_aligned_with_the_others_and_to_the_millisecond`.

### 7.4 Commutateurs shader existants (analyse, aucun code)

Quatre commutateurs de `crates/larp-shader/src/emit/mod.rs` sont inactifs par défaut et entrent dans la clé du cache (`gpu/shader_cache.rs:295` `hash_switches`) : les activer retraduit tout au premier lancement, les deux jeux de blobs coexistent.

| Commutateur | Fait | Archi |
|---|---|---|
| `LARP_E3_LOAD_VEC_WIDE` | `s_buffer_load` en `Load2/4` directs, vectorisation des chargements décalés | générique |
| `LARP_E3_UNIFORM_VIEWID` | uniformité étendue, élimination de `ReadLane`, `dx.viewIdState` exact | générique, visé NVIDIA |
| `LARP_W32_CBV_REMAT` | rematérialisation des constantes immuables dans les shaders à >= 120 registres, bit-exact ; désactive `w4_cliff` | pensé sm_120 |
| `LARP_BLACKWELL_REG_OPT=auto` | quatre passes SSA bit-exactes, table par hachage mesurée sur GB202 (la 5070 Ti est GB203, même ISA) | Blackwell |

Piège : `translate` n'appelle ni `set_host_nvidia` ni `set_host_blackwell` ; `LARP_HOST_MAX_WAVE=32` imite seulement la taille de vague. Les deltas d'octets restent probants pour les passes elles-mêmes ; la confirmation est en jeu. Mesures : section 8.

### 7.5 Sans code

Préalable : `LARP_UNFOCUSED_FPS = "0"`, fenêtre au premier plan, FG fixe, une variable par session de 10 minutes.

| Variable | Essai | Preuve dans le journal | Mesure |
|---|---|---|---|
| `LARP_CARD_TIMES` | `1`, session à part | `the card's time by what ran (LARP_CARD_TIMES)` | temps GPU par poste |
| `LARP_DEFER_LISTS` | `auto` | `deferred lists (auto): ... translate for the next N s` | `ms preparing`, p99 au-delà de 7 000 draws |
| `LARP_SENDPREP` | `1` | `sendprep per frame: calls X, split Y` | `ms preparing` |
| `LARP_HOST_OFFLOCK_PREP` | `1` (après SENDPREP) | `perf: immutable submission planning before the host lock` | `ms preparing`, p99 |
| `LARP_TTAS_SPIN_CAP` | `256` | aucune ligne (lu en silence) | `process_cores`, p99 |
| `LARP_PSO_HYDRATE_GAP_MS` | `40` | `pipelines: idle hydration gap` | `larp-pipelines-1` les 3 premières minutes |

Écarté : `opt.rs` (invalide le cache à DXIL identique), le spin de `dlssfg.rs:2774` (backend NGX natif seulement, l'utilisateur est sous Streamline), `LARP_DEEP_BARRIERS` (risque de corruption, et la doc annonçait à tort `1` par défaut : corrigée).

## 8. Mesures hors jeu

### 8.1 `translate` avant / après

Commande : `7th.exe translate --jobs 8 --validate <game_dir>\shaders.rpf` (411 695 600 octets ; le dossier entier fait ~130 Go, ne pas le passer). Sorties complètes dans `C:\Game\7th\logs\translate-ab\*.txt` (UTF-16, écrites par PowerShell).

| | Avant (binaire du 26/12 08:43, 09:0x, 5 agents en parallèle, sans `LARP_HOST_MAX_WAVE`) | Après (build R&D 11:34, machine calme, `LARP_HOST_MAX_WAVE=32`, `--validate`) |
|---|---|---|
| Conteneurs | 26 503 (614 doublons) | 26 503 (614 doublons) |
| Programmes traduits | 26 084 / 26 084 (40 390 661 instructions IR) | 26 084 / 26 084 (40 390 332 instructions IR) |
| DXIL émis | 14 247 VS/PS, 2 682 CS, 8 765 MS | 25 694 programmes (14 247 VS/PS, 2 682 CS, 8 765 MS), 14 247 / 14 247 validés, 0 échec du validateur |
| Octets DXIL | non imprimé | 783 211 532 (VS/PS 369 632 407, CS 233 715 172, MS 179 863 953) |
| Durée murale | 523,7 s (mesurée au chronomètre, machine chargée) | 395,2 s (imprimée par `wall time`) |

La traduction n'a pas changé (aucun fichier de `crates/larp-shader/`) : mêmes conteneurs, mêmes programmes, mêmes catégories de refus (`195 resources: an address in an SGPR that is no root parameter`, etc.). Les 329 instructions IR d'écart viennent de `LARP_HOST_MAX_WAVE=32` (chemin wave32 imité hors jeu), pas du build. La durée murale n'est pas comparable d'une colonne à l'autre (charge de la machine) : la colonne « après » est la référence pour la suite.

### 8.2 Commutateurs shader (même binaire, `LARP_HOST_MAX_WAVE=32`, `--validate`, un commutateur à la fois)

| Commutateur | Octets DXIL | Écart / base | VS/PS | CS | MS | Durée murale | Validés |
|---|---|---|---|---|---|---|---|
| base (défauts) | 783 211 532 | | 369 632 407 | 233 715 172 | 179 863 953 | 395,2 s | 14 247 / 14 247, 0 échec |
| `LARP_E3_LOAD_VEC_WIDE=1` | 782 210 684 | -1 000 848 (-0,13 %) | -405 872 | -354 148 | -240 828 | 393,3 s | idem |
| `LARP_E3_UNIFORM_VIEWID=1` | 783 302 484 | +90 952 (+0,01 %) | +91 012 | -60 | 0 | 441,4 s (+11,7 %) | idem |
| `LARP_W32_CBV_REMAT=1` | 783 979 340 | +767 808 (+0,10 %) | +121 260 | +643 308 | +3 240 | 424,7 s (+7,4 %) | idem |
| `LARP_BLACKWELL_REG_OPT=auto` | 783 242 396 | +30 864 (+0,004 %) | +2 256 | +18 372 | +10 236 | 392,9 s | idem |

Lecture. Aucun commutateur ne fait perdre un programme ni une validation : les cinq sorties ne diffèrent que par l'ordre des lignes `RT-HOST` (traduction parallèle) et par l'exemple cité de chaque catégorie de refus ; les comptes de refus sont identiques. `LARP_E3_LOAD_VEC_WIDE=1` est le seul à réduire le DXIL, sur les trois étages à la fois (chargements vectoriels plus larges, donc moins d'instructions) : c'est le premier à essayer en jeu. `LARP_W32_CBV_REMAT=1` grossit surtout les shaders de calcul (+0,28 % sur CS) : la rematérialisation ajoute des instructions pour économiser des registres, l'effet ne se juge qu'en jeu (occupation) et il allonge la traduction de 7 %. `LARP_E3_UNIFORM_VIEWID=1` ne touche que les VS/PS, à la marge, pour 12 % de traduction en plus. `LARP_BLACKWELL_REG_OPT=auto` change très peu de choses ici : sa table vise des hachages mesurés sur GB202 et la 5070 Ti est un GB203 ; à essayer en dernier. Rappel : chaque commutateur change la clé de toutes les traductions, donc une retraduction complète (~6,5 min sur cette machine, à chaud, hors jeu) au premier lancement où il est posé, et une autre quand il est retiré.

## 9. Protocole de test en jeu

Un réglage à la fois, 10 minutes, même sauvegarde, même trajet (une boucle urbaine de jour avec vitrines et eau, puis la même de nuit), fenêtre au premier plan, FG fixe. Dans `lmb.toml` `[overrides]` (valeurs en chaînes) : `LARP_UNFOCUSED_FPS = "0"`. Archiver `logs\play.log.err` après chaque session dans `logs-archive\<date>-<réglage>\`. Analyse :

```powershell
python -I "C:\Game\Portage Dohko\tools\rd\rd_report.py" "C:\Game\7th\logs-archive\A\play.log.err" "C:\Game\7th\logs-archive\B\play.log.err" --start 3
```

Le script imprime par minute fps, p50, p95, p99, max, draws, préparation, occupation GPU, focus, plafond, FG, listes et barrières par image, `process_cores`, les champs VRAM choisis, puis les deltas B - A et un verdict p99.

Ordre conseillé :

1. Session 0 (référence) : défauts du build R&D, `LARP_UNFOCUSED_FPS="0"`. Lire `busy` (proche de 100 % = GPU limite ; bas = CPU) et `cap`.
2. Session 1 : `LARP_CARD_TIMES="1"` seule : coût de chaque poste (trace de réflexion, passes `rrraw *`, ombres, upscale, FG).
3. Réflexions : `LARP_RR_RAW_PEAK="zero"` contre défaut (scène eau au couchant) ; `LARP_RR_RAW_TRACE_SCALE="1.5"` (vitrine face à une avenue) ; `LARP_DLSS_RR_MASK="off"` (chrome et sol mouillé).
4. Ombres : `local_shadow_quality="high"` ; `directional_screen_space_shadow_quality="3"` ; `LARP_SHADOW_BIAS_SCALE="2.0"` puis `"0.5"` (soleil rasant) ; `rt_local_shadows="medium"` + `LARP_RT_LOCAL_SHADOWS_ABOVE_RETAIL="1"` de nuit.
5. Rendu : `rr_mode="quality"` ; `sharpening=0.2` ; `LARP_KEPT_MIPS_WIDE="0"` contre défaut (aller-retour entre deux quartiers, `mips_kept_mib`, `mips_misses`).
6. Performance selon la session 0 : si le CPU limite, `LARP_DEFER_LISTS="auto"`, `LARP_SENDPREP="1"`, `LARP_TTAS_SPIN_CAP="256"` ; si le GPU limite, baisser ce que la session 1 désigne, et tester les commutateurs shader de la section 8.2 (retraduction complète au premier lancement).

## 10. Différé et écarté

- **Récupérer les guides de verre refusés** (`gpu/rrraw/guides/surfaces.rs:1012`, 22 % + 9 % des captures) : copier couche, distance et propriétaires dans des textures de la couche au moment où le titre les lit (comme `snapshot_water_bias`). Gain potentiel fort (vitres stables), risque moyen (barrières, mémoire recyclée) : attendre les compteurs `rr_glass_dropped_layout` / `rr_layout_undefined` / `rr_layout_untracked` d'une vraie session pour choisir la cause à traiter.
- **Vecteurs de mouvement spéculaires** (`guides/specular_motion.rs` existe, `motion: None` en production, paramètre DLSSD à identifier) : risque élevé, gain incertain.
- **Agrandir les shadow maps dans la couche** : jumeau, viewports, pyramide min/max et indices de texels à suivre ; table de tailles du titre non trouvée : déconseillé.
- **Présentation 10 bits** : la source est déjà RGBA8 ; `LARP_HDR` est la voie 10 bits existante.
- **Deuxième rayon ou rebond** : modifie `crates/larp-shader/`, trace x2.
- **Séparer GI et réflexions dans `rt_ultra`** : inutile en mode raw, où `rt_ultra` n'agit déjà que sur la GI.

## 11. Tests

Verts après changements : `pipeline::host` (25), `pipeline::blobs` (39, dont le scoping des blobs), `resource` (nouveaux), `mips` (63), `sharpen` (13), `rrraw` (152, dont le snapshot d'eau), `rtultra` (21), `hydrate` (4), `perf_flags` (15), `translate` (4), `host::meter_tests` (12), `hostmem` (5, lot E2), `barriers::card_copy_barriers_*` (2), `texture::alias_refresh_tests` (7), `tools/rd` (10, unittest). Déjà rouges avant tout changement, non comptés : `gut_uma`, `hot_swap`, `hudless`, `pipeline::dual::abi_tests` (corpus absent).

### 11.1 Deux tests rouges sous le runtime Agility 1.620 : diagnostic et correctif

Deux tests GPU étaient rouges pendant les travaux : `rrraw::tests::rrraw_gpu_water_bias_uses_a_dedicated_snapshot` (fin du processus par un `__fastfail` 0xc0000409, muet) et les sept tests de `texture::alias_refresh_tests` (`map readback: 0x80070057`). Ni l'un ni l'autre n'est une régression des lots : les chemins touchés (`barriers::card_copy_barriers_before`, `capture::read_back`, les deux tests) ne sont modifiés par aucun lot, le code de la barrière est identique à celui du fork frère vodka-0.7.5, et les symptômes sont indépendants des nouvelles variables (`LARP_CARD_CLOCK=0`, `LARP_ASYNC_METER=0`, `LARP_KEPT_MIPS_WIDE=0`, `LARP_RR_RAW_PEAK=zero` ne changent rien). La cause est le runtime : le binaire de test, qui exporte `D3D12SDKVersion=620`, charge `target/debug/deps/D3D12/D3D12Core.dll` (Agility 1.620.2, le même que `C:\Game\7th\bin\D3D12`), et sans ce dossier aucun périphérique n'est créé (les tests GPU se sautent). Ce runtime valide deux choses que les tests violaient.

- **Snapshot d'eau** (`rrraw.rs`, `snapshot_water_bias`). Le `Close` de la liste échouait avec E_INVALIDARG, donc `host::fail` abandonnait le processus sans message (il n'écrit que par `tracing`, sans abonné dans les tests). Avec la couche de débogage 1.620.2 (`d3d12SDKLayers.dll` de la release 0.6.3, copiée dans `target/debug/deps/D3D12/`), `LARP_D3D12_DEBUG=1` nomme la faute : `Barrier: Invalid AccessBefore bits D3D12_BARRIER_ACCESS_UNORDERED_ACCESS|D3D12_BARRIER_ACCESS_COPY_DEST ... can only be used with resources created using D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS`. La barrière « avant copie » de `card_copy_barriers_before` (`barriers.rs`) suppose que la source a été écrite par des shaders ; le tampon source du test est créé sans le drapeau UAV. Correctif : `card_copy_barriers_before` et `card_copy_barriers_after` reçoivent, avec la source, si elle autorise l'accès désordonné ; sinon la barrière ne nomme que la copie (`SYNC_COPY`, `ACCESS_COPY_DEST`). Nouvelles entrées `card_copy_before_of`, `card_copy_after_of` et `allows_unordered_access(&ID3D12Resource)` (un `GetDesc`) ; `snapshot_water_bias` les emploie, les anciens appelants (`card_constants_at`, constantes en ombre) gardent le comportement d'avant. Le jeu en profite : une source sans UAV aurait fait abandonner le processus de la même façon. Test : `card_copy_barriers_of_a_source_without_unordered_access_name_only_the_copy`.
- **Tests texture** (`texture.rs`, helper `read_uniform_word`). La plage passée à `Map` allait jusqu'à `Offset + pitch * height` (1024 octets) alors que le tampon de lecture mesure `(height - 1) * pitch + width * 4` (784 octets), la taille que `GetCopyableFootprints` donne ; le runtime refuse une plage qui dépasse la ressource. Correctif du helper seul.
- `host::fail` écrit désormais aussi `host failure: ...` sur stderr sous `#[cfg(test)]`, pour qu'un tel abandon ne soit plus muet.

### 11.2 Suite complète `cargo test -p larp-gpu --lib` (binaire de test du 26/12, runtime Agility 1.620.2)

Résultat final : **2 457 réussis, 7 échoués, 123 ignorés** (21 s). Trois passes de la suite entière ont été nécessaires pour y arriver, chacune ayant révélé un défaut :

1. **Abandon du processus par un destructeur de thread-local.** La suite s'arrêtait après 0,3 s sur `dlss::sr_idle_tests::cross_list_guide_layout_sees_unsubmitted_list_a_non_undefined_layout_and_rejects_discarded` avec `cannot access a Thread Local Storage value during or after destruction` puis `fatal runtime error: thread local panicked on drop, aborting` (0xc0000409), test qui passe seul. Pile (`RUST_BACKTRACE=1`) : `allocators::Taken::drop` (le thread-local des allocateurs de commandes, `allocators.rs`) -> `let_go` -> `free` -> `allocator_recycle_on()` (un `OnceLock` lu pour la première fois) -> `tracing::info!` -> l'abonné `tracing` lit son propre thread-local, déjà détruit. Donc un défaut d'ordre : le premier thread de test à rendre ses allocateurs en finissant a lu le commutateur avant tout autre. Correctif : `allocators::warm_switches()` lit les quatre commutateurs (`LARP_ALLOCATOR_POOL_OPT`, `LARP_ALLOCATOR_TRIM`, `LARP_V2_ALLOC_RECYCLE`, `LARP_ALLOCATOR_AFFINE`) là où un thread prend son premier allocateur (`open_with`), jamais dans le drop. Test : `the_switches_are_read_where_an_allocator_is_taken_not_where_one_is_let_go`. Indépendant des nouvelles variables (`LARP_CARD_CLOCK=0` ne changeait rien) ; le jeu n'y est pas exposé (ses threads lisent les commutateurs bien avant de finir), mais la correction vaut aussi pour lui.
2. **`host::meter_tests::card_clock_leaves_submission_time_unknown_when_disabled`** : rouge dans la suite, vert seul. Il supposait qu'aucun thread n'avait jamais observé l'horloge de la carte (`CARD_CLOCK_WATCHED`), ce qui n'est plus vrai depuis que `LARP_CARD_CLOCK` est à 1 par défaut (lot E1) : les soumissions des autres tests l'observent. Correctif en deux parties : `card_clock_line` ne dit rien quand l'horloge est coupée, quoi que d'autres threads aient observé (ce que la variable promet), et le test compare l'observation avant/après plutôt que de la supposer nulle.
3. **Classement des 7 échecs restants.** Préexistants et déjà listés : `gut_uma::tests::a_promoted_range_copies_only_the_pages_written_since_its_last_copy`, `hot_swap::tests::controller_applies_dedups_delays_two_presents_and_writes_atomic_ack`, `hot_swap::tests::upscaler_scale_clears_rr_scale_and_drives_all_rr_scales`, `hudless::tests::the_pq_output_draws_the_colour_without_the_interface_for_the_copy_and_presents_it_with`, `pipeline::dual::abi_tests::rr_raw_siblings_match_the_stock_abi_for_every_keep_mask` (corpus absent). Préexistant et déterministe, non listé jusqu'ici : `rt::live_parts_tests::refused_blas_propagates_only_to_snapshot_dependent_tlas_by_job_index` (`rt.rs:10939`, « newer REFIT owner must survive », `None` au lieu de `Some(2)`) ; rouge seul, avec les nouvelles variables désactivées, et `rt.rs` n'est touché par aucun lot. Sensible à la charge, vert seul : `host::deferred_fill_prefetch_128_frame_readback_canary` (1 504 remplissages exécutés sur 2 048 sous la suite entière). D'une passe à l'autre, trois autres tests ont basculé une fois chacun puis sont repassés : `host::meter_tests::counters_taken_by_logged_lines_are_per_frame_since_the_last_line` (processus enfant mesurant les passes de hachage pendant que la suite charge la carte), `list::thin::tests::chunk_pool_recycles_buffers_lock_free_without_cross_thread_drops` (statistiques du pool partagé), `copyslab::tests::one_maker_deduplicates_and_avoids_self_deadlock`, `pipeline::blobs::driver_probe_tests::the_live_probe_counts_this_threads_user_time` (temps CPU du thread) : tous verts seuls, et tous dépendent du minutage, pas des variables (la suite entière avec `LARP_ASYNC_METER=0 LARP_CARD_CLOCK=0` donne le même tableau).

Autres crates : `cargo test -p larp-hle --lib rtultra` 21/21 ; `cargo test -p larp --bin 7th translate` 4/4 ; `tools/rd` 10/10.

## 12. Livraison

Build : `cargo build --release -p larp` du 26/12 11:34 (3 min 49 s, aucune source plus récente que le binaire), `target/release/7th.exe` 44 546 560 octets. Au moment de la copie, `7th-launcher.exe` tournait (et le seul `7th.exe` était la mesure `translate` de cette session) : le binaire est déposé en `C:\Game\7th\bin\7th.exe.next`, à côté du build de 11:32 (client en ligne) que la session parente venait d'installer. Le build R&D inclut ce client (ses sources datent de 11:15 à 11:24, le build a commencé après).

Bascule, lanceur fermé :

```powershell
Copy-Item 'C:\Game\7th\bin\7th.exe' 'C:\Game\7th\bin\7th.exe.prev-rd' -Force; Move-Item 'C:\Game\7th\bin\7th.exe.next' 'C:\Game\7th\bin\7th.exe' -Force
```

Puis remplacer la première ligne de `C:\Game\7th\bin\BUILD.txt` par `7th private build <date UTC> (engine: R&D lots A-E2, see docs/rd-moteur.md)`. Retour arrière : recopier `7th.exe.prev-rd` sur `7th.exe`. Le cache de shaders reste valide (aucun fichier de `crates/larp-shader/`, `shaders/` ni `shader_cache.rs` n'a changé) ; seuls les PSO d'ombre sont refaits si une échelle de biais est posée.
