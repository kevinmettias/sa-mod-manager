# SA Mod Manager

Rust-based GTA San Andreas mod manager focused on automating installs into the existing mod ecosystem instead of replacing it.

The canonical checkout is `F:\repos\sa-mod-manager`; it no longer needs to live inside
the game folder. Game state stays in `<game>/.sa-mod-manager`. The default game root is
resolved as: `--install` → config/env `game_root` → last registered instance → a game
folder detected above the executable/working directory → working directory. Use
`config show` to see the effective root and its source.

Adapter packages (`package.toml` plus capability files such as `save-layout.toml`,
`progress.toml`, `story.toml` and `world-map.toml`) are loaded from the folders listed in
`package_roots` in `config.json` (or `SA_MOD_MANAGER_PACKAGE_ROOTS`, separated
by the platform path separator), then `%APPDATA%\sa-mod-manager\packages\`,
then `packages\` beside the executable. A build in the repository's `target\`
folder has none there: with no root configured it uses the repository's
`packages\`, so package data edits need no rebuild. Run `packages` to see the
roots searched, each package's source, and any lower-precedence package it
shadows.

## Game packages from someone else

A game package is a folder with a `package.toml`, or a zip of one. It can add a
game the manager does not know, or replace a package that came with it.

```powershell
cargo run -- packages validate <folder or zip>            # everything that is wrong with it, and each module it declares
cargo run -- packages install <folder or zip> --dry-run   # what installing it would change
cargo run -- packages install <folder or zip>             # into %APPDATA%\sa-mod-manager\packages\<id>
cargo run -- packages install <folder or zip> --replace   # the same for a newer version
cargo run -- packages remove <id>                         # the package that came with the manager takes over again, if there is one
```

A package that would not load is refused and changes nothing. A replaced or
removed package goes to `%APPDATA%\sa-mod-manager\package-trash\`; `packages
install` with that folder puts it back. Profiles, mods and saves stay when a
package is removed, and work again once it is back; until then its profiles are
not launched, and the message says why. `doctor`, `preflight`, `games` and the
window name every package that did not load, with the reason.

## Goals

- Keep Mod Loader, CLEO, ASI loaders, limit adjusters, and other essentials as the runtime layer.
- Analyze `.zip`, `.7z`, `.rar`, `.wrap`, and extracted folders before installing.
- Detect readmes, install roots, language choices, settings presets, optionals, and compatibility variants.
- Build explicit install plans that users can review and override.
- Support profiles, load order, per-mod toggles, all-mods-off mode, and vanilla restore.
- Track local telemetry such as installed files, conflicts, chosen options, install failures, and profile launch history.

## Current Commands

```powershell
cargo run -- ui
cargo run -- game
cargo run -- init
cargo run -- profile-new vanilla-plus
cargo run -- profiles
cargo run -- profile-diff save-july-2026 vanilla-feel   # membership, enabled state and load-order differences
cargo run -- profile-diff stress-fixture save-july-2026 --json
# The same comparison is in the window under Profile settings → Compare profiles.
cargo run -- scan
cargo run -- analyze "E:\Mods\GTa Sa\Improved_Streaming.zip"
cargo run -- analyze "E:\Mods\GTa Sa\Proper_Fixes.7z"
cargo run -- dry-install "E:\Mods\GTa Sa\Improved_Streaming.zip" --profile vanilla-plus --include "EN/Improved Streaming"
cargo run -- import "E:\Mods\GTa Sa\New\Gravity_Fix.7z"
```

## Save editor, completion and map

Three pages of the app read the game's newest save, or one you pick, and follow it while
you play. Every page is in the list at the left; `Ctrl+L` opens Completion and `Ctrl+M` the map. They work for GTA San Andreas, GTA IV, GTA V,
Saints Row 2 and Saints Row: The Third.

`Ctrl+K`, or the field in the middle of the top bar, searches everything at once: the pages and commands, the
categories and items of the checklist, its cities and districts, the mods, the profiles and the games. `Enter` opens the chosen
line: an item or a place on the map, a mod with its details. `Shift+Enter` shows an item or a place in the
checklist instead. An item is also found by what is said of it: where it is, what it needs and what it brings. Without a word typed, the search offers what you opened with it last.
The words can come in any order and without their apostrophes: `ganton tag` finds the tags in Ganton, and `fishers lagoon` finds
Fisher's Lagoon. The search fields of the checklist, the map and the save editor go by the same rule.

Rest the pointer on anything in the window, and a card says what it is, what it does, why it is useful and when you
would want it. The search finds these explanations as well, under "What things do". Once you know your way around, the
"?" in the top bar cuts the cards down to the name, the keys and how a thing stands.

- **Saves:** each save shows the piece of the map where it was made, how far it is, how long you had played and the
  district; a click on the picture opens the map with that save. The save editor opens on what most people look for, by name, and Ctrl+K finds each of them: money, health, skills, weapons and
  ammunition, friends, the clock. In GTA V each of the three characters has weapons and ammunition of his own,
  34 weapons to give or take away and 14 kinds of ammunition. In San Andreas it parks the vehicles that missions, schools
  and races bring, such as a Hydra at your airfield. It also shows what stands in your garages, and
  puts another vehicle or none into each place. "All fields" has every known field of the save.
  Missions, stores, upgrades and finds are marked on the checklist: the search of the editor says what there is under your words, and leads there.
  Presets such as "Full ammunition" change many fields
  at once, edits can be undone before they are written and taken back after it, and "Compare" says by name what differs in another save, and takes single values over from it.
  When the game saves while its save is open here, the editor goes on with the new save, keeps the changes that are staged, and says which values they replace now.
  "Bytes" shows the raw save with a colour for each field; a right click on the name of a field leads to
  its bytes, and a click on a byte to its field.
- **Your save is protected:** until you say otherwise, nothing you click changes a save. The first change of a save, in the
  editor, on the checklist or on the map, asks "Start changing this save?"; the chip "Protected" or "Changing" shows
  which it is and turns it back. Changes are only collected then. "Apply to save…" lists each one, old and new, with what
  stands against it, and only its button "Apply to save" writes:
  - A change that would break the save or the game is **not possible**: a value outside its limits, or a mission whose other
    records the editor does not know. Nothing is written while one is in the list.
  - A change the story is not ready for is **risky**: a school that a later call opens, or a mission undone that others
    depend on. It is written only after you tick it. A whole chain marked together is no risk; its last link alone is.
  - What is harmless but good to know is a **note**.

  A verified backup is kept first; an edit of a save inside a save set becomes a new revision, and the one before can be
  played again. The save is read again after the write, and put back by itself when it is not what was meant. While
  the game runs nothing is written. Closing the window, the editor or the game with changes that wait asks what to do with them.
- **Completion:** what is left for a true 100%, beside the game's own percentage, by category, by
   district, or from where you saved outwards, and what changed since the save before. `progress` also
   says how much each category adds to the game's own percentage and which step adds the most now.
   Where a list mixes categories, and in "Next up", each item tells what it adds, such as "+0.95%".
   Categories the story has not opened yet stand below the others in lower cards, the next to open first.
   Districts stand under their city or county, whose line says how much of it is done and what can be done
   there now; a click folds it away, and its button opens the map there. A city that the story has yet to open
   stands behind the others, and what many of its districts wait for is said once above them.
   "Close every district" folds all of them with a second click, and what is folded stays so the next time.
   "Region" is a table of what is done in each city and county, category by category, and of how much of
   the game's percentage is left there, which the cards of districts and people tell too; the box beside the
   search lists and counts one region alone, so you see when Los Santos has no tag left. A click on a
   figure lists what the filter asks for there. Tick an item
  to have it done, or not done, in the save itself. "What changed" lists what you have done since the save
  before, or since any other you pick, what is further along without being done, such as "Taxi driver 0 → 11", and what
  you can do now and could not then. "Your sessions" lists each time you played with what it brought, also on the
  Overview, and from the last hours you played follows roughly how long the rest of the game's 100% takes. The first
  card of the Overview tells that too, beside how much you played on each of the last 14 days and in all, over the picture and
  the name of the game that Steam's library shows. "Games" puts every supported game of this computer on a shelf by its
  cover, with how far you are in it, the mods that are on and when you played it; a click opens it, and the menu at the top
  lists the same games. Without a game the manager begins there. "Only what the game counts" hides what its own
  100% does not need, a chart shows how far you were in each save you had (from the save
  set, or from the save folder and its backups), and "Export…"
  writes the list to a page you can tick on your phone, a table or Markdown.
  In all four games "Skills to train" says which skill to train next, the best way at this point of
  the story, and about how long it takes to the maximum. In GTA IV these are Niko's friendships, and in The Lost and
  Damned how tough Terry and Clay are; The Ballad of Gay Tony has nothing to train.
  It also knows the story: "Can do now" leaves out what a later mission opens, "Ending" lists what a
  mission or a choice will take away and how many missions are left until then. The box beside the search
  puts the items together by category, district, distance and more; "By part of the story"
  shows the story as a road: each part with what it adds, and below it its missions in order, with who gives them, how
  far away they are, what each opens and what can no longer be done after it. Missions that are done, or that change
  nothing, are folded into one line. "All missions" on the card of the story leads there, to the mission you can play. That card shows the missions you can play next, with who gives them and
  at which hours, then what to do before it moves on, the most urgent first, and below that what can still be lost later. What is for sale says what it costs and how
  much you are short of it.
  "By who gives it" puts the missions of each person together. Where only some of the characters can do something, as in
  GTA V, each item says who, and one list leaves only what Michael, Franklin or Trevor can do.
  How far you are stands at the left; at the right every category
  is a card, those that the game's own 100% needs first, then the extra content, then what is complete. A menu beside the
  search puts the cards with the most to do now first, or the nearest to complete, or those that lie nearest to where you
  saved and says how far that is, or sorts them by name. A click on a card opens its items below it: first what you can
  do now, then what waits, under the
  mission it waits for. "Nearest first" in the head of an open list begins every list with what lies nearest to where you
  are in the running game, or to where you saved, and says how far it is. Behind the names, prices and
  percentages stand below each other, then when something opens, who gives it, who can do it and where it is; a price
  that you can pay now is brighter than the others. The map beside the list takes the room that the list does not need. What only has a
  number, as the pigeons, the tags or the levels of an activity, opens as a board: a small numbered tile for each, blue
  when you can do it now, hollow when it opens later and green when it is done, under its district and its city with how
  much of that is done, or behind the name of its series. A click on a number ticks it off where that can be marked, and
  shows it on the map where it cannot; it stays where it is. "By number" in the head of the list turns the board into a
  list of names. A list of several categories, as by district or by distance, marks each item with the sign of its
  own; "Show on the map" opens the map on the category, the district or the person that is listed. Each filter says how many items it would list. "Next up" names the nearest item of
  each kind that you can do now, and until when where the story takes it away; what needs more money or
  training than you have comes after that, and what the game's own 100% does not need stands last, both under
  words that say so. A click shows an item on the map,
  and "Plan a route" leads through what is left: all of it, your goals, or one kind such as the oysters. An open list has the
  same button, for what is listed there: a category, a district, what one person gives, or what a search found. A wide window has "Next up" and the skills in a column of
  their own at the right, cards wide enough for whole names, and "Progress over the saves" open.
  The star at the corner of a card, or "Goal" in the head of its open list, makes a category one of your goals. They
  stand first on the checklist until they are complete, in "Next up" and on the Overview, and "Show on the map"
  above them opens the map with nothing but their places. On the map they stand first in the list of categories and
  in "Next up" as well; the star over that list shows only them, and the one at a category makes it a goal.
- **Map:** the same items where they are in the world, with the place where you saved, read from
  your own game files. It opens with the land as large as the window has room for; "0" goes back to that.
  Click an item in the checklist to see it on the map; right-click it to find it in the save.
  A box before a name marks it in the save, or, where the save does not record it, for yourself: done, not done, and no
  mark in turn. What cannot be marked has no box; a mission shows the icon of the one who gives it, as on the map.
  Beside an open list stands a map of just what it lists, where the window is wide enough, and it stays in view while you
  scroll. Point at a name and its place gets a ring; point at a place and its name lights up. A click on it opens the map there.
  In a long list the places of the rows in sight have their icons and the rest are dots, and a list by distance takes its map along as you scroll.
  Several things of one kind at the same spot, like the cars that a garage wants, are one row there, which opens.
  The Overview has a picture of the map around the save, with the places of "Next up" on it by name; a click on
  one opens the map there. It shows the ground that you are on: a place far beyond the others comes into view when you point at its row. The checklist has the same picture under its cards where they leave room for it. While
  you search, and under "Ending" and "Missed", it shows where the listed items are. An item you point at lights up on it.
  With a route planned both show the way to the next stop instead, with its name and how far it is, and while a
  game runs whose map knows where you are, they go along with you. The bin beside "Open the map" ends the route.
  "Next up" beside the map names the nearest place of each kind, and how far away it is where the package
  knows that, out of what the filters and the shown categories leave; in a low window it is one line with the
  nearest of all. In a game with several people only those count who can do it, and "Near Trevor" tells when somebody
  other than the one you saved with is meant.
  The card of a mission says which missions it leads to, what else it opens and what it takes away. Where it brings
  vehicles in San Andreas, dots show where they wait, and a click on their number brings all of them into view.
  "Take me there" on the card of an item shows the way to it: from where you saved, or from where the open route
  is, which then goes there first. In a small window the card folds to its first lines, so that the way stays in view.
  "Plan a route" leads through what is still missing, stop by stop, and drops a stop once a save
  has it done; "Remove route" takes its lines off the map. The list "Stops" beside the map names them in
  their order, each with the length and the time of the way to it: a click goes on from there, the cross
  leaves a stop out, and what you hide on the map is passed by. The line gets fainter the later a stop comes.
  The pointer on a row, here or in "Markers", rings the place on the map, or shows at the edge where it is;
  on a stop it also brings out the way there, and the rest of the route steps back. The other way round, a
  place under the pointer on the map lights up its row in the list, and its card says which stop it is and how far.
  It starts where you saved. When the saves of a game do not say where that is, as in Saints Row: The Third, the map asks you to
  click where you stand.
  It goes by land over the roads of the game or by air in straight lines. By land there is the fastest way, which takes the highways, and the
  shortest, which has the fewest metres; the times come from a speed the package assumes for
  each kind of road. "Mixed" does whatever lies next to each other, "One kind at a time" finishes all
  stunt jumps before the first race. All of this is chosen in the bar of the planned route, which shows
  how long what is left takes in both orders; on a narrow map the sliders in the bar open it. A place that
  its card would cover moves aside. Marks that would lie over each other stand a little apart, until you are close enough for
  each to stand on its place. "Nearby" on a card has an icon for each kind of thing that can be done around there, with
  how many there are: point at one to see where the nearest is, click it to go on to it. The card of somebody with many missions
  lists what is left and folds what is done into one line. "Worth" on a card says what the item adds to the game's own percentage, where the
  package knows that, and with how many others. Right-click the map to set a pin of your own or to start a route there; a marker's
  card also takes a note. Its small buttons start a route there, change the note and fade or hide the place, and the last
  one has what is seldom asked for: the save editor, the position, and why something cannot be marked in the save. The button in the corner of the map folds the list away. Closer than the game's own
  picture goes, the map is redrawn along its edges, so roads and coasts stay smooth.
  "Satellite" in the corner, or `V`, shows the world of San Andreas, GTA IV, GTA V, Saints Row 2 or Saints Row: The Third Remastered itself from above instead: every house, road and
  tree of your own game files, down to about 10 cm a point, with shadows and water, and your markers, routes and areas
  where they were. The first time it is painted, which takes a little while and shows how far it is; after that it is there at
  once, until the game's files change. GTA V's world is read from the archives without their index, so its first painting takes several
  minutes (about twelve on a fast PC). It covers the whole map, the airport and the port included; the link from a model to the
  game's own texture for it is not read yet, so a few models wear the nearest texture of their district and some patches look brighter or plainer than in the game.
  `[` and `]` move the time of day by an hour (with Shift, by three) and `W` goes from clear to overcast and fog. "Save as a picture" under the button with the layers writes what you see, the drawn map, the
  world from above or the 3D view from where the camera stands, to a PNG or JPEG file in 4K, 8K or 16K.
  "Map on your phone" under the button with the layers opens a card with the address of this map in your home network and a
  QR code for the camera of the phone; while "Show the map on a phone" is on, the phone's or tablet's browser shows the
  map, where you are, what is left and the way there. Add it to the home screen from the browser's menu or share button
  and it opens as an app of its own with its icon; nothing can be changed from the phone.
  `sa-mod-manager phone --game <folder> [--profile <name>] [--save <file>]` runs the same phone page without the
  manager window on the PC: it prints the address and QR code in the console, follows the newest save of the profile
  (or the named save) as it changes, reads the player's place from a running San Andreas or Saints Row 2, and stops with
  Ctrl+C. GTA V stays save-only because its anti-cheat program is left alone. The Steam launch prompt has "Play with the
  map on your phone" and "Play without mods, map on your phone" choices that start it in a console and nothing else on
  the desktop; "Play without mods, with the map" opens the map beside an unmodded game (GTA V included).
  The button with the block, or `T`, shows the same world in three dimensions, with your markers and pins, the names, a planned
  route and the edges of picked districts in it, and the colours of gang territory, closed areas and unexplored parts on its
  streets and roofs. Drag to go somewhere, drag with the right button or with Shift held to turn and
  lean, scroll to come closer to what the pointer is on, and turn with `Q` and `E`; the needle turns north up again. A small
  map in the corner shows which way you look and how much of the ground you see. "Done in each district" shades the streets
  and houses themselves, "Land area" lays another game over the hills, and a click on a name picks that place, as on the map.
  `G` looks at a place from the street, low and toward the horizon; `Home` turns north up and Page Up and Page Down lean the view.
  "Look inside" on the card of a shop or a building to enter opens that place in the 3D view, low and close, cutting open what stands in front.
  "See the place in 3D", the block on the card of a marker and a line in the menu of an item on the checklist, goes close to
  where something is and around it once, and cuts open what stands in front of it. The map stays until there is something
  to see, and then leans over into the world, which
  is read from the game's files each time it is opened, what is near first. It needs a graphics card that knows packed
  textures, as those of the last fifteen years do.
  Close up, a small map in the
  corner shows which part of the whole you see, with where you saved, the planned route and what your filters
  still look for: click in it to go there, or drag the frame. `O`, or the switch under the layers, turns it off.
  "Land area", the button with the arrow or `A`, measures how much land the map has and each of its cities and counties, in
  square kilometres. It takes the place of the list, or lies over a map that has the whole width, which then moves beside it.
  Click some in the list or on the map to add them up, such as the three cities of San Andreas, and see
  how large the rest is beside them; "Take the others" turns the choice around. Water, bridges and piers do not count.
  "Other games" there lists the land of your other games with their cities. Click one, and its outline lies over the open
  map at the same scale while you move the map beneath it: Los Santos over Stilwater, or Liberty City over San Fierro.
  "Side by side" there picks any districts or islands of this map or of the other games and shows them next to each other at
  the same scale with their sizes in square kilometres: Algonquin beside Downtown Los Santos, or an island of Steelport.
  While San Andreas (version 1.0 US), GTA IV (1.2.0.59) or Saints Row 2 runs, the map shows where you are at that
  moment and which way you face, and "Next up" and the distances count from there. A route leads on from where you
  are: it gets shorter as you follow it, finds another way when you leave it, and goes on to the next stop once you
  were at one. Your save still says what is done, in every game but Saints Row 2. The button with the cross hairs,
  or `F`, lets the map go along with you until you look at something else. In the 3D view the camera goes behind you then and
  turns with you; the needle turns north up and back again. With a route over the roads a sign says where to turn next and how
  far it is until there, on the map and in the small window beside the game. For this the manager reads your place out of the running
  game several times a second while the map, the checklist or the small window is open; it never writes there. In
  Saints Row 2 it also counts along: a CD, a tag, a mission or a territory counts on the map, in the lists and for a
  planned route as soon as you have it, and "3 not saved yet" beside the save says what your newest save does not have.
  "Where you are while you play" under
  the layers turns it off. GTA V has none of this: it runs with an anti-cheat program, which such a look could upset.
  `Ctrl+B`, the button in the top bar, or "Small window" on the Overview while a game runs, turns the manager into
  a small window beside the game: how far your save is, the map around you, what lies nearest of each kind, and the
  story. Click a line and the map leads there along the streets, with how far it still is; click it again to let it
  go. "Plan a route" asks what it is to lead through: everything that can be done now, all of that in the region you are in,
  your goals, or one kind of thing. "Your route" lists the next stops, and its arrows go on
  to the next one or back. Completion lists them as well while a route is planned, and so does the Overview of a wide window. The small window stays above the
  game until you turn that off with the button beside the percentage. A game that has the whole screen for itself covers it
  nevertheless, so let the game run in a window or borderless, or put the small window on another screen. When a game
  minimizes as you come to the manager, a line over the map says so, with the setting of that game that keeps it on the
  screen (`run_in_window` in the package's `game.toml`). Its button, the one at the top right of the window and
  `Ctrl+G` lead back to the running game. The small window keeps the
  size you give it; `Ctrl+B` again brings back the whole window as it was.
  When you save in the game while the map is open, a card in its corner lists what that save finished, what it
  brought further along and what can be done since. The places are marked with a green tick, or a blue ring that
  is filled as far as you are, until you close the card. Several
  saves add up. "Show what changed" under the layers, or "Show on the map" at "What changed" on the checklist, shows
  the same since the save before.
  The clock beside the button of the list, or the S key, shows your sessions: what each time you played brought, and
  where. Each one is a bar as high as much was done; click or drag over them, or press Page Up and Page Down, to
  go from one to another. All other marks step back meanwhile, and what has no place, such as a skill, is listed too.
  "Show on the map" at "Your sessions" on the checklist opens the same.
  Missions carry the name of who gives them, and one list beside "Can do now" shows one person's alone.
  The other shows one city or region alone, and how much of it is done. In GTA V a third one leaves only what one
  of the characters can do, and the location button at the edge of the map asks to whom it goes and says where each
  of them is. The eye over the categories hides all of them, to show single ones, and brings them back.
  Where several items share a place, rest the pointer on their mark: they open in a ring around it, each with
  its name, to point at and click one by one. A click on the mark itself shows all of them on one card.
  What can be begun at several places, such as a taxi fare or an ambulance run, has its mark at the nearest one
  and smaller marks at the others: a click there takes that place instead. A jump shows where it lands. A character
  whose place the save does not know stands at their home.
  A click on the name of a city or a neighborhood draws its boundary, along the coast where it has one, and
  says how much of it is done; a second click, or `Esc`, takes it away. `Ctrl` with a click anywhere on the map
  adds the neighborhood under the pointer to those that are outlined, or takes it out, and `Ctrl+Shift` does so
  for the whole city. A neighborhood inside an outlined city has the stronger tint of the two. `B`, or the
  switch under the layers, draws the boundaries of all of them at once.
  The button beside the clock, or the D key, shades every neighborhood by how much is done there: dark where nothing
  is, bright where all is, with the count under its name. It counts what the list shows, so leaving one category
  there shows where the most of that is left. Rest the pointer on a neighborhood to read what is left there by
  kind, and click it to go there: the marks come back up close.
  An item's card says when, where and with what it can be done. "On the map" there fades the item or makes
  it invisible; the list "Hidden", which is there once something is, keeps all of those and brings them back.
  Three things can be laid over the map, each with its own switch under the button with the layers at the right edge. Gang
  territory has the color of the gang that holds it, a shade calmer than in the game, and a border where its
  ground ends; the number each gang has is at the foot of the map while any of it is in view (San Andreas,
  Saints Row 2 and the Remastered of Saints Row: The Third). Once all of it is yours only the outline stays, and
  the map keeps its own colors. Unexplored parts can be covered in blue: the
  squares of the map in San Andreas and GTA V, the neighborhoods in the Saints Row games.
  Closed areas are orange until the story opens them and red where they are guarded for good. They are drawn
  up to the coast; the water in front of it is closed as well where the game says so. Routes keep
  out of both; the warning sign above the stops takes what lies there into the route, and out of it again.
  What comes later in the story is paler, and what ends has a ring; "Can do now" hides the rest. The list of
  categories then says how many there are of each, and folds away the categories without any.
  When a search or a filter leaves a dozen places or fewer, each has a ring and its name, however far away the
  map is, and a search that finds nothing in sight takes the map to what it found.
  Markers that crowd each other are one bubble with the number of what is left there, and a click on it goes
  closer. Where all of it has to wait the bubble is wider spread, smaller and lets the map through until you
  point at it, so what can be done now is seen first. Its ring is green as far as it is done, then has the colors of
  the up to three categories with the most left, and is gray for all others. Point at a category in the
  list, and its places come out on the map while the rest steps back. What is done is a small green dot, soft from afar and with a tick close up.
  The marks are the icons of the game's own map, such as the one of the person who gives a mission. They are
  read from your installed game and redrawn sharp, and the checklist and the search show the same ones. Those of San
  Andreas have only 16 pixels a side, so the manager has its own drawings of them, unless a mod brings larger ones.
  "Icons of the game" under the layers at the right edge changes them for plain symbols. The layers also turn the
  bubbles and the names of the districts off, dim the picture, and explain the signs.
  The map of GTA V is drawn from the shapes that the game draws its own radar from, so roads and buildings
  are sharp at every zoom, and it can be looked at from three times as close as the maps made of pixels.

The checklist and the map of each game open the way you left them.

```powershell
cargo run -- progress --install <game>                    # the checklist of the newest save
cargo run -- progress --install <game> --counted          # only what the game's own 100% needs
cargo run -- progress --install <game> --story            # what comes next, what ends soon and what is missed
cargo run -- progress --install <game> --now              # only what can be done at this point of the story
cargo run -- progress --games                             # where you are in every installed game, the last played first
cargo run -- progress --install <game> --skills           # what to train, the best way now, and how long it takes
cargo run -- progress --install <game> --history          # how it grew over the saves of the set, or the backups
cargo run -- progress --install <game> --export list.html # a page with boxes to tick, or .csv or .md
cargo run -- map --install <game> --open                  # the map in the app
cargo run -- map --install <game> --route                 # a way through what is missing, from where you saved
cargo run -- map --install <game> --route --by air        # in straight lines; also by fastest or shortest over the roads
cargo run -- map --install <game> --route --order by-kind # all of one category before the next, and how much longer that is
cargo run -- map --install <game> --now --region Harbour  # what can be done now in one city, region or district of the map
cargo run -- map --install <game> --regions               # how much of each category is done in each city or region
cargo run -- map --install <game> --places --search duality # what is no item of the checklist: shops, things to do, doors, pickups
cargo run -- map --install <game> --picture map.png       # the game's map as a picture in 8K, drawn sharp; --side 4k, 16k or a number
cargo run -- map --install <game> --picture world.jpg --satellite # the world of the game seen from above, in the same sizes
cargo run -- phone --game <game> [--profile <name>] [--save <file>] # the phone map alone, in the console, no manager window
cargo run -- phone --game <game> --local                          # the same, answered only on this PC
cargo run -- saves layout <save> --game <game>            # every field, with the item it belongs to
cargo run -- saves values --game <game>                   # money, skills, weapons and more by name, with their addresses
cargo run -- saves diff <save> <other-save>              # what differs between two saves, by name; --all lists every field
cargo run -- saves patch <save> --set player.cash=5000 --output <new-save>
cargo run -- saves preset --list <save>                   # edits with a name, such as "Full ammunition"
cargo run -- saves patch <save> --preset ammunition       # one of them, written after a backup
cargo run -- saves mark --done tags:tag-004 --game <game> # an item done in the save you play next
cargo run -- saves mark --done schools:boat-school --dry-run   # what would change and what stands against it; writes nothing
cargo run -- saves mark --done schools:boat-school --accept-risk schools:boat-school   # a risky change, agreed to by its name
cargo run -- saves undo --game <game>                     # take the last edit of that save back
cargo run -- saves raw <save> --html <page.html>          # the bytes, coloured by field
```

[`docs/plans/save-progress-map.md`](docs/plans/save-progress-map.md) says what each game
offers and how a game's package describes its saves, checklist and map.

## Bytes and the running game

What a hex editor and a memory tool do, on the **Bytes** and **Memory** pages of the window and as two commands.
They know what the packages know: the names of the places in a save, and the values of a running game. The file
from before every change is kept.

```powershell
cargo run -- hex show <file> --at 0x100                   # bytes; also find, set, replace, compare, patch, strings, digest, code
cargo run -- hex set <file> i32:5000 --at 0x100 --dry-run # what would change
cargo run -- hex undo <file>                              # take the last edit back
cargo run -- hex open <save> --at 0x100 --fields          # in ImHex, 010 Editor or HxD, with the names of the places
cargo run -- memory table --game <game>                   # the values that are known, while the game runs
cargo run -- memory set money 50000                       # change one; `memory hold health=100` keeps one as it is
cargo run -- memory scan 100 --type i32                   # find one that is not known, then `memory next 95`
cargo run -- memory import <table.CT>                     # take a table of Cheat Engine over; `memory open` hands one to it
```

The memory of a game is left alone when the profile is for playing online or an anti-cheat program runs.
[`docs/bytes-and-memory.md`](docs/bytes-and-memory.md) has every command and the whole of these rules.

## What Steam knows

The manager reads what the Steam client keeps on this computer about a game, and keeps a record of its own of how
it changes. Steam's files are only read, never written, and Steam need not run.

In the window this is the page **Steam**, under Play: how long and when you played, month by month; every achievement
with when you unlocked it, or how far the open save is with it and a way to what is missing in the checklist or on
the map; the last times at the game, with the profile; what is installed; and the pages about the game on Steam, SteamDB and
Steam Hunters. The page is read again while it is open and while the game runs, and the bar at the bottom
says when an achievement was unlocked.

```powershell
cargo run -- steam game                          # the selected game: build, size, playtime, achievements, cloud, ...
cargo run -- steam game 12210 --json             # another one, by the number of its app or a piece of its name
cargo run -- steam achievements                  # when each was unlocked, and how far the save is with the others
cargo run -- steam achievements --missing --hidden   # with the hidden ones, which are only counted otherwise
cargo run -- steam history                       # when it was played, how long, with which profile, what came of it
cargo run -- steam open                          # the pages about it: Steam, SteamDB, Steam Hunters
cargo run -- steam open steamhunters             # open one in the browser; --print shows the address instead
cargo run -- steam game --online                 # also ask Steam: players now, news, price, percentages of players
```

- **Achievements** are held against the save: a locked one says "12 of 50 stunt jumps" and what is left. Which
  items an achievement asks for is data of the game's package (`achievements.toml`); what no save can tell says why.
- **The history** starts with the first look. Steam tells totals only, so each look notes what is new: playtime,
  achievements with their times, builds, the counts Steam keeps. The manager looks when one of these commands or the
  window's page about Steam runs, and when a start from Steam or the manager ends; nothing runs in the background. The times at the
  game come from Steam's own log of processes, which can go back years, and from the launches of the manager, which
  also know the profile and the mods. The record is in `%APPDATA%\sa-mod-manager\steam`.
- **Time with only the manager open** counts as play for Steam, because Steam started the manager for the game. The
  history tells it apart and leaves it out of the days and the times at the game; the total stays that of Steam.
- **Online** is only what `--online` asks. The question holds the number of the app and nothing about you: no
  account, no key. The answers are kept with their dates and shown again without asking.
- **SteamDB and Steam Hunters** are opened in the browser and never read by the program: SteamDB forbids programs to
  read its pages, and Steam Hunters turns them away. The links name the game, not you.

## Diagnostics, saves, adoption, and activation

The current development branch adds SA-specific capabilities on top of the existing install model:

`doctor` and the Health page look at the game as it is while the active profile is played: a file
that its mods bring counts as there. They also read which libraries each plugin needs, and name a
plugin that Windows will skip because one is missing. Where a mod in the library has that file, the
Health page installs it after a question, and takes it out again.

```powershell
# Read-only health report (logs, CLEO, bootstrap, ModLoader priorities, last run)
cargo run -- doctor --game "F:\SteamLibrary\steamapps\common\Grand Theft Auto San Andreas"
cargo run -- doctor --json --strict
cargo run -- last-run
cargo run -- crash-report --within 60        # report the game's latest crash: where, what it touched, its dump, its logs
cargo run -- crash-callers                   # who called whom on the way to the latest crash, with the mods of the files
cargo run -- windows-mode                    # does Windows run the game in a compatibility mode? clear takes away what it chose itself
cargo run -- crash-dumps                     # does Windows save the game's whole memory when it crashes?
cargo run -- crash-dumps enable              # have it do so (asks for administrator rights once)
cargo run -- config show
cargo run -- preflight save-july-2026
cargo run -- preflight save-july-2026 --verify
cargo run -- compat --fix

