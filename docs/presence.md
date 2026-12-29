# Presence: Discord and Medal

## Discord

`crates/seventh-presence` tells the Discord program of the same PC what the
player does. It runs on a thread of its own, looks at the player's state every
5 s and speaks only when it changed. The launcher uses it too
(`launcher/apps/seventh/src/presence.rs`) and says nothing while the game it
started runs: the game speaks for itself.

| Where the player is | First line | Second line |
|---|---|---|
| Launcher | Dans le launcher | Prépare les shaders, during a cache preparation |
| Story | Mode histoire, avec Lucia | see below |
| Joining the server | Mode en ligne | Connexion au serveur |
| Character menu | Mode en ligne | Choisit son personnage |
| In the world | En ligne, niveau 12 | 3 joueurs sur le serveur, en groupe de 2 |

In the story (`apps/larp/src/doing.rs`) the second line has two things at most,
what matters first: a mission, the police's stars, then on foot, swimming or in
which vehicle. Or one alone: the game starts, is paused, or does a benchmark.
The game is only read, every 2 s, from the script tick `spawn_spot` already has,
with five commands that change nothing and the engine's own mission flag. It is
paused when no script ran for 6 s. On another build than 1.0.2.1, or without
that tick, the story has its first line alone.

- The name shown is that of the application on Discord
  (<https://discord.com/developers/applications>). Its id is `APP` in
  `crates/seventh-presence/src/lib.rs`; it is public. While it is empty,
  nothing starts. Without a build, `LARP_DISCORD_APP`, or a file
  `discord-app.txt` with the id alone in it beside the launcher (or beside
  `7th.exe`), takes its place, for the launcher and the game.
- The picture is the logo in the public repository, by its address.
- No name of a character, a group or a server is ever told, and no secret is
  involved: the only thing sent goes through the pipe `discord-ipc-0` to `9`.
- The switch is "Présence Discord" in the launcher (`ui.discord_presence`),
  or `LARP_DISCORD=0`.
- Discord forgets the activity when the pipe closes, so also after a crash.
- In the log: `presence: shown on Discord`, or why it is off.

## Medal

Medal does not document how it recognises a game. What was seen on one PC, in
its own log: it recognised the engine while the program was named `larp.exe`
and never since it is `7th.exe`. So its list most likely goes by the program's
name, and only Medal can add one. `7th.exe` now carries a product name and
description ("7th").

Until Medal knows it, each player adds the game once: Medal, Settings,
Recorder Settings, Game Detection, "Add New Game", with the game running.
Medal's support says how to ask for a game to be added:
<https://support.medal.tv/support/solutions/articles/48001258055-how-to-request-or-add-games-to-medal-s-game-database>.
