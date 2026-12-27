# 7th 0.9.6

7th permet de faire tourner sur PC (Windows 11, 64 bits) un titre Xbox Series
que vous possédez déjà. Il apporte son propre launcher, un panneau de réglages
en jeu et un benchmark intégré, le tout en français.

7th est basé sur [Larp More Better 0.9.0](docs/upstream-README-0.9.0.md) et
publié sous la même licence GPL-3.0. Les auteurs d'origine sont cités dans
[CREDITS.md](CREDITS.md).

*7th is a fork of the Larp More Better 0.9.0 compatibility runtime for an Xbox
Series (GDK) title, with its own launcher, in-game panel and benchmark. The
interface is in French. GPL-3.0. No game files are included.*

> **Aucun fichier du jeu n'est fourni.** Vous indiquez vous-même le dossier du
> jeu que vous possédez légalement.

## Ce que 7th change

| Sujet | Changement | Ce que vous y gagnez |
|---|---|---|
| Premier lancement | Le launcher demande une seule fois le dossier du jeu, propose d'importer une sauvegarde, puis de préparer les shaders | Rien à régler à la main |
| Mémoire vidéo | Sur les cartes de moins de 19,5 Go, la mémoire gardée vide par le moteur est plafonnée et rendue après un délai | Moins de VRAM gaspillée pendant les longues sessions |
| Processeur | Les attentes du moteur (carte graphique, génération d'images, limiteur, manette) dorment au lieu de tourner à vide | Moins de travail inutile pour le processeur |
| Image | L'éclairage indirect abandonne plus vite une ombre périmée | La traînée sombre derrière les véhicules est corrigée |
| Benchmark | Un vol de caméra de 192 secondes sur dix zones, avec FPS, 1 % low, saccades, processeur, carte graphique et mémoire | Des réglages proposés selon les FPS que vous visez |
| Touches | Réglables en jeu (F10) et dans la page Touches du launcher, gardées après un redémarrage, avec une copie locale | Vos touches ne se perdent plus |
| Mises à jour | Le launcher signale chaque nouvelle version et ne l'installe qu'avec votre accord | Plus de zip à remplacer à la main |
| En jeu | Panneau F10 et compteur F9 refaits, écran de préparation des shaders | Tout se règle sans quitter la partie |
| Launcher | Presets, réglages expliqués en français, mods, logs et historique des réglages | Tout au même endroit |

### Ce qui est mesuré, et ce qui ne l'est pas

- **VRAM.** Sur une version antérieure du moteur d'origine (0.6.3), une session
  de 50 minutes sur une carte de 16 Go faisait passer la mémoire vidéo de 9,2 à
  12,2 Go, dont 1,6 Go de mémoire gardée vide. C'est cette part que 7th
  plafonne. La même session n'a pas encore été refaite avec la 0.9.6.
- **FPS.** Aucun gain n'est annoncé face à la 0.9.0 d'origine : elle n'a pas
  été mesurée avec le même benchmark.
- **Processeur.** Le changement porte sur les attentes. Son effet n'a pas été
  chiffré.

Le détail de chaque changement, avec l'option pour le désactiver, est dans
[docs/dohko-changes.md](docs/dohko-changes.md).

## Mode en ligne

Bientôt. Il est verrouillé dans cette version.

## Installation

1. Sur la page [Releases](https://github.com/Dohko-sw/7th/releases),
   téléchargez `7th-0.9.6-windows-x64.zip`.
2. Dézippez-le dans un dossier à lui, par exemple `C:\Jeux\7th`. Évitez
   `Program Files` : le launcher écrit à côté de lui.
3. Ouvrez `7th-launcher.exe`. Au premier lancement, il vous demande :
   - **le dossier du jeu**, celui qui contient son exécutable et
     `Bink2Scarlett.dll` ;
   - **une sauvegarde à importer**, si vous en avez une : le dossier `data` ou
     `saves` d'une ancienne installation, ou un `.zip` ;
   - **la préparation des shaders**, recommandée. Elle prend plusieurs minutes
     et évite de les attendre au premier lancement du jeu.
4. Jouez. Ces questions ne reviennent plus. Pour changer une réponse :
   Outils, puis « Refaire la configuration ».

Vos fichiers du jeu ne sont ni copiés ni modifiés, et la sauvegarde d'origine
reste à sa place.

Vous venez de la 0.9.5 ? Elle ne sait pas encore se mettre à jour seule.
Dézippez la 0.9.6 par-dessus : vos réglages et vos sauvegardes restent en
place. Les versions suivantes seront proposées dans le launcher.

Windows peut afficher « Windows a protégé votre ordinateur », car les
exécutables ne sont pas signés. Vérifiez d'abord que votre téléchargement est
intact : dans PowerShell, cette commande doit donner la même valeur que
`SHA256SUMS.txt`, publié avec la release.

```powershell
Get-FileHash .\7th-0.9.6-windows-x64.zip -Algorithm SHA256
```

**Prérequis :** Windows 11 64 bits et une carte compatible DirectX 12 Ultimate.
DLSS, Ray Reconstruction et la génération d'images NVIDIA demandent une carte
RTX.

## Vos données

À la fin d'un benchmark, le jeu vous demande si vous voulez l'envoyer à notre
serveur. Sans votre accord, il reste dans le dossier `benchmarks` de votre PC.
Rien d'autre n'est envoyé.

Un benchmark envoyé contient les mesures (FPS, processeur, carte graphique,
mémoire), les réglages utilisés, le modèle de vos composants, la version de
Windows et du pilote, et le nom de testeur si vous en avez saisi un. Il sert à
améliorer 7th. L'envoi passe en HTTP, sans chiffrement.

Au démarrage, le launcher demande à GitHub s'il existe une nouvelle version.

## Compiler depuis les sources

Toolchain Rust stable (édition 2024), Visual Studio Build Tools (MSVC) et le
Windows 10/11 SDK (pour `rc.exe`, qui pose l'icône).

```powershell
cargo build --release -p larp
```

donne `target\release\7th.exe`. Le launcher est un workspace à part :

```powershell
Set-Location launcher; cargo build --release -p seventh-launcher
```

donne `launcher\target\release\7th-launcher.exe`. Les bibliothèques tierces du
dossier `bin\` (Agility SDK, DLSS, Streamline, XeSS, FidelityFX, DirectStorage,
SDL3, runtime MSVC) viennent du paquet upstream et de leurs SDK respectifs,
avec leurs licences dans `bin\legal\` et `bin\streamline\`.

Tests utiles : `cargo test -p larp-bench`, `cargo test -p larp-ingame-ui`,
`cargo test -p larp-ui`, et dans `launcher\` : `cargo test -p seventh-launcher`.
Les tests GPU de `larp-gpu` demandent le runtime Agility à côté du binaire de
test (voir [docs/benchmark.md](docs/benchmark.md), section tests).

## Arborescence

| Dossier | Contenu |
|---|---|
| `apps/larp` | le binaire `7th.exe` (hosted layout) |
| `crates/larp-gpu`, `larp-hle`, `larp-core`, `larp-shader`, ... | le runtime |
| `crates/larp-bench` | parcours, statistiques, fichiers et vues du benchmark |
| `crates/larp-ingame-ui`, `crates/larp-ui` | l'interface en jeu et son rasteriseur |
| `launcher/` | le launcher (egui) et sa bibliothèque |
| `docs/` | conception, changements, variables, R&D |
| `tools/` | outils de mesure et de comparaison |

## Règles du dépôt

Voir [AGENTS.md](AGENTS.md) et [CONTRIBUTING.md](CONTRIBUTING.md) : pas de
binaires ni d'assets protégés dans le dépôt, pas de nom de titre commercial
dans les documents, test de régression pour chaque correctif, `LF` sur
`linux/*`.

## Licence

GPL-3.0-or-later, comme upstream : voir [LICENSE](LICENSE). Toute
redistribution d'un build doit s'accompagner du code source correspondant.