# Garbage collection and undo
cargo run -- gc --keep 20 --max-bytes 20gb --dry-run
cargo run -- trash list
cargo run -- trash restore <batch>
cargo run -- trash empty --yes
cargo run -- mod remove <mod-id> --yes

# Library inspection and portable packaging
cargo run -- mod list
cargo run -- mod info <mod-id>
cargo run -- mod display show <mod-id>
cargo run -- mod display set <mod-id> --name "Hosted Name" --description "What it does"
cargo run -- mod display backfill             # names and descriptions from the readmes, without install notes
cargo run -- mod display backfill --network   # local names/thumbnails + confirmed hosted sources
cargo run -- mod refresh-metadata --all       # refresh every mod's hosted/local metadata
cargo run -- profile-display <profile> --title "July 2026 Save — All Mods" --description "Full mod set"
cargo run -- profile-export <profile> --output "E:\Exports\profile.bundle.json"
cargo run -- profile-import "E:\Exports\profile.bundle.json" --name restored
cargo run -- plan-run <profile>
cargo run -- plan-run <profile> --check-identical   # what a run would skip or replace
cargo run -- wrap export <mod-id> --output "E:\Exports\my-mod.wrap"
cargo run -- experiment <profile> --output "E:\Exports\run.json"  # reproducible environment record + digest

