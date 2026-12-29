# Homes: drawing interiors, selling them, living in them

An administrator draws an interior in the game, as in a life simulation: a square to start from,
walls pulled by their arrows, doors, windows, finishes, furniture, lights. What they save is a
**shell**. A **home** is a shell behind a point of the world (in front of a door), with a name, a
price, a photo and a few words. Any player can look around a free home or buy it; both put them in
its interior, in an **instance** of their own.

## Pieces

| Piece | Where | What it does |
|---|---|---|
| Plan and messages | `crates/seventh-house` (`plan`, `talk`) | What an interior is, its limits, every route and push. No game, no network: the server and the game share it |
| Shape | `seventh-house` (`rooms`, `shape`) | From a plan to closed rooms, triangles and solid boxes |
| Drawing | `seventh-house` (`edit`) | The tools: what is under the pointer, what an arrow does, undo. No game either |
| Server | `online/server/src/homes.rs` | Shells, homes, owners, photos, administrators, instances |
| Scene | `crates/larp-online/src/house/scene.rs`, `live.rs`, `shapes/` | The interior in the game: our own shapes, objects, lights, the black around; walls that follow the pointer |
| Page | `home/` (web), `larp-phone`'s view | The editor's panels, the catalogue, a home's card |
| Client | `crates/larp-online/src/homes/` | Doors, calls (`calls.rs`), going in and out, the editor's camera and keys, the page (`page.rs`), what is drawn over the picture (`draw.rs`), the photos of the furniture (`studio.rs`) |

## Rules

- The protocol's version does not change: homes have two kinds of blob of their own, and the
  server sends none before a game's `hello`. A game without homes plays on beside the others.
- The server decides: who is an administrator, whether a home is free, what it costs, who may go
  in. It checks each plan (`Plan::read`) before it keeps it and the game checks it again.
- Everyone's interior is at the same place (`talk::VOID`), clear of the map. Who is in another
  instance is not sent: no position, no name, no chat bubble. Instance 0 is the world.
- Going in and out is the server's `Item::Spawn`, so the anti-cheat knows of it. The character's
  saved position is the door's while they are inside: a crash never leaves anyone in the void.
- Wherever the interior cannot be shown (another build of the game, a shape refused), nobody is
  sent in and the player is told why.

## Server

`homes.rs` is the database's part, `core/inside.rs` what the core knows: who is in which instance,
what a game may ask, what it is told. The tests (`core/inside/tests.rs`) play whole games beside each
other over a delayed line.

- **Tables** `shells`, `homes`, `home_photos`, `home_keys`: added with the others at the start, the database's
  version number unchanged. An older server ignores them and still deletes characters (the owner
  becomes nobody). 200 interiors and 200 homes at most. An id is never used twice.
- **Instances.** 0 is the world; a visit, a drawing and an owner coming home each open a new one.
  Players, vehicles, passers-by, their states and events are only sent inside one instance. The
  chat, the groups, the phone and the bank go on across all of them. What someone claimed stays in
  the instance it was claimed in: the car is still in front of the door for the others, and what was
  claimed inside goes when they go out.
- **In and out.** The push first, then the `Item::Spawn`, in the same lane. The anti-cheat waits for
  the game there as for any place the server sends to (told again after 20 s and 40 s with a Spawn
  alone, no push). A game that is still elsewhere after a minute, and anyone who was inside and is
  more than 100 m from the interiors (a fall, a death), is brought back to the door. A pose at the
  interiors from someone who was not let in is never taken, whatever the anti-cheat's mode.
- **Where one is saved**: the door while inside, or where the administrator was before drawing.
  `/aller` to someone inside goes to that place; `/ici` takes them out.
- **Going in** takes being within 8 m of the door, on foot, alive, and not inside already. Buying too,
  so a visitor goes out first.
- **Keys.** The owner gives a double to a character by name (`key.give`, 10 a home, in the world or
  not) and takes it back (`key.take`). Who has one goes in alone, stays without the owner and opens
  to who rings, but gives no doubles. Everyone with the keys who is inside shares one instance. A
  double taken back puts its bearer out. A game from before keys sees the home as a friend's.
- **Guests** are in that instance as long as someone with the keys who is of their group is. When it
  ends (they go out, are cut, leave the group) the guests are back at the door, and a line of the
  chat says so.
