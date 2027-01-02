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
- **The lock** (`lock`, `Home.unlocked`): who has the keys leaves the door open to everyone, or locks
  it, at the door, inside or on the card. Open, anyone goes in, into the instance of those who are
  there. Locked again, whoever is inside without keys and without a host is back at the door. A
  home is locked when the server starts.
- **The doors of the world** (`door.lock`, table `home_doors`): on the grounds of a home (its `Site`'s
  zone, or 2.5 m from its line), who has the keys, and in a base everyone of the group, locks and
  opens the doors the game's own buildings have. A door goes by the game's own id, the same for
  every player. Only those whose key was turned are written, 64 a home, for the owner of that
  moment: with another, or with the zone drawn elsewhere, they are the game's own again.
- **Guests** are in that instance as long as someone with the keys who is of their group is. When it
  ends (they go out, are cut, leave the group) the guests are back at the door, and a line of the
  chat says so.
- **The doorbell** (`ring`): in front of an owned door without its keys. Those inside who have them
  are told (`Push::Rings`) and `answer`; let in, one is a guest, of the group or not, as long as
  anyone with the keys is there. Nobody inside: said at once. No answer in 30 s, or gone from the
  door: over (`Push::RangOff`). Refused, one rings again after 15 s.
- **A base** (`HomeEdit.base`, table `bases`) is for a group to buy, from the phone: a player at its door
  can only look around. See "What a group has" in `online.md`.
- **Buying** is one change of the database: the price, then the owner, each with its condition in the
  change itself, so of two buyers one pays. By card from the bank account, with a line in its
  movements; in cash as a deposit at a cash machine: taken from what the server knows at once, and
  due from the game (`dues`). A cut in between loses nothing. As for deposits, the cash is what the
  game last said it has. 3 homes a character; a character deleted (once their storages are empty), theirs are for sale again. An
  administrator may still change a home that is owned. One may delete any home or base, lived in or
  not: who had it is put out, has back what was paid (or the days of rent that are left), and finds
  what was stored there in the next home; a group keeps its chest. The interior stays in the list.
- **Rights** are looked at in the core and again in the database at each request, so one taken with
  `unadmin` counts at once for homes (all but the drawing room, where nothing can be saved then). A name that is the login of one account and the character of
  another gives a right to neither. Each change is in the log and in `sanctions`.
- **Speed**: 45 pieces a second at most, which asking for one after the other never reaches (the
  server answers 40 times a second). 96 KiB takes 66 pieces, some 5 s at 50 ms there and back.
  Everything else about homes: 12 at once, then one a second.

## The storage

One content per home, whatever the number of its storage points, so moving or removing a point loses
nothing. In a group's base it is the group's chest. No limit for the player.

- **The point** is a tool of the editor ("Point de stockage"): a place on the floor of any storey, 20
  a home (`Plan.stashes`, `Storey.stashes`). The list is left out of a plan that has none, and a
  game from before shows a plan that has some, without them.
- **In the home** (`larp-online/src/homes/stash.rs`): a circle at each of the nearest points, and "Ouvrir
  le stockage" inside it alone, for who may. The "Coffre à outils" and the "Casier" of the furniture
  open the same, from beside them.
- **The screen** (`home/src/modes/Stash.vue`): on the player, and stored. What moves is moved whole by a
  double click or by pulling it across, or by the number chosen below. One exchange at a time: the page
  keeps the next ones waiting.
- **Routes** (`talk.rs`): `stash` (60 lines a page, until `more` is false), `stash.put`, `stash.take`.
  Everyone who looked in is told of each change (`Push::Stash`): how things are now, never by how much.
- **Rights**: the owner and who has a double of the keys; in a base, the group's `chest` and `take`. Not
  a visitor, nor someone let in.
- **The exchange** is that of the group's chest (`larp-online/src/chest.rs`): what the character owns is
  known to the server first, the server changes both lists in one transaction, then the body
  follows, and nothing is told in between. After a cut the server's list is taken, and what the body
  has more goes. What the game does not let go is not counted as owned.
- **Weapons** go with their rounds. One the character has already gives its rounds alone. Rounds on
  their own go to the weapon that takes them.
- **Nothing goes with a home**: one is not deleted while something is in it (the tables hold it), nor a
  character while a home of theirs has something.
- **In the world**: up to 4 points everyone with the keys shares (`Site.chests`), and one of its own for
  each flat (`Flat.chest`). `stash` then says which home or flat it is for (`StashGet.home`); the
  player is on foot within 5 m of the point, for each exchange too. The content is the same as inside.
- **Tables** `home_weapons`, `home_items`, `crew_items`, added; `crew_chest` is as it was. Against a game
  that lies: 20 000 weapons and as many kinds of things in one storage, a billion of a kind, 3 exchanges
  a second.