Mod display metadata (readable name, author, version, summary, description and
thumbnail) is cached in `.sa-mod-manager/display_meta.json`; owner overrides live
in `mod_meta.json` and win over the cache. The UI shows a thumbnail and one-line
summary in the mod list and a full Overview tab; profiles show their editable
`display_name` from the profile's `extra` map, without changing the profile id.

Vortex downloads can be imported directly (the archives stay where they are):

```
cargo run -- vortex status
cargo run -- vortex list --game "<game root>"
cargo run -- vortex import --game "<game root>" --dry-run
cargo run -- vortex import --game "<game root>"
cargo run -- vortex import --game "<game root>" --vortex-game gta4 --match "fix"
```

`vortex import` reads `%APPDATA%\Vortex\downloads\<game-id>\` and imports each
matching archive through the normal analysis/plan pipeline. The Vortex/Nexus
filename supplies a readable name, version and inferred Nexus mod id; with a
configured Nexus key the hosted description and picture are fetched too. `site`
(the Vortex extension bucket) is skipped unless `--extensions` is passed. The
importer does not read Vortex's private account/state database.

# Vanilla baseline, conflicts, and ModLoader housekeeping
cargo run -- baseline create
cargo run -- baseline diff
cargo run -- conflicts <profile>
cargo run -- conflicts <profile> --assets          # group contested targets by asset family
cargo run -- loader prune --dry-run
cargo run -- doctor --fix
cargo run -- profile-ignore <profile> weapon.dat
cargo run -- profile-priority <profile> "Proper Fixes" 80
cargo run -- profile-skip <profile> "*.cs"      # do not materialize these files
cargo run -- profile-winner <profile> "CLEO/shared.cs" <mod-id>  # force a file winner
cargo run -- profile-save-policy <profile> --mode snapshot --retention 10   # and the last one of each of 30 days before
cargo run -- profile-variant <profile> eflc          # bind a profile to a launch variant
cargo run -- profile-launcher <profile> PlayGTAIV.exe
cargo run -- profile-variant <profile> none          # clear back to the install default
cargo run -- profile-online <profile> single-player  # managed launch requires a verified offline mode
cargo run -- profile-online <profile> online

# Save policy, snapshots, and provenance
cargo run -- saves discover   # the saves in the game's folder and those the profile keeps for itself, the newest first
cargo run -- saves policy
cargo run -- saves snapshot
cargo run -- saves history
cargo run -- saves record
# A restore copies the current saves first, whatever the backup mode, and gives each save back the
# time it was last changed. Slots the snapshot does not hold stay as they are.
cargo run -- saves restore <snapshot-id> --yes
# A snapshot of another save folder is refused. If this game's save folder moved, say so:
cargo run -- saves restore <snapshot-id> --yes --from-other-folder
cargo run -- saves artifact inspect trace.toml --provider input-lab
cargo run -- saves replay trace.toml --output trace.jsonl --simulate --check <sha256>
cargo run -- emulator status
cargo run -- emulator register --id pcsx2 --core pcsx2 --executable "<PCSX2 path>" --arg "-state" --arg "{state}"
cargo run -- emulator launch slot.p2s --profile pcsx2 --dry-run
cargo run -- profile-for-save GTASAsf2.b
cargo run -- reconstruct --save "<save path>" --mod-roots "E:\Mods\GTa Sa"

# Preflight and maintenance
cargo run -- preflight <profile>
cargo run -- gc --dry-run
cargo run -- mod remove <mod-id> --dry-run
cargo run -- mod remove <mod-id> --yes

# Control-state snapshots (profiles, mod configs, settings, registries)
cargo run -- backup create --reason "before experiment"
cargo run -- backup list
cargo run -- backup verify <snapshot-id>
cargo run -- backup restore <snapshot-id> --yes
# Automatic snapshots before every state write are the default; set
# state_backup_mode to destructive-only or off in config.json to change that.
# The Health tab has the same Create / Verify / Restore / Prune controls.
# Large content uses the existing journals, trash, environments, update
# versions and save snapshots; see docs/state-backups.md.

# Discover supported game installs and variants (GTA SA, GTA IV/EFLC/CE, GTA V, Saints Row)
cargo run -- games --roots "F:\SteamLibrary\steamapps\common"
cargo run -- games --json
# Remember them so later commands can select one by id
cargo run -- games --roots "F:\SteamLibrary\steamapps\common" --register
cargo run -- games --forget <instance-id>        # drop a registered install (files untouched)
cargo run -- steam status                        # read Steam app ids and workshop state (read-only)
cargo run -- steam workshop 271590 --library "G:\SteamLibrary"  # installed workshop items
cargo run -- steam game                          # what Steam knows of the selected game; see "What Steam knows"

# Steam launch prompt: a launch dialog for every supported Steam game (play
# with mods, with the map beside it or on a phone, open the manager, or play
# without mods, with the map beside it or on a phone). Close Steam first.
cargo run -- steam intercept status
cargo run -- steam intercept install --yes        # all discovered supported installs
cargo run -- steam intercept remove --yes         # restore previous launch options
# The Games page says for how many games it is on, and turns it on or off. The previous
# localconfig.vdf is backed up under %APPDATA%\sa-mod-manager\steam-backups.
# The release zip also ships sa-mod-manager-shim.exe, which performs the prompt.
cargo run -- launch-active --game "F:\...\Game" --dry-run --json
cargo run -- support-bundle --output "F:\Diag\bundle"  # state, doctor, environment, logs (read-only)
cargo run -- report gate stress-test           # measured per-game completion checklist
cargo run -- report provenance                # import identity, release/source metadata, captured versions
cargo run -- asset inspect "F:\...\models\gta3.img" --filter infernus  # what an archive holds (read-only)
cargo run -- sk status                           # read Special K blacklist/whitelist and profiles (read-only)
cargo run -- sk logs                             # per-game Special K log inventory and crash tail (read-only)
cargo run -- sk local install save-july-2026     # local Special K d3d9 proxy + tuned config in the environment
cargo run -- sk local status save-july-2026      # marker, proxy/config entries and Special K payload (read-only)
cargo run -- sk local remove save-july-2026      # remove the manager-owned wrapper and marker

`sk local` installs Special K as a game-local `d3d9.dll` proxy with a
GTA-SA-specific `SpecialK.ini` (D3D9 hooks only; D3D11/DDraw, D3D11 texture
caching and Steam API hooks disabled) instead of using global injection. The
environment manifest records both files, so verification and launch accept
them; a rebuild is repaired automatically before the next launch.
cargo run -- --install <instance-id> game
cargo run -- --install <instance-id> --variant eflc prepare-run <profile>

# Semantic SA compatibility checks and file ownership
cargo run -- compat --profile <profile>
cargo run -- explain weapon.dat --profile <profile>

# Dependency catalog and explicit opt-in fetch
cargo run -- deps
cargo run -- deps --json
cargo run -- deps --write-catalog dependencies.json
cargo run -- fetch pedfuncs --yes
cargo run -- fetch pedfuncs --yes --url https://example.com/pedfuncs.zip --sha256 <hex>

# Build an OpenIV package scaffold for an RPF edit (manual apply in OpenIV)
cargo run -- tool-package export <mod-id> --archive update/update.rpf --dest common/data

# Discover the installed game without copying anything
cargo run -- adopt --json
# Turn installed modloader folders into a draft profile (references live folders)
cargo run -- adopt --apply --profile adopted
# Add only the missing folders to an existing profile (idempotent)
cargo run -- adopt --merge --apply --profile save-july-2026

# Verify the clean 1.0/LAA exe, Silent ASI, ModLoader, CLEO, Essentials, OLA
cargo run -- bootstrap verify
cargo run -- bootstrap verify --learn
cargo run -- bootstrap-plan <profile>            # runtime files a run skips, with source/destination/state
cargo run -- bootstrap-install <mod-id> --dry-run  # reversible runtime layer install; run again, it adds what is missing
cargo run -- bootstrap-uninstall <mod-id>          # restore/remove what it installed
cargo run -- bootstrap-status                  # recorded runtime installs and their health

# Activate the managed ModLoader profile for a plain Steam launch
cargo run -- prepare-run <profile> --activate
# Restore everything except a ModLoader-rewritten modloader.ini
cargo run -- cleanup-run "<journal>" --keep-ini
```

