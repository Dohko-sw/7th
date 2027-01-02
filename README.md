# 7th 0.9.9.9

7th permet de faire tourner sur PC (Windows 11, 64 bits) un titre Xbox Series
que vous possédez déjà. Il apporte son propre launcher, un panneau de réglages
en jeu, un benchmark intégré et un mode en ligne facultatif, le tout en français.

7th est basé sur [Larp More Better 0.9.0](docs/upstream-README-0.9.0.md) et
publié sous la même licence GPL-3.0. Le mode en ligne reprend aussi des parties de
VI:MP, de FasterMP et de ReVIvedMP (Based on ReVIvedMP, https://revive.mp). Les
auteurs d'origine sont cités dans [CREDITS.md](CREDITS.md).

*7th is a fork of the Larp More Better 0.9.0 compatibility runtime for an Xbox
Series (GDK) title, with its own launcher, in-game panel and benchmark. The
interface is in French. GPL-3.0. No game files are included.*

> **Aucun fichier du jeu n'est fourni.** Vous indiquez vous-même le dossier du
> jeu que vous possédez légalement.

## Ce que 7th change

| Sujet | Changement | Ce que vous y gagnez |
|---|---|---|
| Premier lancement | Le launcher demande une seule fois le dossier du jeu, propose d'importer une sauvegarde, puis de préparer les shaders | Rien à régler à la main |
| Nouveau moteur | Au premier lancement, le launcher le fabrique à partir de votre propre jeu, en 30 secondes environ | Le jeu tourne directement, sans passer par `7th.exe`. L'ancien moteur reste disponible |
| Mémoire vidéo | Sur les cartes de moins de 19,5 Go, la mémoire gardée vide par le moteur est plafonnée et rendue après un délai | Moins de VRAM gaspillée pendant les longues sessions |
| Processeur | Les attentes du moteur (carte graphique, génération d'images, limiteur, manette) dorment au lieu de tourner à vide | Moins de travail inutile pour le processeur |
| Images par seconde | Le moteur prépare les images sur ses propres threads dès le début de la partie | Départ direct dans le mode rapide. Le gain en FPS n'est pas chiffré séparément (voir plus bas) |
| Image | L'éclairage indirect abandonne plus vite une ombre périmée | La traînée sombre derrière les véhicules est corrigée |
| Benchmark | Un vol de caméra sur sept scènes, un peu plus de deux minutes avec les chargements, avec FPS, 1 % low, saccades, processeur, carte graphique et mémoire | Des réglages proposés selon les FPS que vous visez |
| Touches | Réglables en jeu (F10) et dans la page Touches du launcher, gardées après un redémarrage, avec une copie locale | Vos touches ne se perdent plus |
| Mises à jour | Le launcher signale chaque nouvelle version et ne l'installe qu'avec votre accord | Plus de zip à remplacer à la main |
| En jeu | Panneau F10 et compteur F9 refaits, écran de préparation des shaders | Tout se règle sans quitter la partie |
| Mode en ligne | Facultatif : un monde ouvert à plusieurs, avec personnages, niveaux, groupes, activités, boutiques, véhicules, logements et téléphone | Le launcher installe ses fichiers seulement si vous l'activez |
| DLSS 5 | L'option Neural Rendering du launcher cherche le fichier signé par NVIDIA dans vos jeux installés et le copie | Pas de fichier à chercher vous-même. Il n'est pas fourni : sans jeu qui l'utilise, l'option reste indisponible |
| Launcher | Presets, réglages expliqués en français, mods, logs et historique des réglages | Tout au même endroit |

### Le nouveau moteur

- **Rien à faire.** Au premier lancement, le launcher le fabrique sur votre PC à partir de votre copie
  du jeu. Ce programme n'est pas dans le téléchargement, et vos fichiers du jeu ne sont pas modifiés.
- **Les shaders se préparent à nouveau**, car ce moteur a son propre cache. Comptez environ 20 minutes
  la première fois.
- **Revenir à l'ancien moteur :** Réglages, Démarrage et labo, puis coupez « Nouveau moteur ». Le
  launcher y revient aussi tout seul si le nouveau moteur plante dès sa première partie, ou si votre
  version du jeu n'est pas la 1.0.2.1.
- **Il est récent.** Il n'a tourné que sur un seul PC (RTX 5070 Ti). La génération d'images, les mods et les
  cartes AMD et Intel n'ont pas été essayés avec lui. L'écume peut clignoter sur les petits plans d'eau.

### Ce qui est mesuré, et ce qui ne l'est pas

- **VRAM.** Sur une version antérieure du moteur d'origine (0.6.3), une session
  de 50 minutes sur une carte de 16 Go faisait passer la mémoire vidéo de 9,2 à
  12,2 Go, dont 1,6 Go de mémoire gardée vide. C'est cette part que 7th
  plafonne. La même session n'a pas encore été refaite depuis.
- **FPS.** Nous annoncions 38,7 images par seconde contre 36,3 pour la 0.9.9, soit
  6 % de plus. **C'était inexact.** Les 38,7 venaient d'un moteur compilé avec
  l'optimisation maximale, les 36,3 d'un moteur compilé normalement : l'écart mêle
  le nouveau code et la compilation. De plus, la 0.9.9 publiée n'avait pas cette
  optimisation. Elle y est depuis la 0.9.9.1, mais les fichiers publiés n'ont pas été
  mesurés. Aucun gain
  n'est annoncé face à la 0.9.0 d'origine.
- **Nouveau moteur.** Un seul passage de benchmark sur notre PC a donné 43,0 images par seconde contre 38,7
  avec l'ancien, sur une version d'essai. Les fichiers publiés n'ont pas été mesurés.
- **Processeur.** Le changement porte sur les attentes. Son effet n'a pas été
  chiffré.

Le détail de chaque changement, avec l'option pour le désactiver, est dans
[docs/dohko-changes.md](docs/dohko-changes.md).

## Mode en ligne

Le téléchargement de base contient **le mode histoire seul**. Pour jouer en
ligne :

1. Dans le launcher, ouvrez **En ligne**, puis cliquez sur **Activer**. Le
   launcher télécharge ses fichiers depuis cette page GitHub et vérifie leur
   somme SHA-256.
2. Créez un compte, puis cliquez sur **Rejoindre**. Le personnage se crée en
   jeu.

Vous y trouvez un monde ouvert sans les missions de l'histoire, jusqu'à cinq
personnages gardés sur le serveur, des niveaux, des groupes, des activités, des
boutiques, des véhicules à acheter, un compte en banque et un téléphone (**F2**). Le menu en ligne est sur **F5**. On y
voit marcher et conduire les autres joueurs, et on peut monter à plusieurs dans
un véhicule. Les joueurs proches partagent les mêmes passants ; `/pnj` dans le
chat coupe ce partage s'il pose problème.

**Nouveau dans la 0.9.9.9, en ligne :**

- **Braquages :** ce sont maintenant ceux du jeu. Vous cassez les vitrines et ouvrez les caisses et les
  coffres comme en mode histoire. Sans sac, vous ne pouvez rien casser ni prendre.
- **Sac à dos :** il s'enlève. Vous le rangez, plein ou vide, dans le coffre de votre véhicule ou dans le
  stockage de votre logement ou de votre base, ou vous le posez au sol. Seuls vous et votre groupe pouvez
  reprendre un sac posé au sol.
- **Stockages :** chaque objet a son image : sa photo dans le jeu, ou un dessin.
- **Livraisons :** c'est la seule façon de vendre le butin. Vous la lancez depuis le téléphone, même avec
  votre seul sac, et le trajet s'affiche. Après 30 secondes, les autres joueurs voient passer la livraison
  sur leur carte toutes les 15 secondes.
- **Jason et Lucia :** là où un administrateur les place, ils vendent toutes les drogues du jeu, en espèces
  seulement. Il faut un sac.
- **Carte :** en vert, ce qui est à vendre ou se braque ; en bleu, vos maisons et vos bases ;
  un Y rose pour Yasmani et ses hommes, qui vendent les sacs et les outils. La liste à droite de la carte
  mène à vos lieux et aux plus proches.
- **Heure et météo :** les administrateurs peuvent les changer et les figer pour tout le monde.

**Depuis la 0.9.9.8 :** avec la génération d'images NVIDIA, la 0.9.9.7 pouvait s'arrêter dès qu'un de
nos écrans s'affichait, souvent au chargement. C'est corrigé. En ligne, les avions et les hélicoptères de
la ville ne volent plus.

**Depuis la 0.9.9.7 :**

- **Courses et activités :** braquage, affrontement, contrôle, course au butin, dernier debout et le
  magot, de 2 à 12 joueurs, seul ou en équipes. Courses avec voiture prêtée, louée ou la vôtre.
- **Braquages :** avec un sac, vous videz les bijouteries et les banques. Yasmani vend les sacs et
  les outils.
- **Livraisons :** le butin se transporte en voiture ou en camion avec remorque. Les autres joueurs
  peuvent le voler en route.
- **Bases de groupe :** une tablette avec ses améliorations (stockage, membres, gardes, alarme) et des
  raids entre groupes. Un raid réussi prend 5 % du butin au plus, puis la base est protégée 24 heures.
- **Logements :** dans un même immeuble, chacun achète son appartement. Le garage s'ouvre en voiture et
  montre tous vos véhicules.
- **Vêtements :** chaque pièce s'enlève et se remet dans le menu **F5**.
- **Menus :** avec la génération d'images, le décor ne traverse plus nos panneaux.

Ces nouveautés en ligne ont été testées avec des joueurs simulés, pas encore à plusieurs dans le vrai jeu.
Les activités et les courses ont besoin d'un lieu préparé par un administrateur.

**Depuis la 0.9.9.6 :**

- **Stabilité :** des plantages connus du jeu sont évités, comme certains arrêts à l'écran titre ou après une
  longue session. Les sauvegardes ne devraient plus échouer quand la mémoire vidéo est pleine.
- **Fluidité :** le moteur gère mieux la mémoire de la carte graphique et attend moins souvent, et une explosion ou
  un incendie ne le ralentit plus pour le reste de la partie.
- **Petites configurations :** réglages et mémoire mieux adaptés aux cartes de 8 Go et aux Radeon RX 6000. Ces
  deux points n'ont pas encore été essayés sur de vraies cartes de ce type.
- **Launcher :** il signale le préréglage adapté à votre carte, dit ce qui peut faire planter le jeu sur
  votre PC et propose des réparations après un plantage.
- **Armureries en ligne :** les armes s'affichent complètes, avec toutes leurs pièces.

**Depuis la 0.9.9.5 :**

- **Boutiques :** l'article choisi s'affiche en 3D dans le vrai magasin, vu à travers un fond flou. Clic
  maintenu pour le tourner, molette pour zoomer. Armes, nourriture, boissons, vêtements, coiffures et
  tatouages. Les photos des articles arrivent au fur et à mesure que les administrateurs les prennent.
- **Logements :** un immeuble peut être partagé en appartements, chacun donné à un joueur, avec sa porte
  et son rangement. Une maison peut se vendre avec ses vraies portes, sans entrée ajoutée.
- **Administrateurs :** dix intérieurs meublés prêts à poser, suppression de n'importe quel logement,
  outils pour filmer (interface cachée, trajet de caméra, heure et météo).

**En mode histoire comme en ligne :**

- **Benchmark :** chaque scène se charge derrière un écran de chargement avant le vol de la caméra. Il
  dure un peu plus de deux minutes, et ses résultats ne se comparent pas à ceux des versions précédentes.
- **Image :** moins de points blancs et d'anneaux dans les reflets, brouillard moins pixelisé. Sur les
  cartes de 12 Go et plus, ombres et textures plus fines. Ces réglages n'ont été essayés que sur un seul PC.

**Depuis la 0.9.9.4 :** le nouveau moteur démarre aussi avec un mod qui touche au son, comme une radio
personnalisée. Avec la 0.9.9.3, il s'arrêtait et l'ancien prenait sa place.

**Depuis la 0.9.9.3 :**

- **Premier départ :** un nouveau personnage choisit son point de départ parmi sept lieux, sur une
  carte. Ensuite, il revient là où vous l'avez laissé.
- **Immobilier :** une appli du téléphone pour acheter, louer et visiter des logements, avec des portes
  qui se ferment à clé.
- **Intérieurs :** ceux de la ville sont ouverts, sauf là où il y a quelque chose à voler.
- **Jusqu'à 512 joueurs :** le serveur en accepte 512 au lieu de 32. Il montre à chacun les 64 plus proches,
  son groupe d'abord. Testé avec des joueurs simulés.
- **Couleurs :** la peinture d'un véhicule est visible chez les autres.
- **Éditeur d'intérieurs (administrateurs) :** plusieurs sols dans une même pièce, motifs qui tournent,
  une seule barrière entre l'escalier et la mezzanine.
- **Discord :** votre profil indique si vous êtes en mode histoire ou en ligne, avec le nombre de joueurs.

**Depuis la 0.9.9.2 :**

- **Police :** elle ne vient que pour un braquage et la poursuite qui suit.
- **Véhicules de valeur :** leur traceur GPS n'alerte plus la police.
- **Tirs des autres joueurs :** c'est l'arme qu'ils tiennent qui tire, pour un son entier.
- **Mouvements et combats :** un à-coup de connexion ne retarde plus les gestes pendant plusieurs
  secondes. Les roues des autres véhicules tournent jusqu'à 60 m.
- **S'asseoir et s'allonger :** l'animation commence tout de suite, au bon endroit.
- **Concession :** le catalogue s'affiche sans attendre, et les photos se chargent en avance.
- **Soleil et ombres :** ils avancent en continu, sans à-coups.

**Depuis la 0.9.9.1 :**

- **Plus de circulation :** aucune voiture ne roule toute seule. Les passants, les véhicules garés et
  les évènements de rue restent.
- **Moins de retard :** l'autre joueur part dès que son mouvement arrive, sans attendre l'animation
  de marche du jeu.
- **Même monde pour tous :** la météo, l'heure et les couleurs des véhicules sont les mêmes chez tous.
- **Joueurs sur la carte :** chacun est visible sur la carte et la mini-carte, à toute distance.
- **Pseudos :** au-dessus des têtes, le pseudo seul, affiché en même temps que votre santé.
- **Enregistrer un véhicule :** un atelier de peinture le met à votre nom pour 2 000 $. Seul un
  véhicule enregistré se range dans un garage ou sur une place de parking.
- **Braquage :** équipes au choix, de 1 contre 1 à 6 contre 6, égales ou non.
- **Armureries :** leur icône sur la carte est refaite.
- **Administrateurs :** argent, objets et véhicules à la demande, avec une recherche (F6).

**Depuis la 0.9.9 :**

- **Braquage en équipes :** depuis l'appli Activités du téléphone, deux équipes
  s'affrontent. L'une défend l'argent de sa base, l'autre le vole et s'échappe avec.
- **Concession :** 181 véhicules à acheter depuis le téléphone, en carte ou en liquide. Ils sont
  gardés dans votre garage ou sur votre place de parking.
- **Groupes :** sept rôles avec leurs permissions, sept paliers de réputation, un compte en banque
  commun et une base à acheter.
- **Banque :** nouvelle appli, avec cagnottes, placements et virements.
- **Logements et bases :** meubles utilisables (s'asseoir, dormir, se doucher), rangement sans limite,
  garage, portes à clé.
- **Personnage :** le choix et la création se font dans une pièce éclairée.
- **Véhicules :** plus de touches à enchaîner pour déverrouiller ou démarrer une voiture.
- **Points au sol :** plus petits, fixes et plus discrets. À la manette, la flèche gauche remplace E.

Les activités, bases, logements et places de parking apparaissent une fois créés par les
administrateurs du serveur. Un joueur les visite, les achète et les utilise.

**Depuis la 0.9.8.2 :**

- **Gestes des autres joueurs :** tous les os du corps sont transmis, doigts et
  visage compris. Les mains suivent le volant et l'arme.
- **Visée :** viser derrière soi ne fait plus passer un bras dans le corps.
- **Combats :** les tirs et les coups arrivent en même temps que le geste.
- **Logements :** le vent ne souffle plus à l'intérieur.

**Depuis la 0.9.8.1 :**

- **Une seule rue pour tous :** les passants ne sont plus en
  double. Un seul jeu les crée pour les joueurs proches, et les feux tricolores
  suivent la même horloge.
- **Passager :** le véhicule d'un autre joueur roule avec ses roues, son volant
  et ses freins, et ne subit plus d'accident que son conducteur n'a pas eu.
- **Carte :** elle s'ouvre directement utilisable.

**Depuis la 0.9.8 :**

- **Combats entre joueurs :** coups, tirs, chutes et mort se voient chez les
  deux. Les explosions et les véhicules ne blessent pas encore un autre joueur.
- **Mouvements :** les autres bougent comme sur leur écran, avec leur arme en
  main, et avec moins de retard.
- **Véhicules :** on monte à côté du conducteur sans lui prendre le volant.
  Portières, vitres, dégâts et phares sont les mêmes pour tous.
- **Affaires gardées :** armes, munitions et objets reviennent à la connexion.
- **Logements :** devant une porte en vente, vous pouvez visiter ou acheter.
  Vous pouvez ensuite donner un double des clés, et on peut sonner chez vous.
  Les intérieurs sont dessinés et placés par les administrateurs du serveur.

- **C'est une première version.** Tout n'est pas encore jouable, et le serveur
  peut s'arrêter pour une mise à jour.
- **Tout le monde doit avoir la dernière version.** Avec une ancienne, les
  nouveautés manquent, ou le serveur refuse la connexion.
- **Il faut la version 1.0.2.1 du jeu.**
- **Les mods sont coupés en ligne.** Un contrôle anti-triche surveille les
  parties.
- **Vos sauvegardes de l'histoire ne sont pas touchées.** Le mode en ligne a son
  propre dossier, `data-online`.
- **Pour revenir en arrière,** le bas de l'écran En ligne a un bouton
  **Désactiver**, qui retire ces fichiers.

## Installation

1. Sur la page [Releases](https://github.com/Dohko-sw/7th/releases),
   téléchargez `7th-0.9.9.9-windows-x64.zip`.
2. Dézippez-le dans un dossier à lui, par exemple `C:\Jeux\7th`. Évitez
   `Program Files` : le launcher écrit à côté de lui.
3. Ouvrez `7th-launcher.exe`. Au premier lancement, il vous demande :
   - **le dossier du jeu**, celui qui contient son exécutable et
     `Bink2Scarlett.dll` ;
   - **une sauvegarde à importer**, si vous en avez une : le dossier `data` ou
     `saves` d'une ancienne installation, ou un `.zip` ;
   - **la préparation des shaders**, recommandée. Elle peut prendre 20 minutes
     et évite de les attendre au premier lancement du jeu.
4. Jouez. La première fois, le launcher fabrique d'abord le nouveau moteur, en 30 secondes environ. Ces questions ne reviennent plus. Pour changer une réponse :
   Outils, puis « Refaire la configuration ».

Vos fichiers du jeu ne sont ni copiés ni modifiés, et la sauvegarde d'origine
reste à sa place.

Vous avez la 0.9.6 ou une version plus récente ? Le launcher vous propose la mise à jour. Depuis
la 0.9.5, dézippez la 0.9.9.9 par-dessus : vos réglages et vos sauvegardes restent en place.

Windows peut afficher « Windows a protégé votre ordinateur », car les
exécutables ne sont pas signés. Vérifiez d'abord que votre téléchargement est
intact : dans PowerShell, cette commande doit donner la même valeur que
`SHA256SUMS.txt`, publié avec la release.

```powershell
Get-FileHash .\7th-0.9.9.9-windows-x64.zip -Algorithm SHA256
```

**Prérequis :** Windows 11 64 bits et une carte compatible DirectX 12 Ultimate.
DLSS, Ray Reconstruction et la génération d'images NVIDIA demandent une carte
RTX.

## Vos données

À la fin d'un benchmark, le jeu vous demande si vous voulez l'envoyer à notre
serveur. Sans votre accord, il reste dans le dossier `benchmarks` de votre PC.
En mode histoire, rien d'autre n'est envoyé.

Un benchmark envoyé contient les mesures (FPS, processeur, carte graphique,
mémoire), les réglages utilisés, le modèle de vos composants, la version de
Windows et du pilote, et le nom de testeur si vous en avez saisi un. Il sert à
améliorer 7th. L'envoi passe en HTTP, sans chiffrement.

Le mode en ligne n'envoie rien tant que vous ne l'avez pas activé. Ensuite, le
serveur garde votre identifiant, votre mot de passe sous forme de hachage, vos
personnages, ce qu'ils possèdent et leurs logements, leur position, vos contacts, messages et
virements. Il voit votre adresse IP, comme tout serveur. Le compte passe par une
connexion chiffrée, le jeu lui-même (position, actions, messages) non :
choisissez un mot de passe que vous n'utilisez nulle part ailleurs. La photo de
votre personnage, prise par le jeu pour le launcher, reste sur votre PC.

Au démarrage, le launcher demande à GitHub s'il existe une nouvelle version.

## Compiler depuis les sources

Toolchain Rust stable (édition 2024), Visual Studio Build Tools (MSVC) et le
Windows 10/11 SDK (pour `rc.exe`, qui pose l'icône).

```powershell
cargo build --release -p larp
```

donne `target\release\7th.exe`, avec le client du mode en ligne. Celui du
téléchargement de base est compilé sans lui, avec
`--no-default-features --features cli,runtime-shader-compiler,bcpack`. Le launcher est un workspace à part :

```powershell
Set-Location launcher; cargo build --release -p seventh-launcher
```

donne `launcher\target\release\7th-launcher.exe`. L'adresse du serveur n'est pas
dans les sources : sans elle, l'écran En ligne le dit. La page du téléphone se
compile avec `phone/build.py`, celle des logements avec `home/build.py`. Les bibliothèques tierces du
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
| `crates/larp-online`, `crates/seventh-proto`, `crates/larp-phone`, `phone/` | le client du mode en ligne, son protocole et son téléphone |
| `crates/seventh-house`, `home/` | les logements : plans, éditeur et sa page |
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
