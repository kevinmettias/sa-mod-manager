# Bytes and memory

What a hex editor and a memory tool do, as commands of the manager: `hex` for any file, `memory` for the
game while it runs. The window has a page for each, [Bytes and Memory](#in-the-window). Both know what the packages know: the names of the places in a save, and the values of a
running game. Every command that answers something takes `--json`.

- [Files: `hex`](#files-hex)
- [The running game: `memory`](#the-running-game-memory)
- [In the window](#in-the-window)
- [Other editors and memory tools](#other-editors-and-memory-tools)
- [Adding a game or a tool](#adding-a-game-or-a-tool)

## Files: `hex`

A place in a file is a number, `4660` or `0x1234`.

| To do this | Command |
|---|---|
| Look at bytes | `hex show <file> --at 0x100 --length 64` |
| Read one place as every kind of number and text | `hex read <file> --at 0x100` |
| List the places a package has names for | `hex fields <save> --search money` |
| Find bytes; `??` is any byte | `hex find <file> "8B 45 ?? 89"` |
| Find a value or a text | `hex find <file> 1500 --type i32`, `hex find <file> 10..20 --type f32`, `hex find <file> carl --type text --any-case` |
| Find by a regular expression over bytes | `hex find <file> "[A-Z]{4}\x00+" --type regex` |
| Find it in every file of a folder, or of all mods of the game | `hex find <folder> "8B 45 ?? 89" --name "*.asi;*.dll"`, `hex find --mods carl --type text` |
| Write a value | `hex set <file> i32:5000 --at 0x100`, `hex set <file> hex:90 90 --at 0x100` |
| Put bytes in between, or take some out | `hex set <file> hex:00 --at 8 --insert`, `hex remove <file> --at 8 --length 4` |
| Replace what is found | `hex replace <file> "74 05" "EB 05"`, with `--all` when it is there several times |
| Compute over a stretch | `hex change <file> xor --with 5A --at 0 --length 64`; also `fill`, `and`, `or`, `not`, `add`, `multiply`, `rotate`, `swap`, `reverse` |
| Take the last edit back | `hex undo <file>` |
| Read a game that has letters of its own | `--table game.tbl` with `show`, `find`, `strings` and `set`; a line of the table reads `41=A` |
| Make such a table | `hex table <file> "Liberty City" --out game.tbl`, from a text that you know is in the file |
| See which files stand inside of a file: pictures, textures, sounds, films, fonts, programs, archives, packed parts | `hex files <file>`, `--search dds` for one kind, `--inside` to look into those too |
| See them in every file of a folder, or of all mods | `hex files <folder> --name "*.pak"`, `hex files --mods --search dds` |
| Take them out | `hex files <file> --files <folder>`; what is packed is unpacked, unless `--packed` is given |
| Put a packed part back after you changed it | `hex repack <file> <changed content> --at <place>`; it is packed again, and the lengths that the file keeps of it are corrected |
| Cut a file into parts, and put them together | `hex split <file> --every 1000000 --files <folder>`, `hex join <file>.001 --out <new file>` |
| Compare two files | `hex compare <a> <b>`, and with `--moves` when bytes were put in or taken out |
| Compare them by the names that a template gives | `hex compare <a> <b> --with <x.hexpat or x.bt>`, `--search money` for some of them; what stands behind a list that has grown is not taken for different, and in such a list each entry is compared with itself |
| Find where a save keeps a value that you know in two saves | `hex follow one.sav 48594 two.sav 1200`; also `up`, `down`, `changed`, `up:5`, `10..20` and `unknown`, with as many saves as you like |
| See which lists of a save have names | `hex rows <save>`, and one of them with `--search stored_car` |
| See any list of equal records as a table: vehicles, weapons, people | `hex rows <file> --at <any place in it>`; `--every <bytes>` when you know how long a record is, with `--at` where the first begins; `--as +8=u16` when a column holds another kind of value than was guessed |
| Change a value in such a list | `hex rows <file> --search gang --set weapon_a=30 --row 3`, or `--at <place> --set +8=1000`; `--row 2..5` for several, and without `--row` for every record that is not empty |
| Say what stands in such a list, and keep it | `hex rows <file> --at <place> --name +0=model,+4=health --note cars`; from then on `--search cars` finds it, and `hex notes <file> --export hexpat` writes it out for other saves |
| Change the list in a spreadsheet | `hex rows <file> --at <place> --export csv --out list.csv`, and after the change there `hex rows <file> --import list.csv` |
| See what changes in the saves each time the game writes one | `hex watch <a save>`; with `--idle 1` what changes in the next save without anything being done is left out afterwards |
| Take over what another file has | `hex take <file> <other>`; `--at` and `--length` for one part, `--search money` for the places with that name in a save |
| List texts | `hex strings <file> --search weapon` |
| Compute checksums | `hex digest <file>`, or of a stretch with `--at` and `--length` |
| Find out which checksum a file carries, and where | `hex checksum <file>`, and with a second save of the game `hex checksum <file> <second>` for short ones |
| Keep it right while you change the file | `hex set <file> i32:99999 --at 0x40 --checksum "crc32 0x8..end at 0x4"`, also with `replace`, `change`, `take`, `patch apply` and `script` |
| Read a file with a template | `hex template <file>` with the one that fits, or `--with <x.hexpat or x.bt>` |
| Find a text or a number among the fields | `hex template <file> --search "Quit Game"` looks at names and values, and tells the whole name of each |
| Change a field that the template finds | `hex template <file> --set "cars[3].health=1000"`; a value that has a name takes the name too |
| See which parts are packed or encrypted | `hex survey <file>` |
| Find the key that a game laid over a save | `hex key <file>`; `hex change <file> xor --with "<key>" --at <place> --out <new file>` takes it off and lays it on |
| Copy bytes into source code | `hex copy <file> --at 0 --length 16 --as c` |
| Read machine code, with the functions, texts and values it speaks of | `hex code <program> --address 0x53E9A0`, or `--at` for a place in the file |
| Find the code that uses a text or a place | `hex uses <program> "models\\gta3.img" --type text`, or `--address 0x86A0C4` |
| Write machine code | `hex assemble "mov eax, 1; ret"` |
| Change it with a script of 010 Editor | `hex script <file> fix.1sc`, with `--at` and `--length` for what is marked, `--answer <text>` for each thing it asks, and `--files <folder>` for the files it makes |
| Make a patch | `hex patch make <before> <after> --out change.bps`; the ending chooses `bps`, `vcdiff`, `ips`, `ips32` or `1337` |
| Apply a patch | `hex patch apply <file> change.bps`; the patches of xdelta (`.vcdiff`, `.xdelta`) too, but for those packed with LZMA |
| Note what a place is | `hex note <file> money --at 0x1E030 --type i32 --note "what you know"`, `hex notes <file>`, `hex note <file> money --delete` |
| Use the notes for other files | `hex notes <file> --export hexpat --out money.hexpat`; `bt` for 010 Editor, `layout` for a package |
| Keep a patch in a profile | `hex patch keep <game file> change.bps`; or a changed copy of the file in place of the patch |

The kinds for `--type` and before a `:` are `i8` to `i64`, `u8` to `u64`, `f32`, `f64`, each with `be` behind it
when the highest byte comes first, and `text`, `latin1`, `utf16`, `utf16be` and `hex`.

**Templates.** `hex template` runs the patterns of ImHex and the binary templates of 010 Editor itself; neither has
to be installed. It lists every field it finds with its place, type and value; `--search`, `--depth` and `--limit`
make the list shorter. `--set` writes a value into a field, named as the tree shows it: `garage.cars[3].health`, or
as much of the end as tells it from others. On the page, click a field and type the new value above the tree; the template
is then run again, as other fields may depend on it. `hex templates` lists the ones that are on this computer: your own, in
`%APPDATA%\sa-mod-manager\templates`, those that packages bring along (programs of Windows and
`.dds` textures; the `.img`, `.dff`, `.txd`, `.gxt`, `.col` and `.ifp` files of GTA San Andreas; the `.vpp_pc`, `.peg_pc`
and `.le_strings` files of Saints Row 2; the `.gxt` files and packed resources such as `.wtd` of GTA IV; the `.vpp_pc`,
`.str2_pc` and `.cvbm_pc` files of Saints Row The Third Remastered), and those of the editors that are installed. The other way round,
`hex template <save> --export hexpat` or `bt` writes what the package knows about a save as a template.

**Scripts.** `hex script`, and the side **Script** on the Bytes page, run the scripts of 010 Editor (`.1sc`). A script
gets a copy of the file and nothing else: it can start no program, write nowhere by itself, and open another file
only when an answer of yours names it with its whole path.
What it makes of the copy is one change, with everything that belongs to a change here: `--dry-run`, `--out`,
`hex undo` and the right checksum of a save. When it stops with a fault, nothing is changed. A question is answered with
`--answer`, in the order in which the script asks; without an answer the one that it suggests is taken and shown.
`FileNew` and `FileSave` with a name make new files, which are only written with `--files`, under the last part of
their name and never over another. `hex scripts` lists the scripts that lie in the folders of the templates. A template
(`.bt`) run with `hex script` may change the fields it finds: `head.version = 3;`. A script that uses the fields of a
template finds it by the name it gives in `RunTemplate`, or gets it with `--with <template>`; on the Bytes page that
is the template you ran last.

**Text tables.** Many games keep their texts in letters of their own. A text table (`.tbl`) says which bytes stand for
which: `41=A`, `8440=the`, `*FE` for the end of a line and `/FF` for the end of a text; a byte that it does not know is
written `{1F}`. `hex table` finds the letters out when they stand in the usual order somewhere else, as they mostly do:
name a text of at least five different letters that the game shows. Other signs are added to the table by hand. On the
Bytes page the table is under **More**, and a search for a text that finds nothing offers to look for it in other letters.

A command that writes shows each place with what was there and what is there now. `--dry-run` stops there, and
`--out <new file>` leaves the file as it is. Otherwise the file from before is kept and named, and
`hex undo` puts it back. A game does not load a save whose checksum is wrong, so the checksum of a changed save is
set to what its bytes need, on the Bytes page as well; `--exact` leaves it, and so does changing it by hand. Of a file above 128 MiB only the changed bytes are kept and written. A save that a
running game plays from is not written, as with the save editor.

**Notes and other files.** A note is about one place, counted from the beginning of the file. In some formats the
same value is somewhere else in the next file: a save of GTA San Andreas has parts of different length before it. Such a
file mostly has a word before each part, `BLOCK` there. When it has one, notes, lists and the named places of a save go
out as templates and layouts that count from it, and so they read the next save as well. When it has none, the places
are numbers, and are right as long as nothing before them grows.

**Do one thing, save, and see where it is kept.** `hex watch`, or **Follow the game's saves** under **More** on the Bytes
page, waits for the next save of the game, whether it writes the same file again or a new one beside it, and shows what
is different from the one before. Clocks and counters change in every save: save once without doing anything, choose
**These change anyway**, and from then on only what you did is shown. With `--with <template>`, or **By the names of a
template** on the page, the values are told by their names: that is worth it as soon as you have described a part of the save,
because lists in it grow and move everything behind them.

**Lists in a save.** Of the saves that a package describes the lists have names, and so have their columns: a save of GTA
San Andreas has some thirty, from pickups and garages to gangs. Nothing is guessed there. For any other file `hex rows` and **Table** find the list of equal records around a place: how long a record is, where
the list begins and ends, and what each column most likely holds. That is a good guess and no more. Checked against 30
lists of real saves whose layout is known, about two of three lengths were right at once; the page has the other lengths
that fit beside it, and buttons to move the beginning. Click a value there to type another one, **Same in all records**
puts it into every record that is not empty, and **To a spreadsheet** and back changes many at once: only the values that
are different come back. The lines may be sorted or taken out, as each says where its record is. Once you know what a column
holds, name it, name the list, and choose **Keep the list**. That is how a save which nobody has described gets a
description: it goes out as a template from **Notes**, and with the template two saves are compared by your names. For a
package it goes out as a `[[format.array]]` of a save layout.

**A save that nobody has described.** Three commands are enough to change a value in it. `hex follow` finds the place
from what the game showed in two saves, also when a part before it has another length in each, `hex checksum` finds out how the save keeps its checksum, and
`hex set <file> i32:99999 --at <place> --checksum "<rule>"` writes the value and a checksum that fits. In the window the
same is under **By value**, **Checksums** and **Values**. When the save is packed, as in zlib or gzip, **Files in it**
lists the packed part, and **Open what is in it** opens that like a file of its own: **Write** packs it again, puts it
back, corrects the lengths before it and sets the checksum that was ticked. `hex files --files` and `hex repack` do it
from the command line.

Many games lay a key over a save, the same few bytes again and again. **Overview** and `hex key` work that key out from
the save alone, as it stands openly wherever the save is empty, and **Open without the key** opens what is below; **Write**
lays it over again. A save that is encrypted well has no such key, and stays closed.

**The checksum of a save.** Many games refuse a save whose checksum does not fit. For the saves that a package has a
layout for it is set by itself. For any other file `hex checksum` tries 25 ways to compute one with all usual places,
and says the one that fits as a rule: `crc32 0x8..end at 0x4` is a CRC-32 of everything from 8 on, kept at 4. `be`
behind the way means that it is kept with its highest byte first; `as zero` or `left out` at the end how it is taken when it stands
in these bytes itself; and an end behind the end of the file stands for zeros there, as Saints Row 2 has them. With
`--checksum "<rule>"` every command that changes the file sets it anew, `hex checksum <file> --set "<rule>"` does only
that, and on the Bytes page it is a tick under **Checksums**.

**Edits that belong to a profile.** `hex patch keep`, and **Keep in the profile** on the Bytes page, leave the
game's file as it is. The changed bytes go into the profile (the active one, or `--profile <name>`) as
`replace-bytes` patches: a run puts them in after the mods are copied, and takes them out when it ends. Each
names the bytes that stand there before, so in another version of the file it finds its place or is left out and
reported. `profile-patches <profile> --preview <file>` shows what would change, `profile-unpatch` removes them,
and they travel with an exported profile. Without a patch file, one edit is written as
`profile-patch <profile> <file> --op replace-bytes --match "5E 74 ?? C3" --with "?? EB ?? ??"`.

## The running game: `memory`

A place in a program is written as memory tools write it, in hex: `B7CE50`, `main+77CE50`, where `main` is the
program itself, or `[[main+76F5F0]+14]+30`, where `[…]` is the address that stands there. The id of an entry of
the table stands for its place too.

| To do this | Command |
|---|---|
| See what runs, and which version it is | `memory programs` |
| See the table of the game | `memory table`, `memory table --search health` |
| Read or write a value | `memory get money`, `memory set money 50000`, `memory get B7CE50 --type i32` |
| Take the last change back | `memory undo`, up to fifty times; where the game has written since, its own value stays, unless `--all` is given |
| Remember values under a name, and put them back together | `memory remember "Grove Street" Player/Place`, `memory recall "Grove Street"`; `memory remembered` lists them |
| Hold values | `memory hold health=100 armour=100`; `health+` may still rise and `money-` still fall |
| Find a value | `memory scan 100 --type i32`, change it in the game, `memory next 95`, and so on |
| Find a value that is not shown | `memory scan unknown --type f32`, then `memory next down`, `up`, `changed`, `same`, `down:5`, `>10` or `10..20` |
| Take a wrong step back | `memory back`, up to five times |
| Compare with the first search, and not with the last step | `memory next same --first`; also `up`, `down`, `changed` and `down:5` |
| Find several values that stand close together, in one go | `memory group i32:100 f32:50 i32:350 --within 256`, in whatever order they stand |
| Let the game stand still | `memory pause`, `memory resume`; or only while it is searched, `--still` with `scan`, `next` and `group` |
| Find bytes or a text | `memory scan "8B 45 ?? 89" --type hex --all`; `--all` looks at code too |
| Keep what was found | `memory add main+77CE50 --name Money --type i32 --max 999999` |
| See who and what is there now | `memory rows` lists what is known of the game, such as `people` and `vehicles`; `memory rows people --search grove` shows some of them |
| Change them | `memory rows people --search grove --set health=500`, or `memory rows vehicles --within 5 --set doors=1` for the car that you stand at; `--row 12` for one |
| Go to one of them | `memory rows vehicles --row 12 --go`, while you are on foot |
| See all things of a kind as a table: people, cars, shops | `memory rows <place of one value of one of them>`; `--every <bytes>` when you know how long a record is, with the place where the first begins, and `--as +8=u16` to read a column in another way |
| Change a value for all of them, or for some | `memory rows <place> --set +540=100`, with `--row 3` or `--row 2..5` for some; records of zeros only are left alone |
| Find the way that lasts over a restart | `memory pointers <place>`, start the game anew, find the value again, `memory pointers <place> --again` |
| See what is around a place | `memory show <place>`, `memory structure <place>`, `memory code <place>` |
| See what changes in a structure while you play | `memory structure <place> --keep`, do something in the game, `memory structure --since` |
| Compare two structures of a kind, such as you and somebody else | `memory structure <place> --against <other place>` |
| Find the code that names a place, without waiting for it to be run | `memory uses <place>` |
| Read a structure with a template | `memory template <place> --with player.hexpat`; with `--absolute` the template sees addresses and can follow them |
| Make a file of a part of the memory | `memory copy <place> --length 4096 --out part.bin`, for the Bytes page or another editor |
| See which instruction changes a value | `memory watch <place> --for 10`; `--reads` for every use, `--runs` when the place is code |
| See what an instruction works on: everybody whom it hurts, every car that it moves | `memory watch <instruction> --places`; then `memory structure <one> --against <another>` tells them apart |
| Follow the game from a place in its code | `memory trace <place> --limit 200`, with the registers that each instruction changed; `--calls` goes into the functions that it calls |
| See which plugins of your mods are really loaded, and why one is not | `memory loaded`, and `memory loaded --all` for every file |
| See which mods changed the program | `memory changes`, and `memory changes --by <mod or file>` for the places of one |
| Make the game slower or faster | `memory speed 0.5`, `memory speed 2`, `memory speed 1` |
| Switch an entry while playing | `memory key money Num1`, `memory key money none`; `memory key` lists your keys |
| Change something at the press of a key | `memory key money+=1000 F7`, `memory key health=100 F8`, `memory key "vehicles within 5: doors=1" F9`, `memory key undo F10` |
| Do the same once, without a key | `memory do money+=1000` |
| Make a script for an instruction | `memory script <place>` takes it out, `--own` puts your code in its place; `--name "No damage"` adds it to the table |
| Switch a script on and off | `memory add --script <file> --name "No reload"`, `memory on no-reload`, `memory off no-reload` |

Scripts are in the language of Cheat Engine's auto assembler: `[ENABLE]`, `[DISABLE]`, `aobscan`, `alloc`,
`label`, `registersymbol`, `assert`, `db` and x86 instructions of 32 and 64 bits. Lua, `createthread` and
`loadlibrary` are refused with their name.

**Which mods are loaded.** A plugin (`.asi`, or `.cleo` for CLEO) can lie in its place and still not be loaded, and the game says nothing
about it. `memory loaded` compares what the active profile and the folders of the loaders have with what is in the
memory of the running game. For a plugin that is missing it says what its file tells: the file is not there, it is
damaged, it is made for programs of 64 bits while the game has 32, no loader reads its folder, new
versions of CLEO refuse it, or it needs a library that is not on this computer. When not one plugin is loaded, it is the loader that is missing. It also names files
that other programs put into the game, such as overlays. Scripts are read by CLEO itself
and are not listed.

**Which mods changed the program.** A mod that comes as a library (`.asi`, `.dll`) changes the code of the game while
it runs. `memory changes` compares the running program with its file, follows every jump that is new to the file it
ends in, and says how many places each mod changed. Where two of them changed code right beside each other it names
both, as that is where they may be in each other's way. Code that uses a number which a mod keeps tells the mod as
well. A changed number or text, or code that was only taken out, leads nowhere, so nothing tells who did it.
`memory changes --all` shows each place before and now: whole instructions, texts, and numbers where it is clear
which kind they are. When the code is packed in the file, as in some games from Steam, only the jumps into other
files are found. `--in <file>` looks at another file that the game loaded.

**Machine code with names.** Beside an instruction of the running game stands what it speaks of: a function of Windows,
a text, a value, a place in another file (`DfEngine.dll+0x6B4B0`), or the mod that a jump goes on to over a piece of
memory without a file (`goes on to DfEngine.dll`).

**Who and what is there.** Of GTA San Andreas 1.0 US the lists of all people and all vehicles are known: who they are,
their condition and where they stand. The game only keeps what is near you, so the list changes while you drive. The nearest stands first. On the
Memory page they are under **People, vehicles and the like**. A search narrows the list down, and what is given to all is
given to the ones that it shows. A game package describes such a list as `[[version.list]]` in its
[`memory.toml`](package-authors.md#memorytoml).

**From one to all of them.** For any other list there is a way as well. Games keep their people, cars and shops in long lists of equal records. Find one value of
one of them, such as somebody's health, and `memory rows <place>` shows the list that it is in, one row for each. On the
Memory page that is **All like it** under **One place**: the table goes on with the game, and what has changed in the last
two seconds is coloured. How long a record is and where the list begins is found out, which is a good guess and no more;
the page has the other lengths that fit, and buttons to move the beginning. A click on a value lets you type another one,
give it to all of them, or take it into the table of the game, where it can be held. **Take back** at the top of the page
undoes that and every other value that was changed in this run of the game. A record may be up to 2048 bytes
long to be found by itself; for a longer one say `--every`.

**Coming back to a place.** `memory remember <name> <group or entry>...` keeps the values as they are now, and
`memory recall <name>` writes all of them back at once while the game stands still for a moment. With the group for the
place it is a teleport; in GTA San Andreas that is `Player/Place` on foot and `Vehicle/Place` in a car.
`memory key remembered:<name> F6` puts them back with a key while you play. When one of the values is nowhere at the
moment, as while a save is loaded, none is written.

**From a value to a script.** Find the value, `memory watch <place>` to see which instruction writes it, and
`memory script <that instruction> --name "No damage"` to have it taken out by an entry of the table. On the Memory page
these are three clicks: **What changes it**, the instruction in the list, **Switch it off**. The script finds its place by
the bytes around it, so it still fits after a new start, and mostly in another version of the game too.

The speed is changed at the clocks that the files of the game ask for the time. A game that finds its clocks in
another way says so and stays as it is, and one that counts pictures and not time does not change.

A key works while the game is in front and the window of the manager is open, on any page and also as the small
window. It switches a script, or holds a value as it is and lets it go again. A high sound says on, a low one off.
Only the keys that you chose are looked at.

Your own entries, the last search and the scripts that are on are in `<game>\.sa-mod-manager\memory\`.

**When the memory is left alone.** The manager only opens the programs of the game in the folder it is asked
about. It does not open them at all when the active profile is for playing online, or while a program runs that
the package names as one that watches over the game. When the game can be played online, it changes nothing until
the profile is said to be for one player: `profile-online <profile> single-player`. There is no way around an
anti-cheat program here, and none is planned.

What each command prints with `--json` is in `docs/api/bytes_and_memory_json.md`.

Tables of values come with the packages, in `memory.toml`, for GTA San Andreas 1.0 US and for Saints Row 2 as it is on
Steam: money, health, what takes health away, how much the police and the gangs are after you, the time of day and
more. Those of Saints Row 2 were read off the code of the game, and the file names the place in it for each. For any other
game you find the values yourself and keep them in a table of your own.

## In the window

**Bytes** (`Ctrl+H`) shows any file: open one there, or drop it on the page. Before one is open, the page offers the files that you
opened last, the newest saves of the game and its programs, and a search over all mods or a folder. Click a byte in the hex or the text half and
type over it; `Tab` changes the half, `Insert` whether typing puts bytes in between. `Ctrl+Z` and `Ctrl+Y` undo
and redo, `Ctrl+C` and `Ctrl+V` copy and paste, the right mouse button opens a menu for what is marked, `Ctrl+F` goes to the search and `F3` to the next place that was
found. **Find in all mods** looks through every file of every mod, also while no file is open, and a click opens the
file at the place. For a place in an archive of the game it says which file in it that is. Beside the bytes are the values at the cursor, each to be typed over, what can be done with the marked part (fill and calculate, copy as C, Python or Base64, save it, put a file or a patch in), the named places of a save, what was
found, the machine code, the fields a template finds as a tree, a script to change the file with, your notes, the texts in the file, the files that stand inside of it, how full
each part of it is, the bytes as a picture, the differences to another file, and checksums. To note something, mark it, name it and say what it is; it is there again whenever
you open the file, and **Write out** turns the notes into a template or into fields for a package.
Nothing is written before **Write**; **Keep in the profile** keeps the changes for a profile instead.

**Memory** (`Ctrl+E`) follows the running game: its table, with each value to be typed over or held and each script to be
switched, how fast the game goes, a search that is narrowed down step by step, what is known about one place, and what mods changed in its code. What is held stays held
while another page is open, until the window is closed.

## Other editors and memory tools

`hex tools` lists the ones that are here. `hex tools --set <tool> <program>` names one that is not at its usual
place.

- `hex open <file> --at 0x100 --length 8` opens a file at a place. Without `--in <tool>` it is the one that can be
  told the most.
- `hex open <save> --fields` hands over the names of the places in a save as a template of that editor: a pattern
  file for ImHex, a binary template for 010 Editor.
- `memory import <table.CT>` takes over a table of Cheat Engine, with its groups, choices, pointers and scripts.
  What it cannot take over it says.
- `memory export <table.CT>` writes one, and `memory open` hands the table of the game to Cheat Engine.

## Adding a game or a tool

Both are package data and need no change to the program: `memory.toml` says what a version of a game keeps where,
and `byte-tools.toml` how another editor is found and what it is told.
[package-authors.md](package-authors.md) describes their fields.