`prepare-run` now skips files whose destination already matches the source, so a second
materialization of a large profile only writes real changes.

`prepare-run` materializes a profile only after a preflight: unapproved
direct/IMG/RPF/installer shapes and error-level compatibility findings block the
run (each is listed by `preflight`). `--force` overrides them, and every override
is recorded in the run journal. `prepare-run --launch` holds a run lock across
the game session; profiles, `mod.json`, and import manifests are written through
an atomic temp-file/rename path. `--all-options` imports every detected option
group, and a profile's launcher (`PlayGTAIV.exe` etc.) can be set in its JSON,
with the Run panel, or with `--launcher`.

`gc [--keep N]` prunes old journals/backups (newest 20 by default), stale
staging folders, and orphaned `.pending-source-*`/`.replaced-source-*` folders;
cleanup prunes automatically. `mod remove <id>` drops a mod's config/library and
every profile entry (`--dry-run`, `--keep-library`).

`profile-for-save` answers which recorded run produced a save; `reconstruct`
ranks archives by modification time around the save and labels the result as
timestamp inference, never as a record.

Encrypted archives are read through 7-Zip. Pass the secret with `--password-file <path>`
or `--password-env <VAR>`; `--password <value>` is accepted but is visible in the process
list, so prefer the file/env forms. The password is process-local and never persisted or
logged. Installer-only `.exe`/`.mmrc` payloads are refused with a manual-install message.
`analyze --deep` also lists archives nested inside the package (depth- and size-bounded)
and reports each inner shape before import.