- **The doorbell** (`ring`): in front of an owned door without its keys. Those inside who have them
  are told (`Push::Rings`) and `answer`; let in, one is a guest, of the group or not, as long as
  anyone with the keys is there. Nobody inside: said at once. No answer in 30 s, or gone from the
  door: over (`Push::RangOff`). Refused, one rings again after 15 s.
- **Buying** is one change of the database: the price, then the owner, each with its condition in the
  change itself, so of two buyers one pays. By card from the bank account, with a line in its
  movements; in cash as a deposit at a cash machine: taken from what the server knows at once, and
  due from the game (`dues`). A cut in between loses nothing. As for deposits, the cash is what the
  game last said it has. 3 homes a character; a character deleted, theirs are for sale again. An
  administrator may still change a home that is owned, not delete it.
- **Rights** are looked at in the core and again in the database at each request, so one taken with
  `unadmin` counts at once for homes (all but the drawing room, where nothing can be saved then). A name that is the login of one account and the character of
  another gives a right to neither. Each change is in the log and in `sanctions`.
- **Speed**: 45 pieces a second at most, which asking for one after the other never reaches (the
  server answers 40 times a second). 96 KiB takes 66 pieces, some 5 s at 50 ms there and back.
  Everything else about homes: 12 at once, then one a second.

## Drawing an interior

`seventh-house/src/edit` holds all of it and is tested without the game; the order of the calls each
frame is at the top of `edit/mod.rs`. The plan changes, and `rev` goes up, when a drag or a slide is
let go: on the way there are `overlay()`, `in_hand()` and `draft()`, the whole house as it would be
(`None` when nothing would change; see "Walls that follow the pointer"). What cannot be kept is shown
in red with why, and is not kept: a plan of the editor's always passes `Plan::check()`, and its stairs
`edit/stairs.rs`' `fit`.

| Tool | Key | With the pointer |
|---|---|---|
| Choose | H | A click selects a wall's side, a room, an opening, an object, a light, stairs, the arrival. Dragged, it moves (a wall or a room once selected, by its arrows). An object has a ring to turn it and an arrow to raise it; each corner of the walls selected has a round handle |
| Wall | B | Click after click, each one a corner, until one comes on a wall or a corner there is, a click on the same place, Escape or a right click; or one wall, dragged. It falls on steps of 15 degrees and in line with what is there; Shift: straight only, Alt: free |
| Scissors | X | Cuts a wall in two where it is clicked, beside its openings |
| Stairs | shelf | Against a wall near by, in a room, clear of walls, furniture and other stairs; where there is a storey above they come up in one of its rooms |
| Room | N | Dragged from corner to corner; walls on others are one, crossings cut both. Shift: one wall |
| Sledgehammer | K | Takes away a wall, an opening, an object, a light. A wall that parted two rooms leaves one |
| Eyedropper | E | Takes up the same object, opening, light or finish |
| Doors, windows, passages | shelf | Slide along the wall under the pointer, beside its other openings, into its middle |
| Paint pot | P | A side of a wall, a floor, a ceiling; held, it paints on. "Toute la pièce", or Shift: all the walls of the room. It is taken up again with what it had |
| Rooms | shelf | Drawn, a room of that use with its look; a click gives the use to a room there is |
| Furniture | shelf | Its back goes to a wall near by; small things go on others. Held and drawn away, it turns to the pointer |
| Lights | shelf | A lamp of the catalogue brings its own, which goes with it |
| Arrival | shelf | A click, and the way one looks by dragging |

- **A wall seen is a wall painted.** Rooms behind cut a wall in pieces one does not see: the pot covers
  them from corner to corner (`change::seen`). A wall cut by hand is two.
- **Rooms** (`seventh-house/src/uses.rs`): `Room::is` says what one is for. It is left out of a plan
  when nothing was said, and one a program does not know is read as that: plans go both ways between
  versions. Names are made, not kept: "Chambre 2". A look is a finish for the walls, the floor and the
  ceiling at once.
- **Work light** (L, "Éclairage"): on, the editor's own; off, the plan's lamps alone, as its players
  see it.
- **Keys.** R turns by 15 degrees (stairs by 90, 15 with Alt; Shift: back), PageUp and PageDown raise
  by 10 cm (Alt: 1) what is held or chosen, else go to another storey, Delete,
  Ctrl+D copies, Ctrl+Z and Ctrl+Y (200 steps), G the grid (50, 25, 10 cm, none), Alt without it,
  Shift puts another one, Escape or a right click lets go, one thing at a time; Escape with nothing
  held asks to leave.