- **Names** (`seventh-proto/src/names.rs`): 119 weapons and 1 636 items, made by
  `tools/online/names.py`. Anything else is "Objet inconnu".

`tick::tests::stash::a_storage_over_a_server` plays an owner and someone with a double over a real
server.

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
| Floor zone | shelf | Drawn from corner to corner, a part of the floor in the pot's finish: anywhere, over walls and other zones (the last one shows) |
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
- **Which way a finish goes** (`Plan`'s `*_turn`, `Coat`): degrees to the left for who looks at it. R
  turns that of the pot in hand or of the wall, room, zone or ceiling cut selected; another finish
  keeps it.
- **Keys.** R turns by 15 degrees (stairs by 90, a finish by 45, 15 with Alt; Shift: back), PageUp and PageDown raise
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
- **An error of ours** in the editor costs neither the drawing nor the game: what was kept is taken up
  again (`Homes::guarded`, `Editor::mended`), ten times at most, then the player goes out. Should the
  whole online mode stop, every page gives the screen and the keys back (`stop` in `lib.rs`).
- **Closed rooms** are found by `edit/closed.rs`, for the editor alone.
- **Catalogue**: 1,634 objects of the game in 14 categories (`data/catalogue.txt`), made from their
  names by `tools/home_catalogue.py`, which also guesses their size until the game says it
  (`Editor::unknown`, `learn`). None was looked at in the game: some may be missing or badly named.

### Ready-made interiors

"Intérieurs tout faits" in the list of interiors (`shell.new` with the key of one) draws on an
interior that is there at once, furnished and lit (`seventh-house/src/ready/`): six homes, from a
modest one to a manor of three storeys, and four bases, three for a gang and a headquarters. It is
kept or changed like any other.

- **One can walk everywhere**: `ready/walk.rs` moves a body 90 cm wide through each floor. A piece
  that keeps it from a room, a seat, a bed, the stairs or the storage is left out, and the tests want
  none left out with the sizes the catalogue guesses, and at most one in eight with others.
- Its pieces are placed by the walls and by each other, for only the game knows how large a model is:
  the interior is laid out again as sizes come (`Editor::lay`), until all are known, for 20 s at most, or
  until something is changed. It cannot be saved before.
- What does not fit with its true size is left out; doors and passages stay free.
- Kitchens and bathrooms have our own units, toilets, showers and bathtubs ("Furniture of our own").
- It uses only the 32 finishes 0.9.8.2 had.

## In the game

- **Administrators** have "Tous les logements" in their panel (F6, see `docs/online.md` and below), and
  "Intérieurs": their interiors, and who is an administrator. `/interieurs` and `/admins` in the chat do the same. The maps of
  the activities have a line of their own there.
- **A door** has a circle on the ground and an icon on the map (free homes, one's own, a friend's).
  The key that uses things opens the home's card there; without the page (missing, or it stopped)
  an owner still goes in, and who has no keys rings. The owner's card gives doubles and takes them
  back.
- **Its lock**: the second key of the prompt (X, right on the pad), in front of the door or at the way
  out.
- **The doors of the world** (`homes/locks.rs`, `house/shapes/doors.rs`): each game looks at the loaded
  doors every 0.7 s near a home that has some, and sets those the server names, in the scripts' own
  layer of flags, so that what the game has under it comes back as it was. Locked is two flags: the
  lock, and no movement, for with the first alone one walks through. A door cannot be picked or
  broken open then. The two leaves of a door (hinges within 3 m) turn together. Where a building
  has no real door, only a wall painted as one, there is nothing to lock. Not seen in the game yet.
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

## The outside of a base or a home

A home may have a `Site` (`seventh_house::talk`): a zone of 3 to 40 corners, a garage point, the
place its vehicles come out at and up to 8 parking places (`spots`), all within 300 m of the door.
Each part is optional, for a group's base and for a player's home alike.

- **Where** (F6, Tous les logements, a home, "Déplacer / zone"). "Garage et parking" in a home's form
  leads there too.

- **Drawing it** (`homes/site.rs`, `seventh_house::edit::yard`): an administrator looks at the world
  from above (6 to 250 m). Their body is unseen, held still and follows under the camera, so that the
  streets there are loaded; at the end it goes back where it stood. Saving sends the door, the site
  and the sale together (`home.put`); a `site` left out leaves the one there was. A home that is
  there already may be saved from any step.
- **The parking places** (step `spots`): numbered, on a roof too (as the places of a map), each new one
  turned as the last. Two whose vehicles (2.2 by 5 m) would meet, or one on the way out, are drawn in
  red and not saved (`Yard::refused`); the server only checks how many and how far.
- **Putting a vehicle away** (`homes/garage.rs`, route `garage.in`): the driver, with nobody else
  aboard, within 10 m of the point, in no wreck, and in someone's name: one that is in nobody's is
  refused. The game deletes it once the server has written it.
- **Registering** (`car.register`): at the paint shop's circle, at the wheel, 2 000 $ in cash or by
  card puts the vehicle in the character's name, 40 at most. One the dealer sold is registered.
- **Whose they are**: a character's, or the group's when it was bought into its base. A home keeps
  those of whoever it opens to; a base also its members' own, which stay theirs: the others may
  drive them, not give them up. One taken out can be put in any other garage that may keep it. None is lost when a home is
  sold: it goes to another garage or place of the owner, else to their group's garage, else it stays listed in the dealer's app.
- **Which one**: a garage with one vehicle gives it at once, one with several asks.
- **Taking one out** (`garage.out`, then `garage.is` once the server knows the new entity): refused
  while something stands in the rectangle. A vehicle out that is destroyed, lost or left behind by a
  disconnection is in the garage again as it was put away. Its damage and doors are not kept.
- **Parking places** (`Site::spots`, 8 at most, for a home or a base). At the wheel on a free one, E
  leaves the vehicle there; beside it on foot, who has the keys takes it. The server keeps what
  stands on each place and tells every game (`stands`, `Push::Stands`); each game makes its own copy
  (`homes/stands.rs`), so it stays when its owner leaves. It is locked, held still and unharmed;
  should the lock not hold, getting in is stopped, and who sits in it is put out. An empty vehicle of
  the street on the place is removed, a player's is waited for.
- **The dealer** (`online/server/src/dealer.rs`, routes `car.*`): the catalogue is
  `seventh-house/src/vehicles.txt`. A purchase goes to a garage with room, chosen when there are
  several, never without one.
- Tables `home_sites`, `garage` and `car_places`. The names of the vehicles are in `seventh-house/src/vehicles.txt`.

## The flats of a building

A home or a base may be split in up to 16 flats (`Site.flats`, `talk::Flat`), each one person's.

- **What one has**, any of these: doors of the world among those of the grounds, a way in with an
  interior of ours behind it, a storage point in the world. So a building of the map whose interiors
  are there already makes several flats, and a base several ways into interiors besides the one
  everyone shares, which is the base's own door and is optional.
- **Drawing them** (step "Apparts" of the outside, `home/src/parts/Flats.vue`): one is added, then its
  three parts are placed for it alone (`Do::Of`). Its number is kept when others are taken away.
- **Who opens it**: the person it was given to, and the owner of the building or the group's chief.
  Not the other members, nor those with a double: they ring. The doors that are in no flat stay for
  all who have the keys, and for everyone who has a flat there (`Home::turns`, `flats::turns`).
- **Giving it** (`est.flat` by the owner, to anyone by name; `crew.flat` by a role with the right
  `base`, to a member): from the phone, "Immobilier" and "Groupe". Not while the storage has things
  of whoever gives it. Taken back, sold, deleted, or when a member leaves the group, what was stored
  there is put aside for its person, as for a home that is lost.
- **On the server** (`online/server/src/flats.rs`) each is a home of its own, of the building in
  `home_flats`; it cannot be bought, drawn or deleted by itself and does not count among the homes.
  A game is told of the flats only where it has something to do with them (`Home.flats`, `Home.of`).

## Buildings where anyone buys a flat

Unlike the flats above, which an owner gives, these are sold to everyone: the same flat to as many
players as want it, each having their own behind the same door.

- **The building** (`talk::Home.block`, `seventh_house::block::Block`) has up to 8 interiors, each
  with its price, and the garages that may go with them. It is nobody's and has no interior of its
  own (`NO_SHELL`). An administrator draws it from above like a base (F6, `parts/BlockSale.vue`):
  the entrance, the garage's point and the way out.
- **A flat of it** (`Home.unit`) is a home like any other for keys, storage, doorbell and resale: one
  by player and by building. `est.take` buys it with its garage, `est.bay` adds or changes the
  garage, `est.look` shows an interior before. Being a home, it is an instance of its own.
- **The garage is an interior too** (`Home.bay`, `block::BAYS`): simple for 3 vehicles, équipé for 1,
  de luxe for 2. They are part of the program (`ready/garages.rs`), under negative numbers
  (`shell_of`), so their places never move. The rooms of a hotel are ordinary ready-made interiors
  (`ready/hotel.rs`).
- **Driving in**: `garage.in` at the wheel puts the vehicle away and sends the player inside; the
  server says what stands there (`Push::Bay`) and which one they came in. Every game makes its own
  copies (`homes/bay.rs`), still and shared with nobody. The picture stays dark until they all stand.
- **Driving out**: at the wheel of a copy, accelerating darkens the picture, `garage.out` takes that
  one out, the server sends the player to the way out, and the vehicle is made around them as it is
  for any garage. If somebody is in the way it waits, then tries 6.5 and 13 m further. Nothing keeps
  the picture dark for more than 45 seconds, and a refusal gives it back.
- **On foot** one goes between the rooms and the garage (`garage.go`) without seeing the streets.
- **The card at the door** (`modes/Block.vue`): one's own flat, those one has the keys of, who is at
  home (`block.there`), or the phone on the building's page (`block.phone`).

Checks: `core/inside/tests/blocks.rs` on the server, `homes/tests/bay.rs` in the game, and both
together in `tick/tests/blocks.rs` (`a_building_over_a_server`, run as the storage's trial).

## Houses of the map, rent and the estate agent

- **A house of the map** is a home whose interior is `NO_SHELL` (0): nothing of ours is built, one
  walks in through its real doors. It needs a zone, and may be a base. Our own entrance is optional:
  without one it is offered at its doors with a key and on the phone. The server refuses to send
  anyone into it, and keeps a hidden interior of that number so that older games only see one they
  do not know.
- **Its doors** (`Site.doors`) are picked in the step "Portes à clé", where every loaded door of the
  world in the zone has a post. They are open while the home is free, locked as soon as it is
  somebody's, then as whoever has the keys leaves them (`bolt`). Homes with an interior of ours and
  bases may have some too.
- **Rent** (`home_terms`, `home_leases`): a price for a day, beside the sale or instead of it. It is
  paid ahead for 1, 3 or 7 real days, 30 at most. The tenant is `homes.owner` meanwhile, so keys,
  doors, garage, flats and storage are those of an owner. The server ends rents within 20 seconds of their
  hour, and says so on the phone 3 hours before and when it is over.
- **Leaving**: sold back for 70 % of what was paid (`home_paid`), or given back before its term for
  nothing. The storage is put aside (`aside_weapons`, `aside_items`) and is in the next home they
  have with an interior of ours; vehicles are where those of a lost home go.
- **The app** (`phone/src/apps/estate`, `online/server/src/estate.rs`): `est.home`, `est.buy`,
  `est.rent`, `est.leave`, `est.photo`, `est.visit`. A visit starts from anywhere on foot, and ends
  where it started.
- **Every interior of the map is open** online (`homes/locks.rs`): a door the game keeps locked is
  opened around the player unless a home holds it, except within 30 m of a bank or a jeweller's.
  They are the game's own again on leaving. An interior the game has no door or rooms for stays out
  of reach.

## All that is placed, for the administrators

F6, "Tous les logements" (`modes/Places.vue`, `parts/Place.vue`, `homes/manage.rs`): homes, houses of
the map, bases, buildings, the flats bought in them, the flats of a base, and the garages a building
sells, lived in or not. Words in `seventh_house::manage`, rules in `online/server/src/manage.rs`.

- **The list** (`homes.all`) comes in pages of 40 at most, each under the limit of an answer; the photos
  (`homes.photo`) are asked for the lines one sees, two at a time. Any change tells the games that have
  the list (`Push::Places`, once, until they ask again).
- **A card** sends only what was changed, in one `home.change`: all of it is written, or nothing.
  Name, price, rent and description take effect at once; who lives there keeps everything, and what
  they get back when they sell is still a part of what they paid.
- **Another interior** loses nothing: things, weapons and the fridge belong to the home and not to a
  storage point, so any point of the new interior opens all of it, and without a point it waits for
  one. The card says so before saving. Who lives there and is inside is put at the door at once, with
  a line that says why: they would otherwise walk in walls that are no longer the home's. Those who
  are only visiting it finish their visit. The owner, or the members of the base, are told.
  Refused during a raid.
- **A garage** is one of `block::BAYS`. One with fewer places than the vehicles kept in it is refused.
  The ones a building sells have a name and a description of their own (`BaySold`); who bought one
  keeps it. A home's own garage has no interior: its point and parking places are in "Déplacer / zone".
- **A flat** of a building has the name, the price and the photo of the building, and its card leads there.
- **A house of the map** becomes a home with an interior of ours, or the reverse, only in "Déplacer /
  zone": its entrance has to be placed.
- **"Entrer"** (`home.see`) opens an instance of its own, without the people who live there, where the
  storage does not open.
- **An older server** does not know these routes: the page says so and lists what every game is told.

Checks: `core/inside/tests/changes.rs` on the server, `homes/tests/manage.rs` in the game, and both
together in `tick/tests/manage.rs` (`an_interior_changed_around_its_owner_over_a_server`).

## The maps of the activities

"Activités" in the administrators' panel (F6) lists them (`seventh_house::heist::Arena`)
and opens the tool of the bases to draw one: the same camera, the same body unseen under it, the same
way back to where the administrator stood.

- **What is placed**: the zone and the starts of the first two teams (a place and a heading each), then
  what one wants of the rest: up to 10 more starts, 8 places of the money, 6 ways out, 5 points to hold.
  Which activities are played on the map follows from that, and the page says what each of the others
  lacks (`Arena::playable`). It then asks for the name, the money and the minutes of the heist.
- **The money is seen** where it is put, as it will lie there in a game (`Homes::money_drawn`).
- **One tool for both** (`edit/yard.rs`): what a step places is a `Kind`, with how many there may be,
  whether it turns and how it is drawn. The bases' are in `yard.rs`, the maps' in `edit/arena.rs`. Where
  there may be several, a press on the ground adds one, a press on one takes it, and Delete removes the
  one chosen, else the last.
- **On a roof**: the corners of a zone, and all a base has, go on the ground under a roof. The places of a
  map go where they are seen: on a roof or a terrace looked at from above, at the foot of a wall that is
  clicked. For a place under a roof the camera has to be brought down under it.
- **Client** (`homes/arena.rs`, with `homes/site.rs` for all the two share): routes `arenas`, `arena.put` and
  `arena.drop`, in the homes' lane, each answered with all the maps. Once one is kept the list is shown again.
- **Not seen in the game yet.**

### The tracks of the races

Drawn with the same tool (`edit/track.rs`): the list of the maps has a button to theirs. First the
start, with the 12 places of the grid behind it, then the gates, numbered, each turned the way one
comes from until it is turned by hand. A click on the line between two gates puts one there, a gate
is dragged, widened (6 to 60 m) and removed, and Ctrl Z takes back. A track comes back to its
start, or ends at its last gate. Then its name, the prize, and for a circuit the most laps one may
ask for. 2 to 60 gates, 15 m apart at least, 200 m to 40 km. Routes `tracks`, `track.put` and
`track.drop`, as the maps'.

## Furniture one uses

`seventh-house/src/act.rs` says, by an object's model alone, where one sits, lies or stands at it and
which of the game's scenarios are played there: a plan holds nothing more than before. A place is
given from the object's own point, as it looks when it is not turned (its front to the south), with
the heights and depths of the size the game gives, or of the catalogue's guess. 268 objects have at
least one. To make another usable: a line in `SORTS`.

In the game (`homes/act.rs`) the key of doors does what the prompt says ("S'asseoir", "Dormir"..),
then "Se lever"; X changes of position when there are several. The way out and a chest come first. A
place is offered on one's own storey, to who looks at it, with no wall between, and not when another
player is at it.

- **Why the body is held.** The game does not know where our seats are. The body is frozen, without
  collision, where the furniture says, and put back there if the animation moves it.
- **Where the seats are.** The size of an object does not say how thick its back is. So the object is
  felt (`seventh-house/src/act/seat.rs`, pure; the lines are cast by `homes/act.rs` with the game's
  synchronous line test): a grid of lines down on it, then for each seat lines from its front toward its
  back at 12, 28 and about 48 cm over the cushion, and two under it at 9 and 22 cm over the floor. That
  gives the cushion's height, the back's face at the hips and at the shoulders, the seat's front edge, and
  whether there is room for feet under it. Once per model until the game is left, 16 lines a frame, the
  nearest object first, within 12 m; who sits down before that has it done at once. Only what is met within
  the object's own box, by its own model, counts. Nothing met: again after 4 s, then once more, then the
  guess stays. Lines that meet it without showing a seat: the guess stays too, at the height found there.
- **The hips** go 20 cm before the back's face, and never more than 42 behind the front edge: on a
  deep sofa the feet must come before its base. Without a back: in the middle. A corner sofa gets places on
  its other side, turned to face into the room, when that side has a back of its own; without one, a place
  at its end. Of beds and loungers only the height is felt, and for beds where the head of it begins.
- **An object can tell its seat itself**: a `Spot` whose `room.known` is `Known::Stated` is never felt
  (`Room` says what is around the hips).
- **Onto the seat.** Once it sits or lies, it is moved until its hips are 10 cm over the seat (12 over
  a mattress), by where the game says the bone is, and turned by quarters if its legs go another way.
  What was found is kept for that animation until the game is left.
- **Out of the back.** With the hips in place, the chest, the neck and the head must be before the back's
  face, and the feet before what fills the room under the seat. If not, the body goes forward by what is
  missing, 35 cm at most, and 18 cm of seat stay before the hips. Checked for each animation, and while
  one sits: who leans back later on goes forward a centimetre at a time. What was found is kept by
  animation and by kind of seat (heights and depths to 4 cm).
- **When one does not start** (0.9 s). Where the body is, already seated or lying; then the same with
  the way into it; then for a seat one clip that is known to look right; then the body is given back
  and the player is told. The game's own way to a place was first up to 0.9.9.1 and never started
  on a held body: one stood in the chair for 1.5 s, then sat down while being moved. On the floor
  the way into it comes first.
- **How it ends.** Getting up plays the way out and goes back to where one stood. A death, a trip, a
  fall, a lost interior give the body back at once (`Acts::stop`).
- **What it does.** Sleep gives 2 % of the health back every 6 seconds. A shower wets, and takes blood
  and earth off after 3 seconds. The game has no animation of a shower: the closest one, putting on
  sun lotion, is played.
- **Ours** ("Furniture of our own") say exactly where their places are (`made/uses.rs`), and are
  never felt.
- **Seen by others.** The bones are sent as always. Who is at a place says they do not move, and their
  copy is held where they are for as long as they do (`RemotePeds::resting`): one who walks stays on
  its own floor, which is not where a seat is. A body lower than one who stands is taken for seated up
  to 95 cm from a place, as it may have been moved forward.

Each model felt writes one line, `online: home: seats of ..`: how many lines hit it, its heights from
front to back, its places. The first use of each animation at each model writes another, `online: act:
..`: the object, the animation and the way it was started; the seat (felt, guessed or told, its height,
its back behind the hips, its front edge and its base before them); then, 2 seconds later, the hips,
chest, neck, head, knees and feet as centimetres ahead of the seat's middle and over the seat, how far
the body was moved forward, and how often it had to be put back. To correct: `SEAT_UP_M`, `BED_UP_M`,
`FLESH_M` and `HEEL_M` in `homes/act.rs`, `BEFORE_BACK` and `THIGH` in `seventh-house/src/act.rs`, where
`own` has the guesses, which the editor shows. Not seen in the game yet: that the lines meet our
objects and by which model, and the bones of the chest, the neck and the knees.

In the editor a small figure marks such an object on the shelf, one line says what is done at it, and
the feet of who would use it are drawn before it while it is in hand or chosen: they need that room.

## Furniture of our own

The game's objects have no toilet, no bathtub, no kitchen unit and no potted plant. These are drawn
by code (`seventh-house/src/made/`): `mesh.rs` has the boxes, bevels, lathes, rods and leaves they are
made of, `paint.rs` the one picture they all wear, `kitchen.rs`, `bath.rs` and `plants.rs` the pieces,
about fifty. They are in the catalogue with the game's, with a size that is exactly known.

- **A model of ours** is the number `7B0C_A5A0_0000_00xx`, which no object of the game has. The
  numbers are kept in plans: never use one again for something else. A server of before keeps them
  as any other model; a game of before does not find them, and shows the home without them.
- **Drawn** with the walls: all those of a storey are one part (`Skin::Made`), so they cost one key of
  the 128 together. The largest ready-made interior needs 38 with its doors, 104 while one plan takes
  the place of another. The one held in the editor, and the door of a fridge that is open, are parts that
  move (`house/movers.rs`), there only as long as they move.
- **Kitchen units** are 60 cm deep and their worktop 90 high: side by side they make one line. What is
  small is put on them as on any table.
- **Pictures**: `homes/studio/` draws them without the game, on a thread.
- **Used** as the game's are: hands are washed and water is drunk at a sink, one sits on the toilet,
  dressed, looks in a mirror, takes a bath or a shower. A glass of water gives 5 % of the health back.

### The fridge

E at a fridge, ours or the game's, opens the page's `Fridge.vue`: what is in it and in the bag, the
order that is delivered at once, and the oven. E at a hob opens the same on its oven.

- **The food** (`food.rs`): the items of the game are the ones shops sell, so they go from a bag to
  the fridge and back. Those the game has none of (milk, salad, yoghurt, eggs, cheese, the dish made
  at home) have a number of ours, 1 to 6, and are only eaten there.
- **Whose**: what it holds belongs to the home (`home_fridge`, `online/server/src/fridge.rs`), not to
  the object: another interior keeps it, several fridges show the same. 60 pieces at most. It is
  emptied when the home is left.
- **Who**: whoever may use the storage puts in, orders and cooks, and takes if they may take there. A
  guest who was let in only eats. Who visits touches nothing.
- **Routes** `fridge`, `fridge.put`, `.take`, `.eat`, `.buy`, `.cook`; `Push::Fridge` to those inside who
  opened it. What goes between the bag and the fridge goes through `chest.rs` as a storage's does.
  The price is the server's, paid in cash or by card; what does not all fit is not sold.
- **Cooking**: 2 or 3 sorts of food make one dish after 5 seconds. They go only when it is done: who
  closes the screen loses nothing.
- **The door** of ours opens while the screen is there and shows food as it is inside, three of a sort
  at most. Each player sees their own open, not the others'. The game's fridges stay shut.
- **A server of before** answers "route inconnue": the player is told, and nothing stays open.

One line, `online: home: the fridge at ..`, says where its hinge is and how far it turns. **Not seen in
the game yet**: all of these, from the light on them to the animations.

## Doors inside

Whoever is in a home opens and closes the doors between its rooms with the key that uses things: « Ouvrir
la porte », « Fermer la porte », within 1.3 m, looked at, on one's own storey. The way out and the
storage come before; between a seat and a door, the better looked at of the two.

- **Which doors** (`shape/doors.rs` in `seventh-house`): those with a leaf (`Opening.swing`), whole,
  between two rooms. A frame alone, an arch and the way out stay as they are. A door goes by its
  place among all the openings of the plan, those of a storey after those under it: the server
  counts them the same way (`numbers`).
- **At first** they stand open as they are drawn, or closed: « Fermée au départ » in the editor's
  panel of a door (`Opening.shut`, left out of the plan when it is not so; a game from before shows
  such a door open). The editor itself always shows them open.
- **The leaves** (`house/hung.rs`) are not in the walls of a home one visits (`View.hung`). Each look
  and size is one model, drawn from its hinge, whichever way the doors swing; one handle serves all.
  A model takes a key like a part of the walls, held by an object nobody sees or bumps into, and the
  objects of the doors are made from it. The ready-made interiors need two keys each; 24 at most are
  taken, and never more than half of the keys with the walls: past that the doors of the rarest
  looks stand open in the walls as before, and are not offered.
- **The swing** takes 0.35 s, a quarter turn around the hinge. The leaf is not solid while it turns,
  and is solid again only once the player is out of its way: it goes through them, it never pushes
  nor shuts them in.
- **The same for all who are there** (`door.swing`, `core/inside/doors.rs`): the server holds the doors
  someone moved for each instance, until the last one leaves. It checks that the player is in there,
  not drawing, and that the plan has this door (read once for each version of an interior), 3 a
  second at most. It tells all of them at once (`Push::Door`), and whoever comes in (`Push::Doors`,
  just before `Push::Inside`). One's own door moves at once, and goes back if the server refuses.
- **Older ones**: a game that does not say it knows of doors (`Knows.doors`) is told nothing. With a
  server that says nothing of them the doors stand open in the walls, with no prompt.
- **If they fail** (a model that is not there 5 s after the walls), the walls are made again with the
  doors open in them, and after two such visits no more is tried until the game starts again.
  `LARP_HOME_DOORS=0` does it from the start. The log says `online: home: doors: ...` at each visit,
  and for the first door that moved where its hinge was asked and where the game has it.
- Not seen in the game yet. There is no sound: nothing here plays one of the game's by its name.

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

## Photos of the vehicles

What the dealer sells is photographed by the game too, two photos each, three quarters of the front
and of the back (`studio/cars.rs` the run, `studio/room.rs` the room, the camera, the lamps and the
developing). An administrator starts it from F6, "Photos des véhicules", a line that is there only
while a photo is missing here and on the server.

- **Where.** `talk::EDIT` puts them alone as for the editor, which does not open; the room is 60 m
  under, shown by `Scene` through `View::hall`. Escape, a lost connection or any failure ends it: the
  vehicle is taken away (`Cars::sweep` goes on until it is gone) and the player goes back to where
  they stood. Started again it goes on where it was.
- **The room** is one white surface turned around the vehicle: a flat floor, a curve of 5 m up into
  the wall, a ceiling, and a back that keeps the sun out. It is one size; the camera stands nearer or
  farther. The vehicle is made 1.8 s before it is shown, comes down on its wheels, is frozen, and put
  back at its computed height when it fell or leans. For its back only the camera and lamps move.
- **Developing.** The picture is divided by the light of the room, measured around the vehicle and
  carried on behind it: the backdrop comes out near white and even whatever the exposure. A soft
  shadow is drawn under the vehicle when the game shows none. 480 by 300, the vehicle on 86 % of the
  width or height. Black, empty and burnt pictures are treated as the furniture's.
- **Shared** like the furniture's (the same `album.rs` and `share.rs`, `Kind::Cars`), with keys of
  `vehicles::photo_key` and `vehicles::PHOTOS` as `made`; every player may read these. The phone asks
  `ui.photos` and gets `car.photo` for each, from `vehicle-pictures-<PHOTOS>` or from the server, and
  `car.none` with the vehicles the game's own list does not have. Once a player is in the world for
  15 s, all of them come little by little behind the rest, so the folder has them before the app is
  opened; those the page shows come first, 3 at once and up to 12 while the server follows. The
  server counts them apart (`PICTURE_RATE`, 160 pieces a second).
- **Nobody without clothes.** A woman who shows a piece has a top on, or plain underwear beneath a top;
  if neither goes on, there is no photo. Those taken before have a key that is no longer asked for
  (`goods::COVERED`).
- **Not seen in the game yet.** Lamps: `room::RINGS` and `KEYS`; a better way is a higher `PHOTOS`.

## The homes' page

`home/` is a page over the whole window, clear where the game shows. Built with
`python -I home/build.py <sky_phone checkout> <engine folder>/home` (that checkout for its
`node_modules` and font only). It never reaches the network; favourites and what was used last stay
in its browser's folder.

- **Messages**: `seventh-house/src/page.rs` in Rust and `home/src/messages.ts` in TypeScript, the
  same on both sides; `Mode` is what it can show.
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
- **One rail between stairs and a mezzanine** (`wells::void`, `stairs::Laid::guard`). Edges 8 cm apart
  or less: only the stairs' own. A strip up to 50 cm: only the mezzanine's, with a short one at each
  end of the strip. Overlapping: the well's side inside the hole has none on the level. A rail beside
  stairs is in their finish unless it was given one.
- **Zones of floor** (`Storey::zones`, 40 a home) are part of the floor's own faces, not a layer over
  it: `wells::cover` cuts the floor along them. The server reads and writes plans again, so one that
  does not know a word drops it.
- **Stairs are a ramp** for the body (`Solid::tilt`, about 35 degrees), through the middle of the
  steps and flush with the floors at both ends; the steps are only drawn.
- **Rails** are where someone could stand on the other side of an edge: none along a wall, nor where
  the stairs arrive.
- **From a storey** (`shape::build_on`, `View::storey`), it is in colour, those under it in four
  greys without ceilings, those over it are not there. `Shape::storeys` says which parts come and go.
- **Going to another** (`house/storeys.rs`): its walls and objects come down 60 cm and fade in over
  350 ms, or the reverse for the one that leaves; what stands is moved, nothing is made again. The
  objects under are dimmed, their lamps weak.

### A mezzanine in one action, and ladders

« Mezzanine » beside « Ajouter un étage » (and on the shelf) asks one thing, « Escalier » or
« Échelle », then `Do::Up` makes all of it in one step back (`edit/mezzanine.rs`). A storey without
stairs asks the same.

- **What it makes**: the storey above with the walls around; a hole over about half of the room (the
  one chosen, else the largest, of the last storey), on the side where one comes in; the way up. The
  hole stays chosen, its corners ready to be pulled. Lamps that hung there go up to the next ceiling.
- **Where the way up goes**: all forms, turns and places along the walls and the edge, then a coarse
  grid, each with a cost (free of walls, hides a window, takes floor from the mezzanine). What walls,
  furniture, doors (90 cm), storage and the entry take is out. The cheapest are then really tried:
  `edit/reach.rs` walks from the entry to the foot and from the top over most of the mezzanine, a
  body 90 cm wide, 64 cm when nothing else does; the plan must pass `check`, `stairs::fit` and
  `hollows::fit`. Stairs or a ladder that wait under no storey are used when they do.
- **Nothing fits**: one sentence, nothing changed, and the page puts the ladder forward.
- **A ladder is a `Stair` with `ladder: true`**, straight and 80 wide for who does not know the word:
  an older game shows stairs the same way up, 4.7 m long, that may go through a wall or furniture. An
  older server drops the word when it writes the plan, and the ladder becomes those stairs for good:
  the server goes first. It takes 70 by 90 cm of the floor (`plan::LADDER`).
- **Nobody walks up it.** `homes/ladder.rs`: at its foot or its top the key says « Monter » or
  « Descendre »; the body is held without collision, as on furniture, and taken along
  `ladder::Climb` in 1.2 to 1.8 s, through the hole. Dead, moved by something else, leaving, or an
  error: it is the game's at once; still on the ladder and alive, it is put at the nearer end. An
  invisible bar closes the rail where one steps off. There is no climbing animation: no clip of one is
  known to work.
- **The others see it**: still (no speed) with `F_CLIMB`, which older games follow in height too; a
  copy between two floors on a ladder is held like one on a seat (`Ladders::holds`).
- **In the log**, the first time each way: `online: home: ladder: up, left at .., .. m off it on the
  way at most; 700 ms later at ..`; `fell` at the end when the floor did not hold.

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
- FasterMP (GPL-3.0): own shapes, placed objects, lights, the table of the world's doors. Kerosene (MIT, ACDevkit): the names of
  the game's objects and vehicles.