The built-in dependency catalog is detection-only and ships without download URLs. Point
`dependency_catalog` in the config (or `SA_MOD_MANAGER_DEPENDENCIES`) at a JSON file to add
sources:

```json
{
  "version": 1,
  "dependencies": [
    {
      "id": "pedfuncs",
      "name": "PedFuncs",
      "detect": { "files": ["PedFuncs.asi"], "folders": [] },
      "source": { "url": "https://example.com/pedfuncs.zip", "sha256": "<hex>" },
      "required_by": ["ESRGAN Original Peds Vary"]
    }
  ]
}
```

`fetch <id> --yes` downloads only HTTPS sources, writes `.part` then renames atomically,
verifies the catalog SHA-256, and appends a record to
`.sa-mod-manager/provenance/fetch.jsonl`. A one-off source can be supplied with
`--url` and `--sha256`; an entry without a hash requires `--allow-unverified`.
`deps --write-catalog <path>` writes a starter catalog with every built-in
detection entry and empty `source` fields to fill in. Nothing is auto-imported or
auto-enabled.

`tool-package export <mod-id> --archive <file.rpf> --dest <folder>` builds an OpenIV package
directory (copied `files/`, `assembly.xml`, `plan.json`, `README.txt`) from a mod's
imported source. Content extensions are packaged by default; add `--include <ext>`
or `--all-files` for readmes/other files. The manager never edits RPF archives
itself; review and apply the package in OpenIV, then re-run `doctor` and launch.

