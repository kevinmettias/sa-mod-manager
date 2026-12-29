//! What the things on the Memory page are, and when somebody wants them.

hints! {
    ADD = "Add…" {
        what: "Opens a card in which you write a new entry for the table by hand: a value at a place you know, or a script.",
        why: "What a guide tells you is in your table after a minute.",
        when: "When you know the place of a value already and do not need to search for it.",
    }
    START_GAME = "Play" {
        what: "Starts the game with the current profile, as the button at the top does.",
        why: "This page is for the running game, and shows its values as soon as it runs.",
        when: "When you want to look at or change something while you play.",
    }
    WHILE_YOU_PLAY = "What you can do here while you play" {
        what: "The page looks into the running game. Its controls appear once the game runs.",
        why: "What is found, changed and held here is in the game at once, without a save.",
        when: "When you play alone. While a game is played online the page leaves it alone.",
    }
    TAKE_BACK = "Take back" {
        what: "Puts the bytes back that stood there before your last change: a value that you typed, one for a whole list, or values that you put back together. Where the game has written since, its own value stays. Press it again for the change before.",
        why: "You can try something out without starting the game anew when it goes wrong.",
        when: "When a change did something else than you wanted. Scripts have a switch of their own, and what was changed in an earlier start of the game is gone with it.",
    }
    MORE_TABLES = "Tables of other programs" {
        what: "Takes entries in from a table file, writes yours out as one, or hands your table to a memory tool on this computer.",
        why: "Tables that others made for this game can be used here, and yours by them.",
        when: "When you found a table for exactly this version of the game.",
    }
    TAKE_IN = "Take a table in…" {
        what: "Reads a .CT file and adds the entries that are understood to your table. What is left out is told. Scripts are only added, and nothing is switched on.",
        why: "You need not find values again that somebody else found long ago.",
        when: "After you downloaded a table. Look at its scripts before you switch one on.",
    }
    WRITE_OUT = "Write the table out…" {
        what: "Writes all entries of the table to a .CT file. Your own table stays as it is.",
        why: "Others can use what you found, and you have a copy.",
        when: "When you want to share your table or go on in another memory tool.",
    }
    TABLE_SEARCH = "Search the table" {
        what: "Shows only the entries whose name, id or group has these letters in it.",
        why: "A long table is down to one line after a few letters.",
        when: "When there are more values than fit on the page.",
    }
    VALUE = "The value now" {
        what: "What the running game has at this place, read four times a second. Type another value and press Enter to put it into the game.",
        why: "You see a value change while you play, and change it without leaving the game.",
        when: "When you want more money, or to see what a value does. Save the game before you try something new.",
    }
    HOLD = "Hold it as it is" {
        what: "Writes the value back again and again, so that the game cannot change it. Click it again to let it go. It ends with the game or this window.",
        why: "Health that is held does not run out.",
        when: "When a value should stay as it is for a while, such as in a hard fight.",
    }
    SCRIPT = "Switch the script" {
        what: "Changes a piece of the running program as the script says, and puts it back when you switch it off. The files of the game are not changed.",
        why: "It changes what the game does, and not only one number.",
        when: "When holding a value is not enough. When the game acts oddly afterwards, switch it off or start the game anew.",
    }
    ROW_MORE = "More about this value" {
        what: "Holding a value so that it can still rise or fall, a key for it, looking at its place, and removing it.",
        why: "The row itself keeps to what is needed often.",
        when: "When you want to reach an entry while playing, or to find out more about it.",
    }
    MAY_RISE = "Hold it, but let it rise" {
        what: "Puts the value back only when the game made it smaller.",
        why: "You keep what you win and lose nothing.",
        when: "For money or ammunition that should only become more.",
    }
    MAY_FALL = "Hold it, but let it fall" {
        what: "Puts the value back only when the game made it larger.",
        why: "It never gets worse, and can still get better.",
        when: "For a wanted level or a timer that should not rise.",
    }
    LOOK_AT_PLACE = "Look at this place" {
        what: "Puts the place of this entry into the card One place, where you can ask what uses it and what is around it.",
        why: "Values that belong together are often stored side by side.",
        when: "When you know one value and look for others of the same kind.",
    }
    KEY = "A key in the game" {
        what: "Pressing this key while the game is in front switches the entry. A high sound says on, a low one off. Click the key that is chosen to take it away.",
        why: "You need not leave the game to switch something.",
        when: "For the things you switch in the middle of playing. Choose a key that the game does not use.",
    }
    KEYS = "Keys in the game" {
        what: "What each of your keys does while the game is in front and this window is open, on any page.",
        why: "You change things in the middle of playing, without leaving the game.",
        when: "Before you go into the game, to have the keys in mind.",
    }
    ONE_KEY = "A key" {
        what: "Press it in the game, and this is done. A sound says that it was.",
        why: "It works also when you cannot see this window.",
        when: "While the game is in front. In other programs the key does what it always does.",
    }
    TAKE_KEY_AWAY = "Take the key away" {
        what: "The key does nothing here any more.",
        why: "Another thing can have it then.",
        when: "When you do not need it, or the game uses it.",
    }
    KEY_BACK = "A key for Take back" {
        what: "Lets you choose a key that takes the last change back, as the button at the top of the page does.",
        why: "When a key did more than you wanted, another one undoes it at once.",
        when: "As soon as you have keys that change something.",
    }
    CHANGE_BY_KEY = "A key that changes it" {
        what: "Opens a line in which you say what a key does with this value: add to it, take from it, or set it. The limits of the value stay.",
        why: "A thousand more of money at the press of a key, as often as you like.",
        when: "For what you want in portions, and not held all the time.",
    }
    KEY_HOW = "What the key does" {
        what: "Adds the number to the value, takes it away, or sets the value to it.",
        why: "Adding works whatever the value is just then.",
        when: "Before you choose the key.",
    }
    KEY_AMOUNT = "How much" {
        what: "The number that is added, taken away, or set.",
        why: "It is the same each time you press the key.",
        when: "Before you choose the key.",
    }
    KEY_FOR_ALL = "A key for this" {
        what: "Lets you choose a key that gives this value to everything in the list that is as near as you chose above, whoever that is just then.",
        why: "With five metres and open doors, one key opens the car that you stand at.",
        when: "After you gave one of them the value, and chose how far away they may be.",
    }
    NO_KEY = "Cancel" {
        what: "Closes this line. Nothing is changed.",
        why: "The keys that you have stay as they are.",
        when: "When you do not want a key after all.",
    }
    REMOVE = "Remove from the table" {
        what: "Takes this entry out of your table, together with its key. The game keeps the value it has now. There is no way back.",
        why: "The table keeps to what you use.",
        when: "When an entry does not work with your version of the game any more.",
    }
    SPEED = "Speed" {
        what: "How fast time passes for the running game, where 1 is as usual. It asks the clock through the manager from the first change on, until it ends.",
        why: "Long ways take less time, and hard moments give you more of it.",
        when: "Slow for a jump you keep missing, fast for a long drive or a wait.",
    }
    FIND_VALUE = "Find a value" {
        what: "Looks for a value in everything the running game holds in memory, and narrows the places down with each search until few are left.",
        why: "Every number you see in the game can be found, also when nobody wrote down where it is.",
        when: "When the value you want to see or change is not in the table.",
    }
    KIND = "What kind of value" {
        what: "How the value is stored: as a whole number, a real number, a text or bytes. It is chosen before the first search and stays for the ones after it.",
        why: "A search for the wrong kind finds nothing that helps.",
        when: "Begin with a whole number for what the game shows as a number, and with a real one for bars, speeds and places.",
    }
    SOUGHT = "What it is now" {
        what: "The value as the game shows it now. More than, less than and from one to another work too: >5, <100, 10..20.",
        why: "The closer you know it, the fewer places are left.",
        when: "Before each search, after the value changed in the game.",
    }
    FIND = "Find" {
        what: "The first search looks everywhere, each one after it only at the places that are left.",
        why: "Three or four searches with different values are mostly enough.",
        when: "Each time the value has changed in the game.",
    }
    UNKNOWN = "I do not know it" {
        what: "Remembers everything the game has now. After it you search for what rose, fell, changed or stayed the same.",
        why: "Values that are only shown as a bar can be found too.",
        when: "For health, fuel or anything the game does not show as a number.",
    }
    ALSO_FIXED = "Also what the game cannot change" {
        what: "Looks at the code and the fixed data of the program too. There is more to go through, and more is found that does not matter.",
        why: "Texts and constants of the game are in those parts.",
        when: "When you look for something that never changes, such as a price or a name.",
    }
    ONE_PLACE = "One place" {
        what: "Everything the manager can tell about one place in the memory of the game: what writes it, what reads it, what is around it, its code and the ways to it.",
        why: "It leads from a number to the part of the game that decides about it.",
        when: "When you found a value and want more than to change it once.",
    }
    REMEMBER = "Remember it" {
        what: "Keeps this structure as it is at this moment.",
        why: "Later you see at once which of its many values have changed, and which have not.",
        when: "Right before you do something in the game: get into a car, take a hit, spend money.",
    }
    WHAT_CHANGED = "What changed since" {
        what: "Lists the values of the remembered structure that are different now: how each is now, and how it was.",
        why: "What you did in the game is in one of these lines.",
        when: "After you did it. You can press it again and again.",
    }
    OTHER_PLACE = "Another place" {
        what: "Where another structure of the same kind begins: another car, another person, another weapon.",
        why: "What differs between two of a kind is what makes them different in the game.",
        when: "When you found two of the same kind, for example you and somebody who shoots at you.",
    }
    COMPARE_BOTH = "Compare both" {
        what: "Lists every value in which the two structures differ.",
        why: "It shows the switch that tells a player from everybody else.",
        when: "After you typed the other place.",
    }
    NAMED_BY = "Code that names it" {
        what: "Looks through all code of the game and its mods for instructions that have this place in them. Nothing is watched, and you need not play on.",
        why: "It also finds code that runs only once in an hour.",
        when: "For values at a fixed place of the program, and for functions and texts. A value that a pointer leads to is named nowhere.",
    }
    TAKE_OUT = "Switch it off" {
        what: "Writes a script that puts nothing in the place of this instruction, and opens it as a new entry. Nothing in the game changes before you add it and switch it on.",
        why: "Without the instruction that takes health or money away, nobody loses any.",
        when: "After a watch showed which instruction changes the value, and you clicked it.",
    }
    OWN_CODE = "Put your own code there" {
        what: "Writes a script that jumps to code of your own, runs what stood there after it and goes back. It opens as a new entry.",
        why: "You can change what the instruction does, and not only leave it out.",
        when: "When you know a little machine code: halve the damage, or add twice the money.",
    }
    STEPS = "Step by step" {
        what: "Waits until the game comes to this place in its code, and lists every instruction that it runs from there to the end of the function, with the registers that each one changed.",
        why: "You see which way the game took and with which numbers, and not only what could happen.",
        when: "When you found the instruction that changes a value and want to know where its number comes from.",
    }
    LOADED_MODS = "Which mods are loaded" {
        what: "Compares the plugins of your active profile with the files that the running game really has in its memory.",
        why: "A plugin that Windows or its loader refuses leaves no message, so its mod is on and does nothing.",
        when: "When a mod seems to do nothing, or after you installed one with a plugin.",
    }
    LOOK_LOADED = "Look" {
        what: "Asks Windows which files the game has loaded, and looks into the files of those that are missing. Nothing in the game is changed.",
        why: "Only the running game can tell what was loaded.",
        when: "After the menu of the game has appeared, as the loaders have done their work by then.",
    }
    A_MISSING_PLUGIN = "Not loaded" {
        what: "A plugin that the game should have loaded and has not, with what its file tells about the reason.",
        why: "Until it is loaded, nothing of its mod that needs it works.",
        when: "Install the library that it needs, get the version for your game, or switch its mod off.",
    }
    LOADED_PLUGINS = "Loaded plugins" {
        what: "The plugins that are in the memory of the game, with their mods.",
        why: "Of these you know that they run, so a fault has to be in how they are set up.",
        when: "When you want to be sure that a certain mod is there.",
    }
    FOREIGN_FILES = "From other programs" {
        what: "Files that lie outside of the folder of the game and are not a part of Windows. Most are overlays, recorders, or drivers.",
        why: "They run inside of the game as well, and some games crash with them.",
        when: "When the game crashes and no mod seems to be the cause: close the program that one is from and try again.",
    }
    FILES_OF_THE_GAME = "Other files of the game" {
        what: "The other libraries that are loaded from the folder of the game: its own, and those that mods bring.",
        why: "A mod can replace one of them, and here you see whose file is used.",
        when: "When a mod replaces a library, such as one for sound or graphics.",
    }
    CHANGED_CODE = "What mods changed" {
        what: "Compares the program of the running game with its file, and follows every jump that is new to the mod it leads to.",
        why: "It tells which mod really works in the game, and where two of them are in each other's way.",
        when: "When the game crashes or does something odd and you do not know which mod it is.",
    }
    COMPARE = "Compare" {
        what: "Reads the code of the running game and of its file. It takes a few seconds, and nothing in the game is changed.",
        why: "Mods change the code when the game starts, so only the running game can tell.",
        when: "After the game has loaded and you are in it, as some mods wait until then.",
    }
    AN_AUTHOR = "Who changed it" {
        what: "A file that the new jumps lead to, with its mod when it is from one, and how many places it changed. Click it to list the places.",
        why: "A mod that is missing here did not load, or changes no code.",
        when: "When a mod seems to do nothing, or you want to know how deep it goes.",
    }
    A_CHANGE = "A changed place" {
        what: "Where the code was changed and what stands there now. Click it to see the code around it.",
        why: "The place tells people who know the game what the mod changes.",
        when: "When you report a problem to the author of a mod.",
    }
    SIDE_BY_SIDE = "Two at one place" {
        what: "Two files changed code right beside each other. Click it to see the code there.",
        why: "Most likely both change the same thing, and one of them may not work.",
        when: "Switch one of the two mods off when the game misbehaves, and see whether that helps.",
    }
    PLACE = "The place" {
        what: "An address in hex, a place counted from the start of the program, or the name of an entry of the table.",
        why: "You can paste what a guide or another tool says.",
        when: "When a guide names an address, or after Look at this place in the menu of a row filled it in.",
    }
    MORE_SIDES = "More about the place" {
        what: "Six more questions about the place: what reads it, how it is found after a new start, and what the code there does.",
        why: "They need some knowledge of machine code, and most values are changed and held without them.",
        when: "When you write a script, or want to know how the game works.",
    }
    WHAT_WRITES = "What changes it" {
        what: "Watches the running game for up to a minute and lists each instruction that changes this place, with how often it did.",
        why: "Change that instruction, and the game stops taking your health or your money.",
        when: "When you want a script instead of holding a value. Press Watch, go back to the game and let the value change.",
    }
    WHAT_USES = "What uses it" {
        what: "The same for every instruction that reads the place or changes it. It lists more, since games look at a value far more often than they change it.",
        why: "You find where a value is shown or checked.",
        when: "When nothing that writes the place explains what happens.",
    }
    WORKS_ON = "What it works on" {
        what: "Watches one instruction for up to a minute and lists every place that it reads or changes, with the value there and where the person or car begins that the value is a part of.",
        why: "The code that takes your health away mostly takes it from everybody. Here you see who else it is for, before you switch it off.",
        when: "After What changes it gave you an instruction, and you clicked it. Then compare two of the things under What is around it, to find what tells you from the others.",
    }
    AROUND = "What is around it" {
        what: "The bytes from this place on, each read as what it most likely is: a number, a real number, a text or the address of something else.",
        why: "Health, armour and position of one person mostly stand close together.",
        when: "When you know one value of a thing and want the others.",
    }
    MANY_THINGS = "People, vehicles and the like" {
        what: "The lists that the manager knows of this version of the game. Each shows everything that is there now, one row for each, and goes on with the game.",
        why: "You need no search and no address: who is near you, what they have left and where they stand is all there.",
        when: "When you want to look at or change more than yourself, such as the cars around you or the people of a gang.",
    }
    NO_LIST = "None" {
        what: "Closes the list.",
        why: "While a list is open the game is read several times a second for it.",
        when: "When you do not need it any more.",
    }
    ONE_LIST = "A list" {
        what: "Shows everything of this kind that is there now. What has changed in the last two seconds is coloured.",
        why: "The game only keeps what is near you, so the list is as long as there is something to see.",
        when: "When you want to find one of them, or change all.",
    }
    SEARCH_THINGS = "Search the list" {
        what: "Lists only the rows that have these words in one of their columns, such as the name of a gang or of a car.",
        why: "What you give to all is then given to these alone.",
        when: "Before you change several of them at once.",
    }
    WITHIN = "How far away" {
        what: "Shows only those that are no further from you than this.",
        why: "Within five metres is mostly the one car that you stand at.",
        when: "Before you change something for all: then only those near you are changed.",
    }
    GO_THERE = "Go there" {
        what: "Puts you three metres beside this one, wherever it is. Take back puts you where you were.",
        why: "Somebody who has to be found is found at once.",
        when: "While you are on foot. In a vehicle the game goes by the place of the vehicle, and nothing happens.",
    }
    A_THING = "One of them" {
        what: "Its number in the list, which it keeps as long as it is there. The nearest stands first, and the rows stay where they are while the pointer is on them. Click it to make it the place that is asked about under One place.",
        why: "What is around it shows everything that the game keeps of it.",
        when: "When you look for something that has no column here.",
    }
    A_CELL_OF_THING = "A value" {
        what: "What stands there now. Click it to change it above the table. A dash means that the game has nothing there at the moment.",
        why: "It is changed in the game at once.",
        when: "When you want to change this one, or give its value to all.",
    }
    VALUE_OF_THING = "The value" {
        what: "Type another one and press Enter, or pick one, and the game has it at once. Take back undoes it.",
        why: "You change it by its name, without an address.",
        when: "While it is still there: somebody who has gone is left alone.",
    }
    ALL_THINGS = "The same for all of them" {
        what: "Gives this value to every row that the search shows now. Take back undoes it for all at once.",
        why: "A whole gang healthy, or all cars around you unlocked, is one click.",
        when: "After you gave one of them the value that all should have.",
    }
    LISTED = "All like it" {
        what: "Finds the list of equal records that this place is in and shows it as a table, one row for each person, car or shop, which goes on with the game. What has just changed stands out.",
        why: "From the health of one person you get to that of all of them, and see which column is what while you play.",
        when: "When you know one value of a thing of which the game has many.",
    }
    LISTED_ALL = "Every column" {
        what: "Shows the columns too that were the same in every record when the list was found.",
        why: "They tell nothing about the difference between two records, so they are left out at first.",
        when: "When you look for something that is the same for all of them now.",
    }
    A_LISTED_RECORD = "Where a record begins" {
        what: "The address of the first byte of this record. Click it to make it the place that is asked about.",
        why: "What changes it and What is around it then speak of this one thing.",
        when: "When you want to know more about one person or car of the list.",
    }
    A_LISTED_CELL = "A value of the list" {
        what: "What stands there now. Click it to type another value above the table. Coloured ones have changed in the last two seconds.",
        why: "You change one thing of the list without a search of its own.",
        when: "When you know which column it is, or want to find out: change it and look what happens in the game.",
    }
    LISTED_ALIKE = "The same for all of them" {
        what: "Puts the value that you clicked into this column of every record. Records that hold nothing but zeros are empty places in the list and stay empty. Take back, at the top of the page, undoes it.",
        why: "All people healthy or all cars whole is one click.",
        when: "After you gave one of them the value that all should have.",
    }
    KEEP_LISTED = "Into the table of the game" {
        what: "Opens the card for a new entry with the address and the kind of the value that you clicked.",
        why: "In that table a value can be held, get a key and be remembered.",
        when: "When this one value is what you were looking for.",
    }
    CODE_THERE = "Code" {
        what: "The instructions at this place and just before it, as the processor reads them.",
        why: "You see what an instruction does before you change it.",
        when: "After What changes it gave you the address of an instruction.",
    }
    WAYS = "Ways to it" {
        what: "Chains of addresses that begin at a fixed place of the program and end here. Looked for again after a new start, only those stay that still lead to the value.",
        why: "Most values are somewhere else after each start, and a way finds them again.",
        when: "When an entry shows nonsense after you started the game anew.",
    }
    OPEN_TABLE_IN = "Open the table in a memory tool" {
        what: "Writes your table to a file of its own and opens it in that program. What you change there does not come back by itself.",
        why: "You can go on there with values you found here.",
        when: "When you need something that only the other program does.",
    }
    REMEMBERED = "Remembered values" {
        what: "Keeps the values of a group as they are now under a name, and writes all of them back at once when you ask for it.",
        why: "With the group for the place it works like a teleport: remember a spot, and come back to it from anywhere.",
        when: "Before a hard mission, or for places that you visit often. They stay after the game and the manager are closed.",
    }
    REMEMBER_WHAT = "What to remember" {
        what: "The group of the table whose values are kept, with the groups below it.",
        why: "A place has three numbers, which only make sense together.",
        when: "Choose the group for the place to come back to a spot, or the one of the player for health and money.",
    }
    REMEMBER_AS = "A name for it" {
        what: "What these values are called in the list. A name that is there already gets the new values.",
        why: "You find it again among the others.",
        when: "Before you press Remember.",
    }
    REMEMBER_NOW = "Remember" {
        what: "Reads the values of the group and keeps them under the name. The game stands still for a moment, so that they belong together.",
        why: "You can put them back at any time.",
        when: "When you stand where you want to come back to.",
    }
    A_REMEMBERED = "What is remembered" {
        what: "Values that were kept together, with what they were.",
        why: "You see what Put back would write.",
        when: "When you are not sure any more which place a name stands for.",
    }
    PUT_BACK = "Put back" {
        what: "Writes all remembered values into the running game at once. When one of them is nowhere at the moment, none is written.",
        why: "You are back at that spot, or have what you had then.",
        when: "On foot for the place of the player: in a car, the car stays where it is.",
    }
    REMEMBERED_MORE = "More for these values" {
        what: "Opens a small menu: a key that puts them back while you play, and forgetting them.",
        why: "With a key you do not have to leave the game.",
        when: "For a place that you go back to again and again.",
    }
    FORGET_IT = "Forget it" {
        what: "Takes the values out of the list, together with their key. Nothing changes in the game.",
        why: "The list stays short.",
        when: "When you do not need that place any more.",
    }
    GROUP = "A group of values" {
        what: "Entries that belong together. The group is a word you give an entry when you add it, or comes with the package of the game.",
        why: "What you need in one situation stands together.",
        when: "When the table gets long, and you want to keep it in order.",
    }
    AN_ENTRY = "An entry of the table" {
        what: "The name of a value or a script. Its row shows what the game has now and what you can do with it.",
        why: "A name is easier to remember than an address.",
        when: "When you want to know what an entry is about, before you change it.",
    }
    LET_GO = "Let the game change it again" {
        what: "Stops writing the value back. It stays as it is until the game changes it.",
        why: "The game is back to normal without a new start.",
        when: "When the hard part is over, or the game acts oddly while a value is held.",
    }
    ITS_KEY = "The key of this entry" {
        what: "Switches this entry while the game is in front and this window is open, on any page.",
        why: "The badge reminds you which key does what.",
        when: "Before you go into the game, to have the keys in mind.",
    }
    STAND_STILL = "Stand still" {
        what: "Stops the whole game where it is, sound and picture too, until you press it again. It also goes on when you close this window.",
        why: "You can look around in its memory and change values in peace.",
        when: "In the middle of something that would go on without you.",
    }
    SPEED_STEP = "A speed" {
        what: "Lets time in the game pass at this speed from now on. The game goes on running while it changes.",
        why: "One click is enough, and 1 brings back the usual speed.",
        when: "Step by step: not every game stays steady at ten times its speed.",
    }
    STOP_SEARCH = "Stop" {
        what: "Ends this search. What the last finished search found stays.",
        why: "You need not wait for a search that you typed wrong.",
        when: "When it takes too long, or you want to search for something else.",
    }
    IS_NOW = "Is this now" {
        what: "Keeps only the places that have the value you typed.",
        why: "It is the quickest way down to few places when the game shows the number.",
        when: "After the value changed in the game and you typed the new one.",
    }
    ROSE = "Rose" {
        what: "Keeps only the places whose value is larger than at the search before.",
        why: "It works for bars and for everything without a number.",
        when: "After you healed, earned something or drove faster.",
    }
    FELL = "Fell" {
        what: "Keeps only the places whose value is smaller than at the search before.",
        why: "Losing a little health on purpose narrows the places down quickly.",
        when: "After you were hurt, paid for something or used something up.",
    }
    CHANGED = "Changed" {
        what: "Keeps only the places with another value than at the search before, whichever way it went.",
        why: "It helps where you do not know which way a value counts.",
        when: "After you did something, such as changing a weapon, that must change the value.",
    }
    IS_THE_SAME = "Is the same" {
        what: "Keeps only the places whose value did not change since the search before.",
        why: "It sorts out clocks, positions and everything else that never stands still.",
        when: "After you waited or walked around without touching the value you look for.",
    }
    STEP_BACK = "One step back" {
        what: "Takes the last step of the search back. The places that it threw away are there again.",
        why: "A wrong button or a wrong number does not cost you the whole search.",
        when: "When suddenly no place is left, or you pressed Rose where it fell. Up to ten steps can be taken back.",
    }
    AGAINST_FIRST = "Compare with the first search" {
        what: "Rose, Fell, Changed and Is the same then speak of the very first search, and not of the last step.",
        why: "A value that goes up and down is easily lost from step to step, but it can be compared with how it began.",
        when: "When the value is again what it was at the beginning: tick this and press Is the same.",
    }
    SEARCH_STILL = "The game stands still while it is searched" {
        what: "Stops the game for as long as the search takes, mostly less than a second, and lets it go on by itself.",
        why: "Nothing changes while it is read, so values that change all the time are found as well.",
        when: "When you look for a place, a speed or a timer.",
    }
    A_GROUP = "Values that stand together" {
        what: "Where the first of them is, and how far each is from there. Click it to see what else is in this structure.",
        why: "What belongs to one player or one car stands close together, so more of it is right beside.",
        when: "When only a few places are listed. The one that changes with the game is the right one.",
    }
    BEGIN_ANEW = "Begin anew" {
        what: "Forgets the places that are left and goes back to a first search. The table is not touched.",
        why: "A search that lost the right place cannot find it again.",
        when: "When no place is left, or you want to look for another value.",
    }
    ADD_FOUND = "Add it to the table" {
        what: "Opens the card for a new entry with this place and kind filled in. You only give it a name.",
        why: "The place is kept for the next time you play.",
        when: "When changing or holding the value did what you expected.",
    }
    A_PLACE = "A place that is left" {
        what: "A place that fits all searches so far, with the value there now. Click it to look at it in the card One place.",
        why: "Of several places, the one that follows the game is the right one.",
        when: "When few places are left and you want to tell them apart.",
    }
    WATCH = "Watch" {
        what: "Has the game stop for a moment at each use of this place, for up to a minute, and lists what used it. The game can be a little slower meanwhile.",
        why: "It shows the exact instruction that takes your health or pays your money.",
        when: "Press it, go back to the game, and do what changes the value.",
    }
    LOOK = "Look" {
        what: "Reads the place once and shows what was asked for. Nothing in the game is changed.",
        why: "It is safe to press at any time while the game runs.",
        when: "After you typed a place and chose what you want to know about it.",
    }
    LOOK_AGAIN = "Look again" {
        what: "Tries the ways that were found before and keeps those that still lead to the place you typed now.",
        why: "Chance ways are gone after one or two new starts of the game, and the real one stays.",
        when: "After you started the game anew and found the value again by searching.",
    }
    STOP_LOOKING = "Stop looking" {
        what: "Ends the watch or the look now, and shows what was found up to here.",
        why: "You do not have to wait for the full minute.",
        when: "As soon as the value has changed in the game.",
    }
    A_USE = "An instruction that uses it" {
        what: "How often it ran, where it is and what it does. Below are the registers at that moment. Click it to look at the place of the instruction.",
        why: "The one that runs just when the value changes is the one you look for.",
        when: "After a watch. Choose Code next to see what stands around it.",
    }
    A_LINE = "What stands there" {
        what: "A value or an instruction with its place. A coloured line leads to another place, and a click takes you there.",
        why: "You can walk from one structure of the game to the next.",
        when: "When you look for something that belongs to a value you know.",
    }
    A_WAY = "A way to the place" {
        what: "Begins at a fixed place of the program and follows the addresses in the brackets. Click it to add it to the table.",
        why: "An entry with a way still works after the game was started anew.",
        when: "When the way is still there after you looked again. Short ways last the longest.",
    }
    NEW_ENTRY = "A new entry" {
        what: "A value or a script for your own table of this game. It is kept with the game and not in it.",
        why: "Your table is there again the next time you play.",
        when: "When you want to keep what you found, or type in what a guide says.",
    }
    ENTRY_NAME = "Name" {
        what: "What the entry is called in the table. Commands name it by a short form of this.",
        why: "You will know in a month what it was.",
        when: "Always. An entry without a name cannot be added.",
    }
    ENTRY_GROUP = "Group" {
        what: "The heading it stands under in the table. It may stay empty, and a new word makes a new group.",
        why: "It keeps a long table readable.",
        when: "When you have more than a handful of entries.",
    }
    ENTRY_PLACE = "Place" {
        what: "Where the value is: an address in hex, a place counted from the start of the program, or a way with addresses in brackets.",
        why: "A place counted from the program, or a way, still holds after a new start.",
        when: "Take it from a search, from Ways to it, or from a guide for this version of the game.",
    }
    ENTRY_KIND = "How it is stored" {
        what: "Whether the value is a whole number, a real one, a text or bytes, and how many bytes it takes.",
        why: "With the wrong kind the value shown makes no sense.",
        when: "When the value in the table is not what the game shows, try another kind.",
    }
    IS_SCRIPT = "It is a script" {
        what: "Makes the entry a piece of code that is switched on and off, in place of a value.",
        why: "Scripts can take away a check or a cost, which no value can.",
        when: "When you have a script for exactly this version of the game.",
    }
    SCRIPT_TEXT = "The script" {
        what: "Lines in the language that memory tools share for this. What it changes is checked before anything is written, and put back when it is switched off.",
        why: "Scripts from tables of other people can be pasted here as they are, when they need nothing but such lines.",
        when: "When you write one yourself or found one in a guide.",
    }
    ADD_IT = "Add" {
        what: "Puts the entry into your table. Nothing in the game changes yet.",
        why: "It is kept from now on, also after the game ends.",
        when: "When it has a name and a place, or a script.",
    }
    CANCEL = "Cancel" {
        what: "Closes the card and forgets what you typed in it.",
        why: "The table stays as it was.",
        when: "When you opened the card by mistake.",
    }
}