- **Camera.** The right or the middle button held turns it, and the left one where nothing would move;
  ZQSD, WASD or the arrows move it (Shift: faster), or Ctrl and the right button; the wheel goes to
  the pointer, T from above, C back over the middle, Home and End walls up, cut, down. Cut: `down()`
  says which walls hide the inside. The engine tells of the right and middle buttons apart from the
  keys (`OnlineMenuInput::buttons`).
- **Turning** is about the middle of an object's box, whatever its own point is. A new one turns its
  back to a wall until the player turns it; from then on, and once placed, walls and corners only
  move it, kept clear of them by the room it really takes. What hangs on a wall follows the wall's
  way, with the turn it was given from there.
- **Pulling a wall** stretches those joined to it; where another goes on in its line, a short wall is
  made between. Its openings and what stands against it follow, what is in the way is pushed, and it
  stops before a room or an opening would be lost. Half of a wall that was cut makes a step.
- **Corners** go anywhere with all the walls that share them (`edit/swing.rs`), under the same rules.
  Two walls in one line are made one by the tools, but not where the player cut them: that corner
  stays until it is picked and deleted. Walls closer than 20 degrees are refused.
- **Storeys.** The tools work on one at a time (`Editor::storey`); `plan()` and `draft()` are the whole
  house, `down()` and `in_hand()` (places in lists, heights) are of that storey. A new one needs stairs on
  the last, and starts with the walls around it, one room and a light; only the last can be taken
  away. Undo goes to the storey where the change was. The hole in a floor is that of the stairs below:
  no wall comes in it, and the stairs a storey is reached by cannot be deleted.
- **Closed rooms** are found by `edit/closed.rs`, for the editor alone.
- **Catalogue**: 1,634 objects of the game in 14 categories (`data/catalogue.txt`), made from their
  names by `tools/home_catalogue.py`, which also guesses their size until the game says it
  (`Editor::unknown`, `learn`). None was looked at in the game: some may be missing or badly named.

## In the game

- **Administrators** have a line "Logements" at the end of the F5 panel: their interiors, and who
  is an administrator. `/interieurs` and `/admins` in the chat do the same.
- **A door** has a circle on the ground and an icon on the map (free homes, one's own, a friend's).
  The key that uses things opens the home's card there; without the page (missing, or it stopped)
  an owner still goes in, and who has no keys rings. The owner's card gives doubles and takes them
  back.
- **Who rings** is shown above the prompt inside: O opens, N does not (`Desk::at_bell`).
- **Going in** (`Homes::inside`): the walls are built while the player still stands outside, then the
  player is put at the arrival, held still until the title knows the floor, and let go. Whatever
  fails asks the server to `leave`, and says why. A fall through the floor puts them back on it,
  three times at most.
- **Indoors** (`house/night.rs`, `shapes/indoors.rs`): only its lamps light an interior. What we
  make stops neither the sun nor the wind, and is no room to the game, so while the player is
  inside the game is given the answers of a room of its own without daylight: no direct light from
  the sun or the moon, and a wind of 0. The title keeps two winds, both from the weather: one for its
  physics, and one for what the graphics card moves (hair, clothes, leaves), with noise and gusts of
  its own. Both are 0 inside, whether the weather is held or changes meanwhile. Neither depends on
  where the player stands, so an interior under the map would have the same wind. The sky is
  clear, so no rain, and it is midnight, against the glow of the sky. All of it in their own game
  only, and put back on leaving; one place decides it each frame (`Machine::step`), for every way
  out. An editor adds even white lights over the storey it is on (`scene::even`), several in
  each place: one of the strongest left white plaster at 45 of 255. The new strength has not been seen
  in the game yet.
- **Drawing** holds the player's body, hidden, at the arrival, and films from the editor's camera.
  A lost connection keeps the drawing: once back, the client asks to draw again and goes on.
- **The game's own bounds.** It kills who is out of its map for 60 seconds, even one nothing can
  hurt, and the interiors are. `shapes/bounds.rs` tells it each frame inside that they are in it.
- **A photo** is what the player sees, 16:9, without anything of ours over it: the engine leaves the
  bare picture in the temporary folder and `jpeg.rs` makes it fit `talk::MOST_PHOTO`.