Compatibility rules are data, not code: `rules/sa-compat.json` ships conflict,
warning, `requires`, `ignore_file` and `priority_above` rules. A `when`/`unless`
token matches any mod id containing it; prefix the token with `=` to match one
exact id (for example `=proper_fixes` next to `=proper_fixes_for_rosa_evolved`,
where one id contains the other). Point
`compatibility_rules` (or `SA_MOD_MANAGER_COMPAT_RULES`) at a JSON file to replace
rules by id or add new ones. `compat --fix` writes safe fixes into the profile
(`ignore_files`, priority overrides) and records them in
`.sa-mod-manager/provenance/fixes.jsonl`.

Backups are content-addressed and hardlinked, so identical originals share one
copy. `gc` keeps the newest transactions, honors `--max-bytes`/`--max-age-days`,
and moves everything it prunes into `.sa-mod-manager/trash` (default 7-day
retention) instead of deleting it; `trash restore <batch>` undoes a prune or a
`mod remove`.

Run `cargo test` (unit + `tests/smoke_runs.rs`, which exercises activation,
incremental reruns and cleanup on temporary game folders). `.github/workflows/ci.yml`
runs the suite, clippy and a tagged portable release build on Windows.

`ui` opens the native desktop manager. It currently covers manager initialization, profile selection
and creation, imported mod library review, package analysis/import, profile membership, per-profile
enable/disable toggles, load order editing, infrastructure status, ephemeral launch, and cleanup from
the generated journal.

To open the window without Steam and without a console, start the shim with the choice already made:
`sa-mod-manager-shim.exe --choice manager -- "<game folder>\<game program>"` (or `no-mods-with-map`,
`no-mods-with-phone`, `last-profile-with-map`, `last-profile-with-phone`, `no-mods`, `last-profile`). A Start-menu shortcut to that
command can be pinned to the taskbar. Give it the window's application id, `SaModManager.Window`, as its
`System.AppUserModel.ID`: the open window then shows on the pinned button rather than beside it, and pinning the
window's own button pins the shortcut instead of the bare program.

The **Content** page shows what the mods of the profile put into the game. "By folder" is the tree of the game's
folders, each with its number of files and the mods they are from; "By mod" has the mods in their order, each with
all it brings and how many of its shared files it wins. A file that more than one mod brings has a warning mark, says
which mod wins over which, and its menu (the three dots, or a right click) gives it to another of them or back to the
order of the mods. The chips narrow the list to one kind of file, "Shared" to the files of more than one mod, and the
search takes a part of a path or of a mod's name. The folders of a mod loader stand in the order of their priorities.

A game with a mod loader that reads folders by priority (ModLoader, for San Andreas) has a page for it. The folders stand
there from the highest number to the lowest. Drag one to another place and it takes a number between its new neighbours;
the others keep theirs unless there is no number left. A number can also be typed, or dragged sideways. The switch keeps
the files of a folder and does not load them, and a folder whose number was changed can follow the order of the mods
again. Beside the list stand the files that several folders have, with the one that wins ("Change" lets another win),
the data files that the loader puts together line by line, and what it wrote about the last run. A click on a folder
narrows this to what is about it. The numbers belong to the profile, and every run from the manager uses them.

The **Health** page says at the top what the check of the game, its mods and its saves comes to. Below stand what has to
be mended, what needs a look (or, while no mod is on, what is to be set up before the first one) and a few notes, each
with what helps and the way to the page or the file it is about. What only states how the game is set up is a small table
beside it. "Put aside" is for a warning or a note that you know and that does not matter: it no longer counts, on any
page or in `doctor`, until it says something else, and it can be brought back at the end of the list. Safe fixes are
offered only while some are waiting; `doctor` names them too, and `doctor --fix` applies them.

The **Import** page takes any number of packages at once: drop them on the window, choose them, or click them in the
list of your Downloads folder (another folder can be chosen for it). Each is read straight away and nothing is written
yet: the page shows which files would go where in the game, which of them the mods that are on bring too and who would
win, its texts, what is left to do by hand, and what stays in the library. Parts that can be left out are chosen there;
where several bring the same files, one takes the place of the other. "Import and switch on" puts the mod into the
library and at the end of the profile, "Only into the library" changes no profile, and "Import all" takes everything
that needs no choice, one after another. A package that cannot be read says why and can be read again, with a password
where it has one; the password stays in memory.

`install` exists, but use `dry-install` first. It extracts to `.sa-mod-manager/staging`, copies only planned roots, backs up overwritten files, and writes a transaction journal.

```powershell
cargo run -- install "E:\Mods\GTa Sa\New\Gravity_Fix.7z" --profile vanilla-plus --permanent
cargo run -- rollback ".sa-mod-manager\journals\<transaction>.journal"
```

Bootstrap operations such as Mod Loader runtime files, executable replacements, and other root-level essentials are never copied by a normal run. They have a dedicated reversible flow (`bootstrap-plan`, `bootstrap-install`/`bootstrap-uninstall`, with backups and an install manifest), and the game executable itself is never touched.

## Updates, rollback, compatibility, and isolated environments

Mods can declare where their releases live (Nexus, GitHub, a page scan, or a
manual version), be checked and updated from the manager, and be rolled back to
a captured version. The installed game version is tracked and compared against
each mod's supported range. Profiles can run in an isolated environment: base
files are block-cloned where the volume supports it and copied otherwise (no
hardlinks), so playing a profile cannot write to the Steam folder; the
environment is manifest-verified before launch and rebuildable/restorable.

```powershell
sa-mod-manager update detect --all
sa-mod-manager update confirm <mod-id>
sa-mod-manager update check
sa-mod-manager update all --yes             # review plan, then apply
sa-mod-manager mod versions <mod-id>
sa-mod-manager mod rollback <mod-id> --to <key> --yes

sa-mod-manager game version --refresh
sa-mod-manager overwrites vanilla-fixes --json

sa-mod-manager environment build vanilla-fixes
sa-mod-manager environment verify vanilla-fixes
sa-mod-manager environment launch vanilla-fixes
sa-mod-manager config set environment_trash_keep 1  # previous environments kept in trash
sa-mod-manager trash empty --yes             # reclaim existing trash now
sa-mod-manager vfs status                    # optional USVFS provider (separate GPL repo)
```

