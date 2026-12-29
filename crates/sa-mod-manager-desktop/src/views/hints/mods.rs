//! What is said about the lists of mods and the details of one mod.

hints! {
    // The list of a profile before it has mods, and its head.

    IMPORT_A_MOD = "Import a mod" {
        what: "Opens the Import page. There you choose a downloaded package, and the manager reads it and says what is in it before it takes it into the library.",
        why: "A mod has to be in the library before a profile can use it.",
        when: "When you have downloaded a mod and want to play with it.",
    }
    OPEN_LIBRARY = "Open the library" {
        what: "Shows every mod that is kept for this game beside this list. Add puts one of them into the open profile.",
        why: "What was imported once does not have to be imported again for another profile.",
        when: "When this profile is new and you have imported mods before.",
    }
    ORDER = "The order of the mods" {
        what: "The mods of the open profile, from the first that loads to the last. When two of them bring the same file, the game gets the one of the mod further down. A mod that is off brings nothing.",
        why: "One list decides both what is in the game and which mod has the last word.",
        when: "When you put a set of mods together, or when two mods do not get along.",
    }
    UPDATE_ALL = "Update mods" {
        what: "Makes a plan for every mod that has a newer version, with the mods those need. You look at the plan and choose, and nothing is downloaded or replaced before you apply it.",
        why: "All new versions come in one go, and the versions you have now are kept.",
        when: "When you have time to try the game afterwards, not right before you want to play.",
    }
    CHECK_UPDATES = "Check updates" {
        what: "Asks the page or the project where a mod comes from whether there is a newer version. Only sources that you confirmed are asked, and nothing is downloaded. Mods with a newer version get a sign in the list.",
        why: "You learn of new versions of all mods without visiting each page.",
        when: "Now and then, and when a mod has a fault that its author may have repaired.",
    }
    LIST_MENU = "More for the whole list" {
        what: "Opens a menu with what concerns all mods of the profile at once: reading their files again, asking for updates, dividers and the load order.",
        why: "What is needed seldom stays out of the way and is still one click away.",
        when: "When you want to do something with the whole list and not with one mod.",
    }
    READ_FILES_AGAIN = "Read the files again" {
        what: "Forgets what the manager knows about the files of these mods and reads all of them anew. The signs for shared files and the kinds of content are worked out again. No file is changed.",
        why: "The manager does not notice when files of a mod are changed behind its back.",
        when: "After you added, changed or deleted files of a mod yourself.",
    }
    REFRESH_NAMES = "Refresh names and pictures" {
        what: "Reads the texts inside each package again, and then asks the confirmed sources for the name, the author, the summary and the picture. What you wrote yourself in the details of a mod stays.",
        why: "A list with real names and pictures is easier to find something in than one with file names.",
        when: "When mods are listed under odd names or without a picture.",
    }
    ADD_DIVIDER = "Add a divider" {
        what: "Puts a line with a name at the top of the list and lets you type the name at once. It only sorts the list for the eye and does not change what the game gets.",
        why: "A long list falls into parts such as maps, vehicles and sounds that can be folded away.",
        when: "When the list has become longer than the window.",
    }
    SOLVE_ORDER = "Solve the load order" {
        what: "Sorts the mods by all rules that are known: those of the catalog, those each author asks for, and your own. The new order is written at once and replaces the one you have. Rules that contradict each other stop it, and nothing changes.",
        why: "Rules that authors wrote into their descriptions are followed without you having to look for them.",
        when: "After you added several mods, or when you do not know which one has to load last.",
    }
    SEARCH_MODS = "Search mods" {
        what: "Shows only the mods of this profile whose name, author, summary or id contains all the words you type. Escape empties it. While it is in use, no mod can be moved.",
        why: "A few letters find a mod quicker than scrolling.",
        when: "When you know what a mod is called, or who made it.",
        keys: "Ctrl+F",
    }
    SHOW_ALL = "All" {
        what: "Shows the mods that are on and those that are off. The number says how many this profile has.",
        why: "The whole order is in view, and only then can mods be moved.",
        when: "When you are done with looking at only the mods that are on or off.",
    }
    SHOW_ON = "On" {
        what: "Shows only the mods that are in the game at the next start. The number says how many they are.",
        why: "You see what you will really play with.",
        when: "Before you start the game, or when you look for the mod that causes a problem.",
    }
    SHOW_OFF = "Off" {
        what: "Shows only the mods that are switched off. They keep their place in the order and bring nothing into the game.",
        why: "Mods that were turned off for a test are easily forgotten.",
        when: "When something is missing in the game that used to be there.",
    }
    ONLY_SHARED = "Conflicts" {
        what: "Leaves only mods in the list that share files with others: they replace files of another mod, or some of theirs are replaced. A second click shows all again.",
        why: "Only for these mods the order makes a difference, so you know where to look.",
        when: "When a mod does not show up in the game, or two of them do not fit together.",
    }
    KIND_FILTER = "Kind of content" {
        what: "Leaves only mods in the list that bring one kind of thing, such as vehicles or sounds, or that are in one of your own categories.",
        why: "You find every mod that touches the same part of the game.",
        when: "When you look for a mod by what it does and do not remember its name.",
    }
    ANY_KIND = "Any kind" {
        what: "Takes this filter off again, so that mods of every kind are in the list.",
        why: "No mod is left out because of what it brings.",
        when: "When you have seen the mods of one kind and want the whole list back.",
    }
    ONE_KIND = "Mods of this kind" {
        what: "Shows only the mods that bring files of this kind. The number says how many mods do; one mod can bring several kinds.",
        why: "Mods that change the same part of the game are the ones that get in each other's way.",
        when: "When you want to compare or switch off everything of this kind.",
    }
    MY_CATEGORIES = "My categories" {
        what: "The words that you gave to mods yourself, in their details under Notes. Each of them shows only the mods that have it.",
        why: "You can sort mods in your own way, for example by playthrough or by how well they work.",
        when: "When the kinds of content do not match how you think of your mods.",
    }
    ONE_CATEGORY = "Mods with this category" {
        what: "Shows only the mods that you put into this category of your own.",
        why: "Mods that belong together for you stand together, whatever they bring.",
        when: "When you want to see or switch a set of mods that you marked earlier.",
    }
    SHOW_ALL_MODS = "Show all mods" {
        what: "Empties the search and takes off every filter: on or off, conflicts, kind and category.",
        why: "One click brings the whole list back, wherever the filter was set.",
        when: "When the list is empty although the profile has mods.",
    }

    // The drawers at the bottom of the list.

    DRAWER_SETUP = "Game setup" {
        what: "Opens the list of programs and loaders that this game needs for mods, and what the last scan found in their logs. The numbers say how many of them are there. A second click closes it.",
        why: "Without its loader the game ignores a mod, however well it was installed.",
        when: "When no mod at all shows up in the game, or after the game was installed again.",
    }
    DRAWER_SHARED = "Shared files" {
        what: "Opens the pairs of mods that bring the same files, with the one that wins, and the files that no order can decide. A second click closes it.",
        why: "You can turn round who wins without looking for both mods in the list.",
        when: "When a mod replaces something of another one that you would rather keep.",
    }
    DRAWER_FOLDERS = "Folders" {
        what: "Opens the folders of each mod in this profile. One of them can be left out, or sent to another place in the game. The mod itself and other profiles stay as they are.",
        why: "You can use a part of a mod without changing the mod.",
        when: "When a mod brings one folder too many, or one that belongs elsewhere in this game.",
    }
    DRAWER_PROFILE = "Profile" {
        what: "Opens what concerns the profile as a whole: copying, renaming, deleting, comparing and passing it on, and how it starts the game. A second click closes it.",
        why: "A profile can be tried out as a copy, so the one that works stays untouched.",
        when: "Before you change many mods at once, or when the game needs extra options at the start.",
    }

    // The game's setup and the last scan.

    SETUP_THERE = "Game setup" {
        what: "Each line is a program or a loader that mods of this game build on. A tick means that its file is in place, and a cross that it is missing. Rest on a line to see where it belongs.",
        why: "You see whether something is missing before you look for the fault in a mod.",
        when: "After an update or a new installation of the game, which can take loaders away.",
    }
    SETUP_LINE = "Program or loader" {
        what: "The manager looks for this one file and says whether it is there. It is only a check: nothing is installed or changed from this line.",
        why: "With the exact place you can compare the folder with the instructions of the loader.",
        when: "When it is marked as missing and you want to know which file is meant.",
    }
    GAME_FOUND = "The game in this folder" {
        what: "The game that was recognized in the open folder. Its package names no loader that would have to be there, so there is nothing to check.",
        why: "You can be sure that the folder is the right one.",
        when: "When you have the game more than once and want to know which one is open.",
    }
    GAME_VARIANT = "A way to start it" {
        what: "One of the program files that this game can be started with, as they were found in the folder. The profile or the Play page says which one is used.",
        why: "Mods are often made for only one of them.",
        when: "When a mod asks for a certain edition or version of the game.",
    }
    LAST_SCAN = "Last scan" {
        what: "What the manager found when it last read the mods, the scripts and the log of the loader. A coloured line is something to look at, and a click on it opens the page about it.",
        why: "Loaders and scripts write their errors into files that are easily overlooked.",
        when: "After you played, when something did not work as it should.",
    }
    LOADER_FOUND = "The last run of the loader" {
        what: "What the program that loads mods into the game wrote into its log at the last start of the game. If it warned of something, a click opens its page, which goes through the warnings one by one.",
        why: "A mod that the loader could not load is named in its log and nowhere else.",
        when: "When a mod in the folder of the loader does nothing.",
    }
    SCRIPTS_FOUND = "The scripts" {
        what: "Whether something is wrong with the scripts of the game: errors they wrote, or something they need that is missing. If so, a click opens the Content page at the scripts.",
        why: "One script that lacks its helper can take others down with it.",
        when: "When a key or a menu of a mod does not react.",
    }
    STRAY_FOUND = "Files that belong to no mod" {
        what: "How many files lie in the folder of the game that neither the game nor a mod of this profile brought. If there are some, a click opens the Play page, where they are listed.",
        why: "Leftovers of mods that were copied in by hand can disturb everything else.",
        when: "When the game behaves as if a mod were there that you do not have.",
    }

    // The pairs of mods that share files.

    SHOW_PAIRS = "Show pairs" {
        what: "Reads the files of all mods that are on and lists which mods share files and who wins. The list does not follow later changes by itself; click again for a new one. Nothing is changed by looking.",
        why: "You see who takes files from whom, and can turn it round with the button in front of a pair.",
        when: "When two mods do not work together, or before you decide which one should load last.",
    }
    STEP_TARGETS = "Places that several mods want to write by hand" {
        what: "Some mods ask you to write something into archives of the game with another program. Here more than one of them names the same place, and the order of the mods cannot decide. You choose in the details of a mod, under By hand.",
        why: "Only one of them can stay in that place, and the last one written is the one that counts.",
        when: "Before you carry out such steps, so that you write each place only once.",
    }
    STEP_OVER_COPY = "Files that are copied and written by hand" {
        what: "One mod brings these files as copies, and the steps of another write the same files with another program. Whatever is done last replaces the other, whichever mod stands further down.",
        why: "The order of the list has no say here, so it has to be your decision.",
        when: "When a step you carried out has no effect, or a file is not the one you expect.",
    }
    ONCE_BEFORE = "Files that are put in place once" {
        what: "These files are loaded before the game, such as a loader, and more than one mod brings them. A start never copies them. They are installed once, from one of the mods.",
        why: "Two versions of the same loader cannot be there at the same time.",
        when: "When you install such a loader, or it is not the version that a mod asks for.",
    }
    UNDECIDED_FILE = "A file that the order cannot decide" {
        what: "The file, and in brackets the mods that bring or write it. If you made a choice, it stands behind the word apply.",
        why: "It names everyone who has a claim on this file.",
        when: "When you decide between the mods with the buttons below it.",
    }
    USE_PROVIDER = "Use" {
        what: "Notes in the profile that this file is to come from the mod named below. It is a note for you and for the checks: the manager does not copy or install the file because of it.",
        why: "The check before a start does not ask about this file any more.",
        when: "When you know which of the mods this file should come from.",
    }
    CLEAR_CHOICE = "clear" {
        what: "Forgets which mod you chose for this file. No file is touched, and the file counts as undecided again.",
        why: "A choice from earlier does not stay behind when the mods have changed.",
        when: "When you chose the wrong mod, or removed the one you had chosen.",
    }
    NO_PAIRS = "No conflicting file pairs in this profile" {
        what: "No mod that is on takes a file from another one because of its place. For these mods the order makes no difference to their files.",
        why: "You can rule out the order as the reason of a problem.",
        when: "When you check a profile after adding mods.",
    }
    PREFER = "Prefer" {
        what: "Moves the mod that loses now to right below the one that wins, so its files count instead. The order is written at once, with a rule that keeps it. If the rule contradicts another one, nothing is changed.",
        why: "One click turns the result round, without dragging in a long list.",
        when: "When the wrong one of two mods is to be seen in the game.",
    }
    PAIR = "Who wins between two mods" {
        what: "The first mod loads later and wins: of the files that both bring, the game gets its version. The number says how many files that concerns.",
        why: "It shows at once whether one file or half of a mod is at stake.",
        when: "When you decide whether the winner is the right one.",
    }
    MORE_PAIRS = "More pairs" {
        what: "The list here ends after the first pairs. The command in this line prints all of them in a console window.",
        why: "A profile with many mods can have dozens of pairs, and the window stays readable.",
        when: "When the pair you look for is not in the list.",
    }

    // Single folders of a mod, for one profile.

    ONE_PROFILE_ONLY = "Folders for this profile only" {
        what: "What you change here is written into the open profile and nowhere else. The mod in the library keeps its own places, and other profiles go on using those.",
        why: "Two profiles can use the same mod in two different ways.",
        when: "When a mod fits one of your profiles only in part.",
    }
    MODS_FOLDERS = "Folders of one mod" {
        what: "A click opens the folders of this mod, with the place in the game where each of them goes. The number says how many it has.",
        why: "A mod with several parts often has a folder for each of them.",
        when: "When you want to leave out one part of this mod.",
    }
    USE_FOLDER = "Use this folder" {
        what: "Ticked, the files of this folder go into the game when this profile starts. Without the tick they are left out. It is written into the profile at once.",
        why: "You leave out one part and keep the rest of the mod.",
        when: "When a mod brings something extra that you do not want, or that another mod does better.",
    }
    FOLDER_SOURCE = "The folder in the mod" {
        what: "The folder or file inside the mod, and behind the arrow the place it goes to in the folder of the game.",
        why: "You can tell the parts of the mod apart.",
        when: "When you look for the folder that you want to leave out or send elsewhere.",
    }
    FOLDER_TARGET = "The place in the game" {
        what: "Where the files of this folder go, seen from the folder of the game. You can type another place inside that folder. It counts only after a click on Retarget.",
        why: "A mod that was packed for another layout can still find its place.",
        when: "When the files of a mod end up in the wrong folder of the game.",
    }
    RETARGET = "Retarget" {
        what: "Writes the place that is typed beside it into this profile. From the next start the files of this folder go there. Places outside the folder of the game are refused.",
        why: "The mod does not have to be packed again.",
        when: "After you typed another place for this folder.",
    }

    // One mod in the list.

    ROW = "One mod" {
        what: "A mod of this profile. A double click opens its details, a right click shows what can be done with it, and the row can be dragged to another place. A coloured bar and a pencil stand for your own colour and note.",
        why: "Everything about one mod starts from its row.",
        when: "When you want to read about this mod, change its place or take it out.",
    }
    GRIP = "Drag to another place" {
        what: "Take hold here, or anywhere on the row, and drop the mod between two others. Further down means that it loads later and wins files that it shares with those above. The order is written when you let go.",
        why: "You see the mods around the new place while you choose it.",
        when: "When the new place is in view. For a far one, type its number instead.",
    }
    SWITCH = "On in this profile" {
        what: "Takes the mod into the game or leaves it out. It is written at once and counts from the next start. Nothing is deleted, the mod keeps its place, and other profiles keep their own switch.",
        why: "You can do without a mod for a while and bring it back with one click.",
        when: "When you look for the mod that causes a problem, or want to play without this one.",
        keys: "Space",
    }
    RANK = "Place in the order" {
        what: "The number of this mod in the order. Mods load from 1 downwards, and of two mods with the same file the one with the higher number wins. A click lets you type another number.",
        why: "It tells at a glance which of two mods has the last word.",
        when: "When you compare two mods, or want to send one far up or down.",
    }
    RANK_TYPED = "New place in the order" {
        what: "Type the number that the mod should have and press Enter. The mods in between move by one. If you leave the field without Enter, everything stays as it was.",
        why: "A mod gets from one end of a long list to the other in a moment.",
        when: "When the new place is too far away to drag the mod there.",
    }
    MOVE_UP = "Move up" {
        what: "The mod changes places with the one above it and loads earlier. If both bring the same file, the other mod now wins it. The order is written at once.",
        why: "One step at a time is exact and easy to take back with Move down.",
        when: "When this mod replaces something of its neighbour that should stay.",
        keys: "Alt+Up",
    }
    MOVE_DOWN = "Move down" {
        what: "The mod changes places with the one below it and loads later. If both bring the same file, this mod now wins it. The order is written at once.",
        why: "It gives a mod the last word over just one other.",
        when: "When its neighbour below replaces something that this mod should decide.",
        keys: "Alt+Down",
    }
    TO_TOP = "Move to the top" {
        what: "Makes this mod the first that loads. Every other mod wins over it where they share files, so it only brings what nobody else does.",
        why: "It suits a base that others are meant to build on.",
        when: "With large packages that smaller mods are supposed to change.",
    }
    TO_BOTTOM = "Move to the bottom" {
        what: "Makes this mod the last that loads. It wins every file that it shares with another mod.",
        why: "Nothing in the list can replace its files any more, unless a rule of yours says so.",
        when: "With patches and small changes that should be seen in any case.",
    }
    ROW_MENU = "What can be done with this mod" {
        what: "Opens a menu for this mod: its details, its files, its conflicts, its place in the order, and taking it out of the profile. A right click on the row opens the same.",
        why: "All of it can be reached without knowing where on the row to click.",
        when: "When you want to do more with a mod than switch it on or off.",
    }
    DETAILS = "Details\u{2026}" {
        what: "Opens everything that is known about this mod: what it brings, where it goes, its conflicts, readmes, versions, and your own notes.",
        why: "Questions about one mod are answered in one place.",
        when: "Before you turn on a mod that you do not know, or when it does not work.",
    }
    SHOW_FILES = "Show its files" {
        what: "Opens the Content page with only the files of this mod in its list. Nothing is changed.",
        why: "You see what this mod does to the game, sorted by kind.",
        when: "When you want to know exactly what a mod replaces or adds.",
    }
    SHOW_CONFLICTS = "Show its conflicts" {
        what: "Opens the Content page with only those files of this mod that another mod brings as well.",
        why: "You see file by file who wins, and can decide otherwise there.",
        when: "When the row has an arrow with a number, and you want to know which files it means.",
    }
    REMOVE_FROM_PROFILE = "Remove from the profile\u{2026}" {
        what: "Takes the mod out of this profile after asking you. Its place in the order is lost. It stays in the library and in other profiles, and none of its files are deleted.",
        why: "The list keeps only what this profile is about.",
        when: "When you do not want this mod here any more. To do without it for a while, switch it off.",
    }

    // The signs of a mod.

    NOT_FOR_THIS_GAME = "Does not fit the installed game" {
        what: "What is known about this mod says that it was made for other versions of the game. Before a start the manager warns of it; it stops the start only if you confirmed a rule that says so.",
        why: "A mod for another version is a frequent reason for a crash at the start.",
        when: "Before you turn the mod on: look for a version of it that fits your game.",
    }
    NEWER_VERSION = "There is a newer version" {
        what: "The source of this mod offers a later version than the one you have. Nothing was downloaded yet. The details of the mod have a button for the update.",
        why: "New versions often repair faults, but they can also change how a mod plays.",
        when: "When this mod gives you trouble, or you like to have the latest.",
    }
    NEEDED_NEWER = "Something it needs has a newer version" {
        what: "This mod relies on others, and for some of those a later version is out. The number says for how many.",
        why: "A mod can fail only because something below it is too old.",
        when: "When this mod stopped working after you updated it.",
    }
    LOSES = "Others replace its files" {
        what: "Other mods bring the same files and win, mostly because they stand further down. The number counts the files that do not get into the game. Orange means a part of the mod, red means that nothing of it is left.",
        why: "It explains why a mod that is on is not to be seen in the game.",
        when: "When this mod should win: move it below the others, or look at its conflicts first.",
    }
    WINS = "It replaces files of others" {
        what: "This mod brings files that others bring too, and its version is the one that the game gets, mostly because it stands further down. The number counts these files.",
        why: "You know whose doing it is when something of another mod looks different.",
        when: "When another mod misses something: this one may have taken it.",
    }
    KIND = "A kind of content" {
        what: "What this mod brings, told from its files. The kinds with most files are named first. This is read only for mods that are on.",
        why: "You see what a mod is about without knowing its name.",
        when: "When you look for the mod that changes a certain part of the game.",
    }
    MORE_KINDS = "More kinds of content" {
        what: "The mod brings more kinds than there is room for in the row. The number says how many are not named here.",
        why: "Nothing that a mod touches stays hidden.",
        when: "When you want to know all that a large package changes.",
    }

    // The dividers of the list.

    DIVIDER = "A divider" {
        what: "A name that you put over a part of the list. It belongs to this profile, reaches down to the next divider, and has no effect on the game or on who wins.",
        why: "The parts of a long list are found by their names.",
        when: "When you sort a long list into groups.",
    }
    PART_ON = "Mods under this divider" {
        what: "How many mods of this part are switched on, out of all that stand between this divider and the next one.",
        why: "You see whether a part is in use, even while it is folded away.",
        when: "When you turned a group of mods off and on again, to see that none was forgotten.",
    }
    UNFOLD_PART = "Show the mods of this part" {
        what: "Opens this part of the list again, so that its mods can be seen, switched and moved.",
        why: "Folded mods are easily forgotten, although they count as before.",
        when: "When you look for a mod and it is not in the list.",
    }
    FOLD_PART = "Fold this part away" {
        what: "Hides the mods between this divider and the next. They stay on and keep their places. The next time the manager is opened, all parts are open again.",
        why: "The list gets short enough to work on the rest of it.",
        when: "When a part is finished and you do not want to scroll past it.",
    }
    RENAME_DIVIDER = "Rename the divider" {
        what: "Turns the name into a field. Enter or the tick beside it keeps what you typed.",
        why: "A good name says what the mods below have in common.",
        when: "When you have moved other mods under it.",
    }
    DIVIDER_NAME = "Name of the divider" {
        what: "Type how this part of the list is to be called, and press Enter. The name is only seen in this list.",
        why: "Any words that help you are allowed.",
        when: "Right after you added a divider, or when its part has changed.",
    }
    KEEP_NAME = "Keep this name" {
        what: "Writes the typed name into the profile and closes the field.",
        why: "It is the way without the keyboard. Enter does the same.",
        when: "When the name is as you want it.",
    }
    DIVIDER_UP = "Move the divider up" {
        what: "Moves the line past the mod above it, which then belongs to this part. The mods themselves do not change their places.",
        why: "You decide where a part begins without touching the load order.",
        when: "When the mod right above the line belongs to it as well.",
    }
    DIVIDER_DOWN = "Move the divider down" {
        what: "Moves the line past the mod below it, which then belongs to the part above. The mods themselves stay where they are.",
        why: "The part gets smaller, and the order of the game stays the same.",
        when: "When the first mod under the line does not belong there.",
    }
    REMOVE_DIVIDER = "Remove the divider" {
        what: "Takes the line and its name out of the list at once, without a question. The mods below it stay, and so does their order.",
        why: "Lines that mean nothing any more only make the list longer.",
        when: "When a part is empty, or you want to sort the list in another way.",
    }

    // The sheet of one mod: its tabs and its Overview.

    ITS_PAGE = "Its page" {
        what: "Opens the web page where this mod is offered, in your browser. The address stands below. The manager itself does not need the page to be open.",
        why: "Comments of other players and the notes of the author are there.",
        when: "When the texts of the mod do not answer your question, or you want to fetch another version by hand.",
    }
    TAB_OVERVIEW = "Overview" {
        what: "What this mod is: its description, the kinds of files it brings, whether a newer version is out, and where it is kept on the disk.",
        why: "It answers the first questions about a mod on one page.",
        when: "When you do not remember what a mod is for.",
    }
    TAB_FILES = "Files" {
        what: "Every file of this mod by its folders, with its kind and its size, and a search over them. The number says how many files there are.",
        why: "You see exactly what is in it.",
        when: "When you look for a certain file, or want to know what makes a mod so large.",
    }
    TAB_CONFLICTS = "Conflicts" {
        what: "The files that this mod shares with other mods that are on, and who wins each of them. The number says how many there are.",
        why: "You can keep single values of this mod even where another one wins.",
        when: "When this mod has no effect in the game, or only a part of it is to be seen.",
    }
    TAB_ROOTS = "Where it goes" {
        what: "The folders of this mod, each with the place in the game that it goes to. A folder can be left out or sent elsewhere. The number says how many there are.",
        why: "A mod whose files are in the wrong place does nothing in the game.",
        when: "When a package was not recognized well, or a mod does not show up in the game.",
    }
    TAB_STEPS = "By hand" {
        what: "What the manager does not do for this mod: files that belong into an archive of the game, or that have to be put in their place with another program.",
        why: "The mod is complete only when these steps are done.",
        when: "Right after you imported a mod that has this page.",
    }
    TAB_README = "Readme" {
        what: "The texts that came with this mod, with the links in them, and what its author says it does not go with.",
        why: "Keys, settings and known problems are mostly written there.",
        when: "Before you play with a mod for the first time.",
    }
    TAB_VERSIONS = "Versions" {
        what: "The versions of this mod that were kept when it was updated or imported again, with a way back to each of them.",
        why: "An update that makes things worse can be taken back.",
        when: "When a mod worked until it was updated.",
    }
    TAB_NOTES = "Notes" {
        what: "What you keep about this mod yourself: a colour for the list, categories, and a note. The lines that the import wrote down are there as well.",
        why: "You still know in a year why you chose a mod or changed something in it.",
        when: "When you found something out about a mod that is worth remembering.",
    }
    UPDATE_KNOWN = "Updates for this mod" {
        what: "What the last check found out about newer versions of this mod or of the mods it needs. The version you have stays in use until an update is applied.",
        why: "You know of it without looking at the page of the mod.",
        when: "When you decide whether to update now or to finish playing first.",
    }
    UPDATE_MOD = "Update\u{2026}" {
        what: "Makes a plan for the new version of this mod and of the mods that it needs. You read what would change and then decide. Nothing is replaced before you apply the plan.",
        why: "Only this mod is touched, and its present version is kept as a way back.",
        when: "When this one mod has a fault that the new version repairs.",
    }
    MOD_PICTURE = "The picture of this mod" {
        what: "The picture that its package or its page has. A small copy of it stands in the lists.",
        why: "A picture is recognized quicker than a name.",
        when: "When you compare several mods that change the same thing.",
    }
    READ_AGAIN = "Read again" {
        what: "Reads the package and the texts of this mod again, and asks its page for the name, the description and a picture. What you wrote about it yourself stays and is shown first.",
        why: "A mod that was imported without internet gets its description later.",
        when: "When the name, the text or the picture is missing or old.",
    }
    NAME_ORIGIN = "Where its name comes from" {
        what: "Says who gave this mod the name you see: you, its page, its package, its texts, the import, or its folder.",
        why: "A name made from a folder is often only the name of a downloaded file.",
        when: "When a name looks odd: you can write a better one at the bottom of this page.",
    }
    ITS_PICTURE = "Its picture" {
        what: "Opens a picture that came in the package, in the program that Windows uses for pictures.",
        why: "It is shown in full size, which this page has no room for.",
        when: "When you want to see what the mod is supposed to look like in the game.",
    }
    ITS_VERSIONS = "Its versions" {
        what: "Where new versions of this mod come out, and which versions of the game it is made for. Both can be read from its texts, and you decide whether they are right.",
        why: "The manager can then tell you about updates and about mods that do not fit.",
        when: "Once for each new mod, right after you imported it.",
    }
    UPDATES_FROM = "Updates" {
        what: "The page or project that is asked when the manager looks for a newer version of this mod. A place that was only found in its texts is not asked before you confirm it.",
        why: "A wrong address would offer you the files of another mod.",
        when: "When a mod is never reported as out of date although you know that it is.",
    }
    FIND_SOURCE = "Look in its texts" {
        what: "Searches the texts of the mod for a link to a page that the manager can ask for new versions. What it finds is only a suggestion, which you confirm or leave.",
        why: "You do not have to look for the address yourself.",
        when: "When it is not known where new versions of this mod come out.",
    }
    CONFIRM_SOURCE = "It is right" {
        what: "Confirms that this is the page of this mod. From now on it is asked whenever you check for updates.",
        why: "Only confirmed pages are asked, so that a wrong link cannot replace the mod.",
        when: "After you opened the page and saw that it is about this mod.",
    }
    COPY_PAGE = "Copy the address of its page" {
        what: "Puts the web address of this mod into the clipboard.",
        why: "You can paste it into a message or into your own notes.",
        when: "When you want to tell somebody about this mod.",
    }
    MADE_FOR = "Made for" {
        what: "The versions of the game that this mod is said to work with. If yours is not among them, the manager warns before a start. What was only read from texts never stops a start.",
        why: "Many mods work with one version of the game only, and crash with another.",
        when: "When the game does not start with this mod, or before you turn it on.",
    }
    FIND_GAME_VERSIONS = "Look in its texts" {
        what: "Searches the texts of the mod for the versions of the game they name, and writes them down here. They lead to a warning and to nothing more.",
        why: "You are warned before a start and not by a crash.",
        when: "When it is not known which version of the game this mod needs.",
    }
    FORGET_GAME_VERSIONS = "Forget" {
        what: "Deletes what is written down here about the versions of the game. The mod itself is not changed, and the texts can be searched again at any time.",
        why: "A statement that was read wrongly no longer warns you.",
        when: "When you know that the mod works with your game although the manager warns.",
    }
    WHERE_KEPT = "Where it is kept" {
        what: "The places on your disk that belong to this mod. The buttons beside each of them copy the path or show it in the file browser.",
        why: "You find the files of the mod without searching the disk.",
        when: "When you want to look at its files with another program, or make a copy of them.",
    }
    KEPT_PACKAGE = "Package" {
        what: "The archive or the folder that this mod was imported from. It may be gone by now if you deleted or moved it.",
        why: "It tells which download this mod came from.",
        when: "When you want to import it again, or check which file you downloaded.",
    }
    KEPT_FILES = "Files" {
        what: "The folder with the unpacked files of the mod. The files that go into the game are taken from here at every start.",
        why: "A change to a file in this folder counts from the next start on.",
        when: "When you want to change a setting in a file of the mod.",
    }
    KEPT_SETTINGS = "Settings" {
        what: "The file in which the manager keeps what it knows about this mod: where its files go, its source and its versions.",
        why: "It can be read, compared and saved like any other text.",
        when: "When you want to see exactly what is stored, or somebody who helps you asks for it.",
    }
    OWN_TEXTS = "Your own name and texts" {
        what: "Opens fields for a name, a line and a description of your own. They are shown everywhere in place of what was read. The files of the mod stay as they are.",
        why: "Mods with file names for names become easy to tell apart.",
        when: "When the name or the text of a mod does not tell you anything.",
    }
    OWN_NAME = "Name" {
        what: "The name that you give this mod. It is shown in every list. Left empty, the name that was read is used.",
        why: "The lists and the search find it under the word you think of.",
        when: "When the mod is called after a file or in another language.",
    }
    OWN_LINE = "In one line" {
        what: "What the mod does, in one line of your own. It stands below the name in the lists. Left empty, the line that was read is used.",
        why: "One line is enough to tell similar mods apart.",
        when: "When several mods have almost the same name.",
    }
    OWN_DESCRIPTION = "Description" {
        what: "A longer text of your own about this mod, shown on this page. Left empty, the text that was read is used.",
        why: "You can translate it, or shorten it to what matters to you.",
        when: "When the mod came without a text, or with one that is hard to read.",
    }
    SAVE_TEXTS = "Save" {
        what: "Keeps the name, the line and the description as they are typed above. An empty field brings back what was read from the mod.",
        why: "Nothing you typed is used before you want it.",
        when: "After you changed one of the three fields. Closing the sheet without it drops the change.",
    }

    // The files of a mod.

    BROUGHT = "What it brings" {
        what: "The files of this mod, sorted by what they are for in the game. A click on a kind lists its files.",
        why: "You see what a mod changes even when nobody describes it.",
        when: "Before you turn on a mod that you do not know.",
    }
    HOW_LARGE = "How many files" {
        what: "How many files are meant here, and how much room they take on the disk.",
        why: "It shows whether a mod is a small change or a large package.",
        when: "When the disk fills up, or a start takes long because many files are put in place.",
    }
    KIND_OF_FILES = "Files of one kind" {
        what: "How many files of this mod are of this kind. A click lists only these, and in the list a second click shows all files again.",
        why: "You skip everything that you are not looking for.",
        when: "When you want to know which vehicles, sounds or scripts a mod changes.",
    }
    NOT_COPIED = "Not copied" {
        what: "Files that do not get into the game, because no place under Where it goes takes them in. They stay in the library. Texts and pictures of the package are often among them.",
        why: "If files that the mod needs are listed here, you know why it does not work.",
        when: "When a mod does nothing: look here first.",
    }
    SEARCH_FILES = "Search files" {
        what: "Shows only files with these words in their path, that is, in the names of their folders or their own. Escape empties the field.",
        why: "A file among thousands is found in a moment.",
        when: "When a text or an error message names a file.",
    }
    OPEN_FOLDER = "Open the folder" {
        what: "Opens the folder with the files of this mod in the file browser of Windows.",
        why: "You can look at them or change them with other programs.",
        when: "When you want to edit a file of the mod. Let the manager read the files again afterwards.",
    }
    FOLDER_OF_FILES = "A folder of the mod" {
        what: "The files below this line are in this folder. The number behind its name counts them, and at the right is how much room they take.",
        why: "The way a mod is laid out often tells how it is meant to be used.",
        when: "When you look for the part of a mod that takes the most room.",
    }
    FILE_OF_MOD = "A file of the mod" {
        what: "One file with its kind and its size. A click copies its path inside the mod. A file whose kind says that it is not copied stays out of the game.",
        why: "You can paste the path where a program or a person asks for it.",
        when: "When you want to compare the file with one that an error message names.",
    }

    // The conflicts of a mod.

    NOTHING_IN_THE_WAY = "Nothing in the way" {
        what: "No other mod that is on has a file of this one, so all of it gets into the game wherever it stands in the order.",
        why: "If the mod does not work, something else is the reason.",
        when: "When you check a mod after adding others.",
    }
    SHARED_COUNT = "Shared files" {
        what: "How many files of this mod another mod that is on brings as well. Of each such file only one version can be in the game.",
        why: "It shows how much of this mod depends on the order.",
        when: "When you wonder whether two mods can be used together.",
    }
    WON_COUNT = "Won by this mod" {
        what: "How many of the shared files the game gets from this mod.",
        why: "So much of the other mods is replaced by this one.",
        when: "When something of another mod is missing in the game.",
    }
    LOST_COUNT = "Won by another" {
        what: "How many of the shared files the game gets from another mod. This mod's version of them is not used.",
        why: "So much of this mod you will not see.",
        when: "When this mod seems to work only in part.",
    }
    UNDECIDED_COUNT = "Not decided" {
        what: "How many shared files nobody wins, because your own choices for them leave every mod out. Such a file is not copied at all.",
        why: "The game then uses its own file, which is rarely what you want.",
        when: "When it is not 0: look at the choices for these files on the Content page.",
    }
    SHARED_LIST = "The files" {
        what: "Every shared file with its folder and the mod that wins it. Where another mod wins, you can compare the two or keep the values of this one.",
        why: "You do not have to give up a whole mod because of one file.",
        when: "When you want both mods and only a few files stand between them.",
    }
    SHARED_FILE = "A shared file" {
        what: "A tick means that this mod wins the file, and a warning sign that another one does or that nobody does. An eye that is struck out marks files of the game itself, and texts that the game never reads.",
        why: "The colour alone tells which lines need a look.",
        when: "When you go through the files of two mods that do not get along.",
    }
    KEEP_FILE = "Keep mine" {
        what: "Writes down the values in which this mod's file differs. At every start they are put into the winner's file. The files of both mods stay as they are, and the Play page can take it back under Profile patches.",
        why: "You get the best of both mods in one file.",
        when: "When the other mod should win the file and this one only changes a few settings in it.",
    }
    COMPARE = "Compare" {
        what: "Shows above this list which values the two mods set differently in this file. It works for files made of lines of text and changes nothing.",
        why: "You see whether the difference matters at all.",
        when: "Before you decide who should win the file.",
    }
    COMPARED = "Two versions of one file" {
        what: "The lines that both mods set in this file, but to different values: first what the game gets now, then what this mod would set.",
        why: "You decide line by line and not for the whole file.",
        when: "When two mods change the same file for different reasons.",
    }
    VALUE_LINE = "A value that differs" {
        what: "One setting that both mods write. Now is the value of the mod that wins, and the other one is what this mod brings.",
        why: "It names the exact spot where the two disagree.",
        when: "When you want to keep just this value of this mod.",
    }
    KEEP_LINE = "Keep mine" {
        what: "Puts only this one value of this mod into the winner's file, at every start of this profile. The Play page can take it back under Profile patches.",
        why: "Everything else in the file stays as the winner wants it.",
        when: "When a single number or switch of this mod is what you are after.",
    }
    CLOSE_COMPARISON = "Close the comparison" {
        what: "Puts the comparison of the two files away. What you kept from it stays kept.",
        why: "The list of the files moves up again.",
        when: "When you have decided about this file.",
    }

    // Some files of a mod, taken over into one of your own.

    TAKE_SOME = "Take only some of its files" {
        what: "Opens a list of the files that this mod brings. For those you tick, the manager puts a command together that makes a new mod of only them. This mod is not changed.",
        why: "You get the one car or sound you want without the rest of a large package.",
        when: "When a mod is too much as a whole, but has something in it that you like.",
    }
    TAKE_FILE = "Take this file" {
        what: "Ticked files go into the command below. A tick by itself changes nothing. The ticks are kept until the manager is closed.",
        why: "You choose file by file.",
        when: "When you know which files belong to the thing you want.",
    }
    COPY_PART = "Copy the part of the command for this file" {
        what: "Puts only the piece of the command that takes this file from this mod into the clipboard.",
        why: "You can add it to a command that takes files from several mods.",
        when: "When your own mod is to be made of parts of different mods.",
    }
    LEAVE_OUT = "Leave out" {
        what: "Patterns for files that are not to be taken, with commas between them, such as *.txt. They go into the command as well.",
        why: "One word leaves out many files that you do not need.",
        when: "When a ticked folder has texts or pictures in it that the game does not use.",
    }
    COPY_COMMAND = "Copy the command" {
        what: "Puts the command for all ticked files into the clipboard. In a console, write the name of the manager's program before it and a new folder in place of <output-dir>. Nothing happens before you run it.",
        why: "The command can be kept and run again after the mod was updated.",
        when: "When all files that you want are ticked.",
    }
    TICK_NONE = "Tick none" {
        what: "Takes the ticks off all files of this list.",
        why: "Ticks further down in a long list are not overlooked.",
        when: "When you want to begin again with other files.",
    }

    // What you keep about a mod yourself.

    COLOUR = "Colour in the list" {
        what: "The colour of the small bar at the left end of this mod in the list. It has no effect on the game.",
        why: "Mods that belong together are seen at once.",
        when: "When you sort your mods by how they work, who made them, or what you want to try.",
    }
    COLOUR_MARK = "One colour" {
        what: "Gives the mod this colour in the list. A click on the colour it has already takes it away again.",
        why: "What a colour stands for is up to you.",
        when: "When you want to find this mod again without reading names.",
    }
    CATEGORIES = "Categories" {
        what: "Words of your own that you give to mods. They are the same for all profiles, and the list of mods can be filtered by them.",
        why: "You find a group of mods whatever they are called and wherever they stand.",
        when: "When you have more mods than you can keep in your head.",
    }
    HAS_CATEGORY = "One of your categories" {
        what: "A click puts the mod into this category or takes it out. A category that no mod has any more goes away by itself.",
        why: "A category is written once and used for many mods.",
        when: "When another mod belongs to a group that you made before.",
    }
    NEW_CATEGORY = "A new category" {
        what: "Type a word for the new category. Enter or Add gives it to this mod, and it is then offered for the other mods as well.",
        why: "The words are yours: a place, a playthrough, a state such as tested.",
        when: "When none of the categories you have fits.",
    }
    ADD_CATEGORY = "Add" {
        what: "Makes the category that is typed beside it and puts this mod into it.",
        why: "It does the same as the Enter key.",
        when: "When you have typed the word.",
    }
    NOTE = "Note" {
        what: "A text of your own about this mod. A pencil in the list shows that there is one. It is saved with Save, and also when you close this sheet.",
        why: "Settings you changed and faults you found are not forgotten.",
        when: "When you try something out that you may want to take back later.",
    }
    SAVE_NOTE = "Save" {
        what: "Keeps the note as it is typed now. It can only be clicked when something in it has changed.",
        why: "You can go on writing without fear of losing what is there.",
        when: "In the middle of a longer note.",
    }
    IMPORT_NOTES = "What the import wrote down" {
        what: "Opens the lines that the manager wrote when it imported this mod: what it recognized, what it left out, and why.",
        why: "Decisions that were made for you can be checked.",
        when: "When files are missing, or a mod went to another place than you expected.",
    }

    // The texts of a mod.

    NOT_WITH = "What it does not go with" {
        what: "Other mods that the author names as a problem, found in the texts of this mod. If one of them is on as well, you are warned before a start. Nothing is switched off for you.",
        why: "The author knows best what his mod cannot stand.",
        when: "Before you use this mod together with others of the same kind.",
    }
    IN_ITS_TEXTS = "In the words of its author" {
        what: "What was read from the texts of this mod. The sentence it comes from stands below, so that you can judge whether it was understood rightly.",
        why: "Texts are read by rules, and rules can misunderstand a sentence.",
        when: "When a warning or an order does not seem to make sense.",
    }
    TEXTS = "Texts" {
        what: "The readme files and other texts of the package would be listed here.",
        why: "You know that nothing was overlooked: there is no text to read.",
        when: "When you look for instructions: the page of the mod may have them.",
    }
    ONE_TEXT = "A text of the mod" {
        what: "A text file that came in the package, shown as its author wrote it. It can be marked and copied, and is not changed here.",
        why: "You do not have to unpack the archive to read it.",
        when: "When you want to know which keys, settings or other mods this one needs.",
    }
    LINKS = "Links" {
        what: "Shortcuts to web pages that came in the package, each with its address.",
        why: "Authors put the page of the mod and their other works there.",
        when: "When you look for the newest version or for help.",
    }
    LINK_LINE = "A link from the package" {
        what: "The name of the shortcut, and below it the address that it leads to. Only addresses of web pages are shown.",
        why: "You see where it leads before you open it.",
        when: "When you want to be sure that a link is what it says.",
    }
    OPEN_LINK = "Open" {
        what: "Opens this address in your browser. It comes from the package and was not checked by the manager.",
        why: "You do not have to look for the shortcut in the archive.",
        when: "When the address is one that you trust.",
    }

    // The places of a mod in the game.

    INTO_THE_GAME = "Into the game" {
        what: "Each line is a folder or a file of the mod and the place in the game where it goes. A change here belongs to the mod and counts for every profile, from the next start on.",
        why: "A mod works only when its files are where the game looks for them.",
        when: "When a mod has no effect, or its instructions name another folder.",
    }
    ASKED_ORDER = "The order its author asks for" {
        what: "What the texts of this mod say about loading before or after others. Solve the load order, in the menu of the list, follows it.",
        why: "Two mods can work together in one order and not in the other.",
        when: "When you sort your mods by hand and want to do it right.",
    }
    PARTS_TO_CHOOSE = "Parts to choose" {
        what: "Opens the parts of the package that its author leaves to you, such as versions of the same thing. They are chosen while the mod is imported, so another choice means importing it again.",
        why: "You see what else is in the package.",
        when: "When you want another version of a mod than the one you see in the game.",
    }
    PLACE_LINE = "A place in the game" {
        what: "The folder or file of the mod, behind the arrow where it goes, and at the right what kind it is. A click opens the fields to change it, and another one closes them.",
        why: "One line tells where to look for the files in the game.",
        when: "When you compare it with the instructions of the mod.",
    }
    PLACE_SWITCH = "Take these files into the game" {
        what: "On, these files go into the game at each start. Off, they are left out. It is saved at once in the mod itself, so it counts for every profile that uses it.",
        why: "You can do without one part of a mod and keep the rest.",
        when: "When a mod brings something that you never want. For one profile only, use Folders below the list.",
    }
    PLACE_SOURCE = "The folder or file in the mod" {
        what: "Which part of the mod is meant, as a path inside its folder. A dot stands for the whole mod. The change counts after Save.",
        why: "Packages often have one folder more around the files than the game expects.",
        when: "When the files the game needs are deeper in the package.",
    }
    PLACE_TARGET = "Where it goes in the game" {
        what: "The folder of the game that gets the files, as a path inside the game's folder. A dot is that folder itself. Places outside of it are refused. The change counts after Save.",
        why: "It is the one setting that decides whether the game finds the files.",
        when: "When the instructions of the mod say copy this into another folder.",
    }
    PLACE_KIND = "What kind of files" {
        what: "Says how the manager treats these files, for example as files of the game, or as something that is loaded before it. Files loaded before the game are installed once and not copied at a start.",
        why: "Loaders, scripts and models each need their own handling.",
        when: "When the kind was not recognized rightly. Otherwise leave it as it is.",
    }
    PLACE_KIND_CHOICE = "One kind of files" {
        what: "Treats the files of this place as this kind. What stands in brackets is the name that the files of the game's package use. It counts after Save.",
        why: "Kinds with the same words are told apart by the name in brackets.",
        when: "When the instructions of the mod say what its files are.",
    }
    MAY_BE_MISSING = "May be missing" {
        what: "Marks these files as an extra. In an exported package they are then taken in only when somebody chooses them. A start of the game is not changed by it: what is there is copied either way.",
        why: "Others who get your package can decide about this part.",
        when: "Before you export a mod with something in it that not everybody needs.",
    }
    PLACE_SAVE = "Save" {
        what: "Keeps the changed paths and the kind in the mod, for every profile. A path that leads out of the mod or out of the game is refused, and your text stays in the field.",
        why: "Nothing is used before it is complete.",
        when: "When both paths are right.",
    }
    PLACE_UNDO = "Undo" {
        what: "Drops what you changed in this place since the last Save.",
        why: "You can try something out and get back without remembering the old path.",
        when: "When you are not sure any more what was there before.",
    }
    NOTHING_RECOGNIZED = "Nothing was recognized" {
        what: "The manager found no folder in this package that it knows a place in the game for. The mod can be switched on, but it brings nothing into the game.",
        why: "It is better to know this now than to look for the mod in the game.",
        when: "When you see it, read the instructions of the mod: it may be for another game, or need steps by hand.",
    }

    // What is done by hand for a mod.

    NOTHING_TO_DO = "Nothing to do" {
        what: "There is no step left to you: the manager puts every file of this mod in place by itself.",
        why: "You can start the game right away.",
        when: "When you want to be sure that you did not forget anything.",
    }
    STEPS_BY_HAND = "To do by hand" {
        what: "Files of this mod that the manager does not copy, each with what is to be done with it. It does not check whether you did it.",
        why: "Without these steps the mod works only in part or not at all.",
        when: "After the import, and again after an update of the mod.",
    }
    STEP_LINE = "A step for you" {
        what: "The file, what to do with it, and below it the reason why the manager leaves it to you. The whole path in the mod stands in this hint.",
        why: "You find the file in the folder of the mod, which the Files page opens.",
        when: "When you are about to carry out this step.",
    }
    CHOOSE_ONE = "Choose one" {
        what: "This file is one of several versions of the same thing. Only one of them may be used.",
        why: "Two versions at once would replace each other.",
        when: "Before you install the first file of this group: read which version suits you.",
    }
    ONLY_ONCE = "Shared" {
        what: "Another mod has the same file for a step by hand. It has to be installed only once.",
        why: "You save yourself doing the same work twice.",
        when: "When you carry out the steps of several mods one after the other.",
    }
    WHAT_THEY_WRITE = "What they write in the game" {
        what: "The files of the game that the packages for other programs change. Where several mods change the same file, you note here whose version you use.",
        why: "Only the version that is written last stays, so you should know which one that is.",
        when: "Before you run another program for more than one mod.",
    }
    READ_THEM = "Read them" {
        what: "Opens the packages for the other programs and lists the files of the game they write. Nothing is installed or changed.",
        why: "It shows clashes between mods that the list of files cannot show.",
        when: "Once, before you begin with the steps.",
    }
    WRITTEN_FILE = "A file that a step writes" {
        what: "The place in the game, often inside one of its archives. If mod names stand below it, several of them write this place, and the marked one is the one you use.",
        why: "You can see beforehand which steps get in each other's way.",
        when: "When you decide in which order to carry out the steps.",
    }
    WRITTEN_BY = "Use the file of this mod" {
        what: "Notes in the profile that this mod provides the file. A second click forgets it. It is only a note: you still have to install that version yourself.",
        why: "The check before a start stops asking about it.",
        when: "When you have decided whose version goes into the game.",
    }
    USE_ORDER = "Choose by the order of the mods" {
        what: "For every file of the profile that several mods write and that has no choice yet, notes the mod that stands furthest down in the list. Choices you made before stay.",
        why: "All of them follow the same rule as the files that the manager copies.",
        when: "When there are too many of these files to decide one by one.",
    }

    // The versions of a mod.

    EARLIER = "Earlier versions" {
        what: "The files of this mod as they were before an update, before it was imported again, or before you went back. The newest is at the top.",
        why: "No update is final.",
        when: "When something worked before and does not any more.",
    }
    KEPT_VERSION = "A kept version" {
        what: "The number of the version, when and why it was kept, and how large it is. The exact time and the name it is stored under stand below.",
        why: "You can tell two versions with the same number apart.",
        when: "When you decide which one to go back to.",
    }
    GO_BACK = "Go back to it" {
        what: "Puts the files of this version in place of those the mod has now. You are asked first, and the files of now are kept as a version too, so you can come back.",
        why: "You need neither the old download nor a new import.",
        when: "When the newer version crashes, or does not go with your other mods.",
    }

    // The Library.

    LIBRARY = "Library" {
        what: "Every mod that you imported for this game, whether a profile uses it or not. A click on a mod shows where its files go and where they are kept.",
        why: "A mod is stored once and can be used by any number of profiles.",
        when: "When you put a profile together, or want to get rid of a mod for good.",
    }
    SEARCH_LIBRARY = "Search the library" {
        what: "Shows only the mods whose name, author, summary or id has all the words in it that you type. Escape empties the field.",
        why: "It looks through everything you ever imported.",
        when: "When you do not know whether you have a mod already.",
    }
    WHOLE_LIBRARY = "All" {
        what: "Lists every imported mod. The number says how many there are.",
        why: "Nothing is left out, whichever profile is open.",
        when: "When you look for a mod and do not know who uses it.",
    }
    IN_THE_PROFILE = "In the profile" {
        what: "Lists only the mods that the open profile has, also those that are switched off in it.",
        why: "You see which of your mods are already taken.",
        when: "When you compare what you have with what you use here.",
    }
    NOT_IN_IT = "Not in it" {
        what: "Lists only the mods that the open profile does not have.",
        why: "Only what can still be added is left to look through.",
        when: "When you look for something new for this profile.",
    }
    IMPORTED_MOD = "An imported mod" {
        what: "A mod in your library. A click opens it: what it is, where its files go, where they are kept, and what can be done with it. Another click closes it.",
        why: "You can look at a mod before you put it into a profile.",
        when: "When you decide whether to use this mod or to remove it.",
    }
    IN_PROFILE_SIGN = "It is in the profile" {
        what: "The open profile has this mod already. Whether it is switched on there, the list of the profile says.",
        why: "You do not have to compare two lists.",
        when: "When you wonder why there is no button to add it.",
    }
    ADD_TO_PROFILE = "Add" {
        what: "Puts this mod at the end of the open profile's list, where it wins over all others that have the same files. You can move or remove it there again.",
        why: "The files are not copied a second time, whatever number of profiles uses them.",
        when: "When you want to play with this mod in the open profile.",
    }
    EXPORT_WRAP = "Export as .wrap" {
        what: "Asks for a place and writes the mod into one file, with its files and with where they go. The mod in the library stays as it is.",
        why: "It can be imported on another computer without being set up again.",
        when: "When you have set a mod up well and want to pass it on or keep it. Mind the terms of its author.",
    }
    REMOVE_FROM_LIBRARY = "Remove from the library" {
        what: "Takes the mod out of the library and out of every profile, after asking you. Its files go into the trash of the manager, from which the Health page can bring them back.",
        why: "It frees the list of what you do not need, and nothing is lost at once.",
        when: "When you are sure that no profile needs this mod. To leave it out of one profile, remove it there.",
    }
}