- **One `Scene`** for the whole program (`Homes::scene`), lent to `/maison`.
- `tick::tests::a_home_over_a_server` plays all of it over a real server.

## Photos of the furniture

An administrator sees a piece before putting it down: the game itself takes a photo of each object
of the catalogue, once (`homes/studio.rs`; `studio/set.rs` the place, the light and the cutting,
`studio/album.rs` the files, `studio/share.rs` what goes to the server and comes from it).

- **How.** The interior leaves the scene and a set takes its place, 60 m under it: up to 27 objects of
  about one size, each in a cell of the middle of the picture (clear of the game's map), turned by 30
  degrees and seen from 20 degrees above. Larger ones stand farther, so all fill their cell alike; the
  few largest are alone. The engine leaves one bare picture, a thread cuts it in photos of 160 by 160
  pixels, seen as by a camera that looks straight at each, and the next objects come meanwhile.
- **The set** is a closed, pale box of ours, shown by `Scene` through `View::studio`. Lights alone
  would leave a dark object on the black; a box is told from it, keeps the sky and the sun out, and
  gives the title's own exposure the same thing to look at each time. Each object has a white lamp
  above it to the left. Nothing else lights them: the box keeps out what the midnight inside leaves
  of the sky, and the editor's even lights and live walls are off for the set.
- **The light.** The wall is behind the objects and has several times less light: each photo is made
  brighter until its backdrop is one middle grey, but never so far that the object's brightest part
  goes past white. A photo mostly white in the picture itself is taken again with less light. One
  log line a picture says how bright all of it came.
- **As the scene does.** The objects are those of a plan: made, waited for and taken away by the code
  that shows interiors, so nothing stays when the player goes out, stops it or is cut. The drawing
  is untouched in the editor meanwhile and is shown again after. A lost connection does not stop it.
- **What does not come** is tried once more at the end, then remembered: the page no longer offers it.
  When most of what is tried does not come, nothing is remembered and it says so. An engine that
  leaves no picture ends it with one line that says why; so do three pictures in a row that show
  nothing, one alone being taken again.
- **Shared.** The first administrator who has a photo sends it to the server (table `pictures`, a
  JPEG of `talk::MOST_PICTURE` at most, for a key of the catalogue only); the editor of the others
  asks which there are, downloads those it has not, and offers to photograph only what nobody has.
  Routes `pictures` and `picture.get`, administrators only. A machine never takes the word of the
  server for what the game does not have (`.none` stays its own).
- **Files**: `home-pictures-<MADE>` in the online data's folder (`studio::keep_in`), `<key>.jpg` or
  an empty `<key>.none`, each written aside and then renamed. They are of the game: never in git. A
  better way of taking them is a higher `set::MADE`: all are taken again, and replace those of the
  server. Deleting the folder downloads them again.
- **Not seen in the game yet**: the light of `MADE` 2. That of 1 was, and burnt what was light.

## The homes' page

`home/` is a page over the whole window, clear where the game shows. Built with
`python -I home/build.py <sky_phone checkout> <engine folder>/home` (that checkout for its
`node_modules` and font only). It never reaches the network; favourites and what was used last stay
in its browser's folder.

- **Messages**: `seventh-house/src/page.rs` in Rust and `home/src/messages.ts` in TypeScript, the
  same on both sides, `editor`, `shells`, `home_edit`, `card` and `admins` being what it can show.
- **Showing it**: `larp_phone::Setup { place: Place::Full, .. }`, with a `profile` folder of its own.
  The page says which parts of the window are its own (`ui.areas`); `Phone::wants` says whose the
  pointer is, a drag staying whose it began, and `Phone::typing` whether a field has the keyboard.
  The phone stays over it: a window has one place for a page above and one below.

- **The shelf** asks for a photo when its card comes into view (`pictures`), and has the line drawing
  until then. The piece under the pointer, else the one in hand or chosen, is shown large beside it;
  its size is the catalogue's guess (`size` in the stock).
- **Taking the photos** is offered once by itself, when there is none, then by a small button as long
  as some are missing. While it runs the page only shows how far it is, and a button to stop.
- **Storeys**: a pill each on the right, from the top down; the last one can be removed, after a
  question. Adding one without stairs says so and hands the staircase tool.
- **First time**: a card with the four controls to know, dismissed for good.

## The method of the shapes

A model of ours is the game's own kind of model under a key of our own, filled with our
corners while the game loads it. This comes from FasterMP (GPL-3.0, `mods/sixm/src/own_models`,
`docs/modding/own-models.md`), where it was tested in the game. Every address is checked by the
bytes around it, and the whole thing stays off when one differs.

A key of ours is never given back: it is let go by the streamer, then takes another part at its
next load. So a session uses at most 128 keys, however often a plan changes: two plans stand at
once while one replaces the other, and up to 24 parts out of use wait unseen for a camera that
turns back. Seen from above (`View`), the walls are in parts of their own, so that one that goes
down or up touches neither the floors nor what one bumps into. The pictures of the finishes are
made once each and kept.

### Storeys and stairs

`shape::build` gives all the storeys, each at `Plan::base`; `shape/wells.rs` cuts the holes in a
floor and the ceiling under it, `shape/stairs.rs` draws what goes up through them.

- **What one bumps into** is always that of the whole home, and always on the black parts: it does
  not change with the storey an editor is on. Between two storeys the slab is boxes around the holes
  (a slanted hole by strips of 12.5 cm).
- **Stairs are a ramp** for the body (`Solid::tilt`, about 35 degrees), through the middle of the
  steps and flush with the floors at both ends; the steps are only drawn.
- **Rails** are where someone could stand on the other side of an edge: none along a wall, nor where
  the stairs arrive.
- **From a storey** (`shape::build_on`, `View::storey`), it is in colour, those under it in four
  greys without ceilings, those over it are not there. `Shape::storeys` says which parts come and go.
- **Going to another** (`house/storeys.rs`): its walls and objects come down 60 cm and fade in over
  350 ms, or the reverse for the one that leaves; what stands is moved, nothing is made again. The
  objects under are dimmed, their lamps weak.

`/maison` in the chat shows an interior to the player alone (`house/probe.rs`), `/maison autre`
changes it around them for one with a second storey, `/maison` brings them back. Every step is a log line that starts with
`online: home`.

## Walls that follow the pointer

While something of the walls is pulled, `Scene::live` is given the whole plan as it would be if let
go now, each frame (`house/live.rs`). The streamer takes half a second, so it is left out:

- **Models that wait.** Once an editor's view stands, each of its parts gets up to 5 more models,
  loaded as any other, unseen, with corners and faces to spare (`shapes::Room`: half as many again,
  heaped on one corner) in a box 12 m wider. The counts the title was told never change; what the
  corners are does. They go when nobody draws, and take only keys that two plans do not need.
- **Writing one** (`shapes/live.rs`) is done between the title's own lock and unlock of a buffer, as
  the title does it; our engine takes the bytes up to the card at the unlock and needed no change.
  Before each write the buffer's address, length and first bytes are looked at, and before the first
  one that its memory holds, byte for byte, what the title was handed at the load.
- **Never in sight.** That copy is in no order with what the card still draws, so a model is only
  written 4 frames after it was last seen. They take turns: with 5 there is a new picture each
  frame, with 3 every other one. All parts of a picture change in the same frame; those the draft
  does not change, the storeys below among them, stay the plan's own.
- **Drawing the draft** is a thread's, the newest one only. Letting go keeps the last picture until
  the plan really made stands whole; giving up shows the plan that stands in that same frame.
- **Otherwise** (`LARP_HOME_LIVE=0`, a check that fails, a draft too large for the models that wait,
  until larger ones are loaded) the drafts are made as plans are, one after the other, the newest
  each time, and the walls that move are drawn over the picture as solid faces (`homes/faces.rs`).
- **Not done**: one bumps into nothing new while pulling, and the light traced by rays may see the
  shape a model was loaded with until the plan is really made.

The log says which way is used, once: `online: home: live walls: on, corners written in place` or
`online: home: live walls: off, the walls are made again as they are pulled:` and why. Each drag ends
with a line that counts its pictures and says how long the slowest took.

## Free projects this leans on

- Pascal Editor (MIT, Pascal Group Inc.): how walls, openings and items hang together.
- threejs-sims-house-builder (MIT, Bassem Chagra): build mode, wall arrows, the catalogue bar.
- FasterMP (GPL-3.0): own shapes, placed objects, lights. Kerosene (MIT, ACDevkit): the names of
  the game's objects.