The Nexus API key lives in Windows Credential Manager (`sa-mod-manager update
auth set` reads it from stdin). Full details, provider behaviour and the state
layout are in [docs/updates-and-environments.md](docs/updates-and-environments.md).
Storage cost, the environment trash rule and the measured design comparison are
in [docs/environment-storage.md](docs/environment-storage.md).

## Workbench: conflicts, presets, assets, interop, development

Per-game behaviour (placement, overlays, saves, adoption, bootstrap, runtime
logs, hazards) lives behind `GameAdapterId` strategies in
`crates/sa-mod-manager-engine/src/game_strategies.rs`; policy modules must not match game ids, and a test
enforces that boundary. `docs/plans/expanded-scope.md` carries the adapter
checklist for adding a game.

```powershell
# Conflicts with line-level evidence for every text/config conflict in one pass;
# byte-identical copies and the remaining binary/unreadable ones are counted apart
cargo run -- conflicts <profile> --diff --limit 100
cargo run -- conflicts <profile> --by-mod   # wins/losses, winner/loser pairs and undecided external steps
cargo run -- conflict-prefer <profile> <winner> <loser>   # move the loser after the winner
cargo run -- explain "data/handling.dat" --diff --profile <profile>
cargo run -- explain "data/handling.dat" --diff --lines 20 --profile <profile>   # cap the text evidence
cargo run -- explain "data/handling.dat" --patch-template --profile <profile>
# Per-setting manual patching from the diff: profile-patch --op set-key ...

# ReShade / ENB presets: discover, inspect, diff, mix files and profiles, export patches
cargo run -- configs <profile> --match "*ReShade*" --json
cargo run -- preset inspect "ReShade.ini" --json
cargo run -- preset diff base.ini overlay.ini
cargo run -- preset mix base.ini overlay.ini --output mixed.ini --only "EFFECT/*"
cargo run -- preset mix base.ini overlay.ini --output mixed.ini --only "EFFECT/Sharp" --save-plan recipe.json
cargo run -- preset mix-plan base.ini --plan recipe.json --output remixed.ini
cargo run -- preset diff-profile <profile> --target ReShade.ini --from <mod-id>
cargo run -- preset mix-profile <profile> --target ReShade.ini --from <mod-id> --only "GENERAL/Key"
cargo run -- preset mix-profile <profile> --target ReShade.ini --plan recipe.json --save-plan tuned.json
cargo run -- preset export-patches base.ini overlay.ini --target ReShade.ini --output patches.json --only "EFFECT/*"

# Asset picking: compose your own texture pack across mods, replayable recipes
cargo run -- assets <profile> --family texture --match "*wheel*" --from <mod-id>
cargo run -- assets <profile> --external        # files OpenIV steps declare they write
cargo run -- compose "E:\Exports\MyPack" --take "models/txd/skin.txd" --from <mod-id>
cargo run -- compose "E:\Exports\MyPack" --take-family texture --skip "*_n.txd" --save-plan pack.json --import
cargo run -- compose "E:\Exports\MyPack" --plan pack.json

# Other managers: MO2 modlists (with activation), Bethesda plugins.txt, LOOT rules
cargo run -- load-order <profile> --import-list modlist.txt --mo2 --apply-activation
cargo run -- load-order <profile> --export-list modlist.txt --mo2
cargo run -- load-order <profile> --import-loot userlist.yaml --apply
cargo run -- foreign scan "F:\...\Mod Manager\Games\DMC5\Mods" --json
cargo run -- foreign state installed.ini
cargo run -- foreign diff installed.ini --profile <profile>
cargo run -- foreign apply installed.ini --profile <profile> --apply   # enable the mods it records as installed
cargo run -- import-batch "F:\...\Mod Manager\Games\DMC5\Mods"

# OpenIV packages: read what they write, and record which package to apply
cargo run -- tool-package inspect "Install.oiv" --json
cargo run -- tool-package export <mod-id> --archive update/update.rpf --dest common/data
cargo run -- step-choice <profile> "update/update.rpf::common/data/ai/weapons.meta" <mod-id>
cargo run -- step-unchoice <profile> "update/update.rpf::common/data/ai/weapons.meta"
# every undecided shared target at once: load-order-latest provider, preview or --apply
# (the Steps tab's "Use load-order defaults" button applies the same decision)
cargo run -- step-suggest <profile> [--json] [--apply]

# Development loop: a working folder deployed in place, no re-import
cargo run -- dev-link "F:\work\MyMod" --profile dev --target modloader/MyMod --source .
cargo run -- dev-status dev            # in-place packages, current file counts, drift
```

The window mirrors these surfaces (Mod Details: Files/Conflicts/Roots/Steps/
Readme/Notes; Play: preset remix and profile patches; Game: adapter placement
rules and OpenIV scaffolding).

## Archive Portability

See `docs/architecture.md` for the module/strategy seam and state layout,
`docs/gta-semantics.md` for SA and GTA IV placement rules (including why `.rpf`
edits stay manual through OpenIV), and `docs/research-contracts.md` for the
environment/experiment/execution/evidence and operation JSON contracts. The
contract-by-contract XVPE comparison and contribution candidates are in
`docs/plans/xvpe-integration.md`; the gated repo-split plan is in
`docs/plans/xvpe-migration.md`; engine-modernization research boundaries are in
`docs/plans/engine-modernization.md`.

Native support:

- `.zip` packages are listed, read, and extracted by the manager without external tools.
- `.wrap` packages use the same native ZIP backend, then validate their manifest.
- Extracted folders never need external archive tools.

External backend:

- `.7z` and `.rar` require a 7-Zip-compatible executable.
- The manager searches for `7z`, `7zz`, `7za`, `7z.exe`, and `7za.exe` on `PATH`.
- On Windows it also checks the standard `C:\Program Files\7-Zip\7z.exe` locations.
- For a portable install, set `SA_MOD_MANAGER_7Z` to the full path of the 7-Zip executable.

If 7-Zip is missing, `.zip` and `.wrap` packages still work. Only `.7z` and `.rar`
analysis/extraction are blocked.

## Ephemeral Run Workflow

The preferred long-term model is not permanent installation. A profile is materialized into the game folder only for a run, then cleaned up afterward.

```powershell
cargo run -- import "E:\Mods\GTa Sa\New\Gravity_Fix.7z"
cargo run -- import "E:\Mods\GTa Sa\New\Gravity_Fix.7z" --dry-run   # preview the planner's roots; nothing extracted or written
cargo run -- profile-json vanilla-plus
cargo run -- profile-add vanilla-plus gravity_fix
cargo run -- profile-show vanilla-plus
cargo run -- profile-disable vanilla-plus gravity_fix
cargo run -- profile-enable vanilla-plus gravity_fix
cargo run -- profile-order vanilla-plus gravity_fix 250
cargo run -- prepare-run vanilla-plus      # materialize only

# Launch the game here (Steam or the manager UI).

cargo run -- cleanup-run ".sa-mod-manager\journals\<run-transaction>.journal"

# Or let the manager launch, wait for exit, record the outcome, and restore:
cargo run -- prepare-run vanilla-plus --launch
# If the managed ModLoader profile causes a launch failure:
cargo run -- prepare-run vanilla-plus --launch --no-loader-profile
# A tool (watch script, xvpe) can read the journal path and forced overrides:
cargo run -- prepare-run vanilla-plus --json
```

`import` extracts the package once into `.sa-mod-manager/library/<mod>/source` and writes a matching `.sa-mod-manager/mods/<mod>/mod.json`. `prepare-run` reads `.sa-mod-manager/profiles/<profile>.json`, sorts enabled mods by `load_order`, reads each mod JSON, then copies the configured source roots from the pre-extracted library into the configured game targets. Later mods overwrite earlier mods according to load order. Every file change is journaled so cleanup can remove new files and restore overwritten files. By default `prepare-run` only materializes; launch the game yourself, then run `cleanup-run`. The run writes its ModLoader priorities and ignore lists into a managed profile, so start the game with the `-modprof SAMM_<profile>` arguments the run names (its JSON report lists them as `modloader_launch_args`), or pass `--activate` to make that profile ModLoader's active one for the run. Pass `--launch` to have the manager launch and wait, and add `--no-loader-profile` to omit the managed `-modprof` argument when a ModLoader build rejects it.

Legacy configs without `source_root` still work, but they fall back to extraction during `prepare-run`. Imported configs are preferred for speed.

All important choices are editable in JSON:

- Game root and enabled mods: `.sa-mod-manager/profiles/<profile>.json`
- Per-mod package path, source roots, target paths, enabled roots, and optionals: `.sa-mod-manager/mods/<mod>/mod.json`
- Pre-extracted source directory: `source_root` in each mod JSON
- Load order: `load_order` in the profile JSON
- Manual path override: change an `install_roots[].source` or `install_roots[].target`

Profile membership can be managed from the CLI or by editing JSON:

```powershell
cargo run -- profile-show vanilla-plus
cargo run -- profile-add vanilla-plus gravity_fix
cargo run -- profile-disable vanilla-plus gravity_fix
cargo run -- profile-enable vanilla-plus gravity_fix
cargo run -- profile-order vanilla-plus gravity_fix 250
cargo run -- profile-remove vanilla-plus gravity_fix
```

`prepare-run` only materializes profile entries where `"enabled": true`, and it applies them in ascending `load_order`. Disabled profile entries remain installed in the manager library but are not injected into the game folder. It does not launch the game by default; `--launch` opts into the manager-run workflow, which rolls back when the game exits.

Profile safety rules:

- Enabled profile entries are validated before any files are materialized.
- Duplicate enabled mod IDs or duplicate enabled config paths fail the run before copying.
- Missing enabled mod config files fail the run before copying.
- The run journal records each applied profile entry as `profile_mod=<id>|<load_order>|<config>`,
  making overwrite order auditable after a run.
- Profile edit operations normalize entries by load order and mod ID when writing JSON.

Example mod config:

```json
{
  "version": 1,
  "id": "gravity_fix",
  "package": "E:\\Mods\\GTa Sa\\New\\Gravity_Fix.7z",
  "source_root": ".sa-mod-manager\\library\\gravity_fix\\source",
  "enabled": true,
  "default_load_order": 100,
  "install_roots": [
    {
      "source": "Gravity Fix/CLEO",
      "target": "CLEO",
      "kind": "cleo",
      "enabled": true,
      "optional": false
    }
  ]
}
```

This lets a user correct bad automatic detection without rebuilding the manager.

## Install Model

The manager should prefer these targets:

- Mod Loader content: `modloader/<load-order>_<mod-name>/...`
- CLEO scripts: `CLEO/`, with toggles through rename or managed staging.
- ASI plugins: game root when required, otherwise Mod Loader `std.asi` support where valid.
- Direct data/model/text/anim/audio changes: prefer Mod Loader mirrors.
- Executables, proxy DLLs, and downgrade/bootstrap files: explicit bootstrap action only.

Direct overwrite installs must create a journal entry and backup before writing.

## Package Analysis Model

Each package should produce:

- `readmes`: install notes and compatibility docs.
- `components`: Mod Loader, CLEO, ASI, IMG replacement, data, text, anim, audio, script data.
- `install_candidates`: source root, target strategy, files, bytes, notes.
- `option_groups`: language folders, optional folders, settings presets, recommended/bonus content.
- `context_hints`: requirements or compatibility relationships inferred from package names and paths.
- `risks`: executable replacement, proxy DLL, full IMG replacement, mission script replacement.

## `.wrap` Package Schema

`.wrap` packages are ZIP-compatible archives with a required manifest file named
`wrap.json`, `manifest.json`, or `package.wrap.json`. The manifest is authoritative:
when valid install roots are present, they are preferred over readme parsing and
package heuristics.

Minimal manifest:

```json
{
  "install_roots": [
    {
      "source": "files/CLEO",
      "target": "CLEO",
      "kind": "cleo",
      "enabled": true,
      "optional": false,
      "notes": ["declared by package author"]
    }
  ]
}
```

`install_roots` may also be written as `install`. Each install root supports:

- `source` required: relative path inside the package. `.` means the package root.
- `target` required: relative game target such as `CLEO`, `modloader/<mod>`,
  `modloader/<mod>/gta3.img`, `data`, `models`, `text`, `anim`, or `.`.
- `kind` optional, default `modloader`: one of `modloader`, `cleo`, `cleo_text`,
  `asi`, `plugin`, `bootstrap`, `runtime`, `direct`, `directmanaged`, or
  `direct_managed`.
- `enabled` optional, default `true`.
- `optional` optional, default `false`.
- `notes` optional: strings shown in analysis and generated mod config notes.

Validation rules:

- `.wrap` packages must include a manifest and at least one install root.
- `source` and `target` must be relative paths, not absolute paths or `..` escapes.
- `source` must exist in the package.
- `target` must stay inside the selected game root.
- Unsupported `kind` values fail analysis with a specific manifest error.

After import, manifest-derived roots are written to the human-editable
`.sa-mod-manager/mods/<mod>/mod.json`. The UI Mod Library can edit each root's
source, target, kind, enabled state, and optional state.

## Compatibility Model

The next layer should maintain a local rule database, then let package analysis add inferred rules:

- `requires`: install or enable another component first.
- `conflicts`: cannot be enabled in the same profile.
- `recommends`: should be offered when another mod is present.
- `variant_for`: optional component intended for a specific installed mod.
- `load_after`: load order relationship.
- `setting_for`: config preset intended for a package context such as RoSA or large texture packs.

Examples from the current mod inventory:

- Improved Streaming has RoSA/large-pack settings presets.
- Proper Fixes has a separate RoSA variant archive and several optionals.
- Storyline Improvement contains script replacements and should conflict with other mission/story script mods.
- Large texture/model packs should recommend Open Limit Adjuster and appropriate streaming settings.

## Safe Toggle Strategy

- Mod Loader mods: enable/disable through profile membership or directory suffix.
- CLEO scripts: rename `.cs`/`.cleo` or move between managed active/inactive staging directories.
- ASI plugins: rename `.asi` to `.asi.disabled` or move through managed staging.
- Direct overwrites: restore from backup journal, never assume file state.

## Local Telemetry

The UI Telemetry tab is file-based and private to the local manager state. It reads:

- `.sa-mod-manager/library/<mod>/import.json` for import history.
- `.sa-mod-manager/journals/*.journal` for run/install history, copied files,
  new files, overwritten files, blocked bootstrap actions, and missing sources.
- `.sa-mod-manager/pending-runs/*.pending` for cleanup state.
- the manager's copy of Steam's record of when the game ran, with the profile and the
  exit code from the save sessions, for the times that left no journal.

The page shows how long each run lasted, what happened day by day, and a table of what
each mod did. A click on the head of a column sorts the table, a second click turns the
order round, and a click on a mod opens it. A run whose game is still played is marked as
such, with its length so far. A time that only Steam has recorded, such as one of a game
whose files stay in place, is listed with the rest and says where it comes from. One run
that is far longer than all others is drawn cut off, with its length over it.
Over the bar of a run stands how much it brought on the checklist, as far as its saves
are still there.

Below the runs stand the crashes that Windows has in its Application log, some months
back: a line for each place in a file where the game crashed, with a dot for each time. So
a crash that comes back is told from one that was only once. A line names whose file it
was (the game's, a mod's, a part of Windows, a driver, or another program that had put
itself into the game) and leads to the report and the memory dump, where one was kept. A
run that a crash ended is shown as such, also when a launcher had started the game and its
exit code told nothing.

After a crash the Play page says the same of the last run: where it was, whether it
crashed there before, and which mods were switched on or off since the last run with this
profile that went well. The mods of a run are noted when it is started from Steam through
the manager.

Telemetry is refreshed with the rest of the UI state. It does not send data anywhere
or require a background service.

## Next Implementation Steps

The original foundation list above is implemented (manifests, dry-run plans,
staging extraction, profiles, load order, installs with journals and rollback,
and the desktop UI). What remains is tracked in `docs/plans/expanded-scope.md`:

1. Multi-game adapters (E7) start only after the owner declares the GTA/SR
   phases finished; the adapter checklist and fixture pattern are recorded there.
2. Real-play environmental feedback from the first games, folded back into the
   plans as findings and fixes.
3. The stress run's owner-gated cleanup (restore the `save-july-2026` profile and
   remove `F:\build\stress`) once the owner declares the run finished.

## Implemented Safety

- Active installs are generated from the same dry-run plan.
- Imported mods are extracted once into `.sa-mod-manager/library/<mod>/source`.
- Ephemeral runs use pre-extracted sources when `source_root` is present, avoiding archive decompression at launch time.
- Ephemeral runs are generated from human-editable JSON configs.
- Existing destination files are copied into `.sa-mod-manager/backups/<transaction>/` before overwrite.
- Every install writes `.sa-mod-manager/journals/<transaction>.journal`.
- Rollback removes files that were new and restores files that had backups.
- Destination paths are checked to stay under the selected game root.
- Bootstrap files are not auto-applied.

<!-- folder-organization: coherent: the root holds the cargo manifest, documentation, scripts, and the source tree; the top-level count is the project layout, not one module layer -->
