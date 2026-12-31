//! What is said about the parts that every page has: the bar at the top, the pages at the side,
//! the line at the bottom, the search over everything and the dialogs.

hints! {
    EMPTY_SEARCH = "Empty the search" {
        what: "Takes the words out of the field, and the list shows everything again.",
        why: "One click is quicker than deleting letter by letter.",
        when: "When you have found what you looked for, or a list looks shorter than it should be.",
        keys: "Esc",
    }
    WORK_DONE_NOW = "What is being done" {
        what: "The manager is busy with this. A bar and a count show how far it is where that is known.",
        why: "You can tell a long job from one that hangs, and you know why some buttons are off meanwhile.",
        when: "When a button does not react, or before you close the window.",
    }
    READINESS = "Ready to play" {
        what: "Says whether the open profile can be started: ready, something to look at first, or nothing chosen yet. A click opens the Overview, which tells what to do next.",
        why: "One glance is enough to know whether Play will work.",
        when: "Before you start the game, and after you changed something in the profile.",
    }
    MODS_ON = "Mods that are on" {
        what: "How many mods of the open profile are turned on. A click opens the Library, where you choose them.",
        why: "A number that is higher or lower than you expect shows that the wrong profile is open.",
        when: "When something is missing in the game, or before you start it.",
    }
    SHARED_FILES = "Shared files" {
        what: "Files that more than one mod brings. Only one of them can count, and the order decides which. A click lists these files on the Content page.",
        why: "Many odd things in a game come from two mods that fight over the same file.",
        when: "When a mod does not show up in the game although it is on.",
    }
    SHARED_IN_FOLDERS = "Shared files in the folders" {
        what: "Files that several folders of the loader have. The folder with the higher number wins. A click opens the page that shows the order.",
        why: "You see at once whether a folder lies in the shade of another one.",
        when: "When a mod that the loader brings in has no effect.",
    }
    NOTHING_SHARED = "No conflicts" {
        what: "No two mods of this profile bring the same file, so none of them can cancel another one out.",
        why: "It rules out one of the most common reasons for a mod that does not work.",
        when: "When you look for the reason of a problem: it is not this one.",
    }
    TO_CLEAN = "To clean" {
        what: "So many runs have ended while files of theirs are still in the folder of the game. A click opens the Play page, which takes them out.",
        why: "The game folder is then as clean as it was before you played.",
        when: "After a crash, a power cut, or a game that was closed by force.",
    }
    LOADER_REPORTS = "Reported by the loader" {
        what: "The loader, which brings mods into the game while it starts, wrote warnings into its log when the game last ran. A click opens its page, which shows them.",
        why: "A mod that could not be loaded is often named here.",
        when: "After the first start with a new mod, or when a mod does nothing.",
    }
    SCRIPT_REPORTS = "Reported about scripts" {
        what: "The scripts of the game reported errors, or something they need is missing. A click opens the Content page at these scripts.",
        why: "A broken script often makes a game crash, and this names it.",
        when: "After a crash, or when a feature of a mod does not react to its key.",
    }
    LAST_MESSAGE = "Last message" {
        what: "What the manager did last, or what went wrong with it. The whole text is in this hint when it is too long for the line.",
        why: "You can read again what a button has just done.",
        when: "After a click whose result you did not see.",
    }
    CONFIRM = "Go ahead" {
        what: "Does what is described above, right away. Everything else in the window waits until you have decided.",
        why: "Nothing that deletes or overwrites happens without this click.",
        when: "When you have read what will change and want exactly that.",
    }
    CANCEL = "Cancel" {
        what: "Closes this question and changes nothing. A click beside it or the Esc key does the same.",
        why: "You can always look first and decide later.",
        when: "When you are not sure, or clicked the wrong button before.",
    }
    KEEP_AND_LAUNCH = "Preserve and launch" {
        what: "Keeps the saves as they are now as a version of their own, puts the saves of this profile in place and starts the game. After the game the others are put back.",
        why: "The progress that was made outside the manager is not lost.",
        when: "When you played without the manager in between and want to keep both.",
    }
    INHERIT_SAVES = "Inherit live saves" {
        what: "Gives this profile a copy of the saves that the game has now. From then on it keeps its own.",
        why: "You go on where you are, and mods of this profile can no longer harm your other saves.",
        when: "When you want to continue your playthrough with this profile.",
    }
    START_EMPTY = "Start empty" {
        what: "Gives this profile an empty place for saves. The saves that you have now are kept and are not touched.",
        why: "A new playthrough starts clean, without old saves that do not fit the mods.",
        when: "When the profile is meant for a new game.",
    }
    INCLUDE_UPDATE = "Include this update" {
        what: "Takes this mod into the update or leaves it out. Nothing is downloaded before you click Apply updates.",
        why: "You can keep a version that works and still update the rest.",
        when: "When a new version is known to cause trouble, or you want to try one mod at a time.",
    }
    UPDATE_PAGE = "Page of the mod" {
        what: "Opens the page of this mod in your browser.",
        why: "Its author often writes there what changed and what has to be watched.",
        when: "Before you update a mod that much depends on.",
    }
    APPLY_UPDATES = "Apply updates" {
        what: "Downloads the chosen versions and imports each one under the name the mod has already. The version you have now and the profile are kept first, so all of it can be undone.",
        why: "Your order and your settings stay, and only the files change.",
        when: "Once you have looked through the list, and not in the middle of a play session.",
    }
    SKIPPED_UPDATES = "Skipped" {
        what: "Mods that were looked at and are not part of this update, each with the reason.",
        why: "You see that nothing was forgotten, and what you have to fetch yourself.",
        when: "When a mod you expected is not in the list above.",
    }
    SEARCH_EVERYTHING = "Search everything" {
        what: "Finds pages, commands, mods, categories, single things of the checklist, places on the map and your games, while you type.",
        why: "You reach anything in the window with a few letters, without knowing where it is.",
        when: "When you know what a thing is called but not where to find it.",
        keys: "Ctrl+K",
    }
    ERROR_CLOSE = "Close" {
        what: "Takes this message away. The problem itself is written in the log and stays there.",
        why: "The page gets its room back once you have read the message.",
        when: "When you have read it, or have already solved the problem.",
    }
    PLAY_ANOTHER = "Play another profile" {
        what: "Chooses another set of mods for this start. It becomes the active profile, also for the next time.",
        why: "You can change your mind without opening the whole manager.",
        when: "When Steam asks and you want to play with other mods today.",
    }
    FOUND = "Found" {
        what: "Something that fits your words. A click or the Enter key goes straight to it, and the arrow keys move through the list.",
        why: "One search reaches every page, so you do not have to remember where a thing is kept.",
        when: "When the first line is not the one you meant: go down with the arrow keys.",
    }
    SHEET_CLOSE = "Close" {
        what: "Puts this sheet away and shows the page below it again. A click beside the sheet does the same.",
        why: "Nothing on the page has changed meanwhile, so you go on where you were.",
        when: "When you have seen what you wanted to know.",
        keys: "Esc",
    }
    COPY_PATH = "Copy the path" {
        what: "Puts the whole path into the clipboard, ready to be pasted elsewhere.",
        why: "No typing and no mistakes in a long path.",
        when: "When another program or a person who helps you asks where the file is.",
    }
    SHOW_IN_FOLDER = "Show it in its folder" {
        what: "Opens the file browser of Windows at this file or folder.",
        why: "You see what lies beside it and can work on it with your own tools.",
        when: "When you want to copy, look at or open the file yourself.",
    }
    SHOW_MORE = "Show all" {
        what: "This list shows its first lines only. A click shows all of them, and another one folds the list again.",
        why: "The page stays short, and nothing is kept from you.",
        when: "When what you look for is not among the first lines.",
    }
    PACKAGES_FOLDER = "Choose the packages folder" {
        what: "Asks for the folder that holds the game packages and writes it into the settings. The packages are read when the manager starts the next time.",
        why: "Without packages the manager knows no game: no mods, no saves, no map.",
        when: "When you moved the manager, or unpacked it without its folder of packages.",
    }
    PACKAGES_BY_HAND = "Do it by hand" {
        what: "Shows the command and the line of the settings file that do the same as the button above.",
        why: "It works without a window, and for more than one folder.",
        when: "When you manage your settings in a file, or the button does not help.",
    }
    PACKAGES_REFUSED = "Game packages that are not loaded" {
        what: "These packages are on the disk and were not read, because something in them is wrong or they need a newer manager. Opened, it says the reason for each.",
        why: "Without its package a game has no page here, and this tells you why.",
        when: "When a game that worked before is missing, above all after an update.",
    }
    CHOICE_PLAY = "Play" {
        what: "Starts the game with the mods of the profile named above. The mods are put in place first and taken out again after the game.",
        why: "It is the short way: Enter, and you play.",
        when: "Nearly always. Choose another profile above if you want other mods today.",
    }
    CHOICE_MAP = "Play with the map beside the game" {
        what: "Starts the game in the same way, and opens the small window with the map around you and what is still left there.",
        why: "You see where to go next without leaving the game.",
        when: "When you play in a window or have a second screen, and collect things.",
    }
    CHOICE_MAP_PHONE = "Play with the map on your phone" {
        what: "Starts the game with the profile named above, and opens only the map on a phone in your home network. Nothing of the manager's window is on the screen, just a small console with the address and QR code.",
        why: "The game has the whole screen to itself, and you still see where you are and what is left on a phone or tablet.",
        when: "When you track progress on your phone and want the PC free for the game.",
    }
    CHOICE_NO_MODS_MAP = "Play without mods, with the map" {
        what: "Starts the game as it was installed, with the manager's map open beside it. If mods of an earlier run are still in its folder, they are taken out first.",
        why: "You see the map beside the game and keep the game itself as installed, as GTA V on its anti-cheat needs.",
        when: "When you play GTA V or another unmodded game and collect things.",
    }
    CHOICE_NO_MODS_PHONE = "Play without mods, map on your phone" {
        what: "Starts the game as it was installed, and opens only the map on a phone in your home network, with a small console showing the address and QR code. Nothing of the manager's window is on the screen.",
        why: "The game keeps the whole screen and the PC stays free, while the phone follows your save and what is left.",
        when: "When you play GTA V or another unmodded game and track progress on your phone.",
    }
    CHOICE_MANAGER = "Open the mod manager" {
        what: "Opens the whole manager instead of the game. The game does not start until you click Play there.",
        why: "You can look at your mods, your saves and your map first.",
        when: "When you want to change something before you play.",
    }
    CHOICE_NO_MODS = "Play without mods" {
        what: "Starts the game as it was installed. If mods of an earlier run are still in its folder, they are taken out first.",
        why: "You find out whether a problem comes from the mods or from the game itself.",
        when: "When the game crashes with mods, or for an online session that allows none.",
    }
    COPY_REPORT = "Copy all" {
        what: "Puts the whole message into the clipboard, with what was started and what went wrong.",
        why: "Somebody who helps you needs exactly this text.",
        when: "Before you ask for help, or to look up the message.",
    }
    OPEN_LOGS = "Open the log folder" {
        what: "Opens the folder where the manager writes down every error with its time.",
        why: "Older problems are in there too, so you can see whether this one is new.",
        when: "When the message above is not enough to understand what happened.",
    }
    ERROR_MESSAGE = "What went wrong" {
        what: "The whole message, as it was written into the log. The text can be marked and copied.",
        why: "It names the file or the step that failed, which is where to begin.",
        when: "When the game did not start.",
    }
    REMOVE_LINE = "Remove" {
        what: "Takes this line off the list. It is only the note of the manager that goes, no file of the game is deleted.",
        why: "A line that is no longer true would keep having an effect.",
        when: "When you wrote it by mistake, or no longer need it.",
    }
    PROGRAM = "SA Mod Manager" {
        what: "The sign of this program. It keeps mods apart from the game, puts them together when you play, and reads your saves for the map and the checklist.",
        why: "The game folder stays clean, so every mod can be taken out again without a trace.",
        when: "To see at a glance that you are in the manager and not in another tool.",
    }
    GAME = "Game" {
        what: "Shows which game is open. A click opens the list of every game found on this computer, with its folder and its variants.",
        why: "Every page follows the game that is open here: its mods, its saves, its map.",
        when: "When you want to work on another game, or add one from a folder of your own.",
    }
    BROWSE_GAME = "Browse" {
        what: "Opens the folder picker of Windows. The folder you choose there is opened as a game.",
        why: "It finds a game that no store has registered, such as a copy on another drive.",
        when: "When your game is missing from the list above.",
    }
    INITIALIZE = "Initialize" {
        what: "Creates the folder .sa-mod-manager inside the game folder. Mods, profiles, logs and backups are kept in there.",
        why: "Without it there is nowhere to put a mod for this game. The files of the game stay as they are.",
        when: "Once, before the first mod of a game that the manager has not seen before.",
    }
    VARIANT = "Variant" {
        what: "One way to start this install, for example with another program file. The chosen one is used at every start from here.",
        why: "Some mods and tools only work with one variant, and this saves you from swapping files by hand.",
        when: "When the game folder holds more than one version of the game, or a mod asks for a certain one.",
    }
    GAME_FOLDER = "Game folder" {
        what: "The folder on the disk that is open. You can type or paste another one and open it with Enter.",
        why: "It shows which install you are changing when the same game is on the computer twice.",
        when: "When you know the path already and do not want to click through folders.",
    }
    OPEN_FOLDER = "Open this folder" {
        what: "Opens the folder that is typed above as a game. If no game is in it, the reason is written below.",
        why: "It is checked before anything changes, so a typing mistake does no harm.",
        when: "After you typed or pasted a path.",
    }
    PROFILE = "Profile" {
        what: "A profile is one set of mods with its own order and options. A click lists all of them, and the chosen one is what Play starts.",
        why: "You can keep a small set for the story and a heavy one for screenshots, and switch without installing anything again.",
        when: "When you want to play with other mods, or try something without touching the set that works.",
    }
    NEW_PROFILE = "Name of a new profile" {
        what: "Type how the new profile is to be called. It starts without any mod turned on.",
        why: "A name that says what the set is for makes it easy to find later.",
        when: "Before you try a large mod that you may want to get rid of again.",
    }
    CREATE_PROFILE = "Create" {
        what: "Makes the profile with the name beside it and opens it. The other profiles stay as they are.",
        why: "An empty profile is a safe place to test in.",
        when: "Once the name is typed. Enter does the same.",
    }
    PLAY = "Play" {
        what: "Puts the mods of the open profile in place and starts the game. When you quit, the game folder is cleaned up again.",
        why: "You always play exactly the set that is shown here, and the game itself stays unchanged.",
        when: "Whenever you want to play. Look at Health first if you changed many mods.",
    }
    BACK_TO_GAME = "Back to the game" {
        what: "Brings the running game back to the screen, also when it was minimized. Nothing is started anew.",
        why: "You need not look for it in the taskbar.",
        when: "When you have seen on the map or the checklist what comes next.",
        keys: "Ctrl+G",
    }
    PLAY_STEAM = "Play through Steam" {
        what: "Makes the open profile the active one and lets Steam start the game with its mods.",
        why: "Your hours are counted, and achievements, the overlay and controller settings of Steam keep working.",
        when: "Whenever you own the game on Steam and want your time and awards to count.",
    }
    RUN_TOOL = "Run tool" {
        what: "Starts the program that is chosen beside it, with the mods of the open profile in place.",
        why: "An editor or a modding tool then sees the same files as the game does.",
        when: "When you want to look at modded files in a tool, or build something from them.",
    }
    RUN_TARGET = "What is started" {
        what: "Chooses what the button beside it starts: the game with the open profile, or one of the tools you registered.",
        why: "One button serves the game and all your tools.",
        when: "When you want to run a tool instead of the game. Set it back afterwards.",
    }
    READ_AGAIN = "Read everything again" {
        what: "Reads the profiles, the mods, the saves and the state from the disk again.",
        why: "The window then shows what is really there, also after changes from outside.",
        when: "After you moved files by hand, or when something you just added does not show up.",
        keys: "Ctrl+R",
    }
    SMALL_WINDOW = "Small window beside the game" {
        what: "Shrinks the manager to a small window that stays on top, with the map around you and what is near.",
        why: "You see where to go next without leaving the game for the whole window.",
        when: "While you play in a window or on two screens and collect things.",
        keys: "Ctrl+B",
    }
    LIGHT = "Light appearance" {
        what: "Switches the window to dark text on a light ground. It is remembered for the next start.",
        why: "Light pages are easier to read in a bright room.",
        when: "By day, or when the dark window is hard to read.",
    }
    DARK = "Dark appearance" {
        what: "Switches the window to light text on a dark ground. It is remembered for the next start.",
        why: "A dark window does not glare beside a dark game.",
        when: "In the evening, or while the game runs next to it.",
    }
    HINTS = "Explanations" {
        what: "Chooses how much the hints say: everything, as in this one, or only the name, the keys and how a thing stands right now.",
        why: "Whole explanations help you to get to know the window, and short ones stay out of the way later.",
        when: "When you know what things do and want less text, or when you want to look something up again.",
    }
    CLEAN_FINISHED = "Clean finished" {
        what: "Removes the temporary files of runs that have ended. You are asked before anything is deleted.",
        why: "It gives the space back and takes the note about old runs away.",
        when: "After a crash or a run that was cut off, once the game is closed.",
    }
    RUNS_LEFT = "Runs to clean up" {
        what: "So many runs left temporary files behind, because the game or the computer stopped before they were tidied.",
        why: "You know at once that something was left over, and nothing has to be searched for by hand.",
        when: "Look here when the disk fills up, or after a crash.",
    }
    PAGE_CONTENT = "Content" {
        what: "Everything that the mods of this profile add or change in the game, sorted by kind: vehicles, weapons, skins, maps, sounds.",
        why: "It shows what you get in the game, and which mod it comes from.",
        when: "When you want to know what a mod brings, or which mod changed a certain thing.",
    }
    PAGE_LIBRARY = "Library" {
        what: "Every mod that is installed for this game, with its version, its state and the switch that turns it on in the open profile.",
        why: "It is the place to turn mods on and off, order them and look at their details.",
        when: "Whenever you want to change what is in your profile.",
    }
    PAGE_IMPORT = "Import" {
        what: "Brings downloaded mods into the library. It reads the archive first and says what is in it and where it belongs.",
        why: "You see problems before they reach the game, and need not know where files go.",
        when: "After you downloaded a mod, as an archive or as a folder.",
    }
    PAGE_LOADER = "Loader" {
        what: "The mods of this profile that the loader brings into the game while it starts, in the order in which they count.",
        why: "What stands higher wins when two of them change the same file, so the order decides what you see.",
        when: "When two mods bring the same file and the wrong one shows in the game, or after you added one.",
    }
    PAGE_PLAY = "Play" {
        what: "How the game is started: checks before the start, launch options, tools, and what happened in the last runs.",
        why: "It finds what would stop the game before you start it.",
        when: "Before the first start of a new profile, and after a crash.",
    }
    PAGE_SAVES = "Saves" {
        what: "Every save of this game with its progress, backups and notes. From here a save can be looked at, edited or put back.",
        why: "A broken or overwritten save is no longer the end of a playthrough.",
        when: "Before you try risky mods, and when you want to go back to an earlier point.",
    }
    PAGE_COMPLETION = "Completion" {
        what: "A checklist of everything the game has, filled in from your newest save: what is done, what is missing, and what can be done now.",
        why: "You always know what is left for 100% and what is nearest.",
        when: "Between two sessions, to plan what to do next. The figure is the game's own percentage.",
    }
    PAGE_MAP = "Map" {
        what: "The map of the game with every place that counts, marked as done or missing from your save.",
        why: "It leads you to things that are hard to find, by the shortest route if you like.",
        when: "While you collect things, or when you look for something the checklist names.",
    }
    PAGE_STEAM = "Steam" {
        what: "Your hours in this game and its achievements, with what is still missing for each.",
        why: "You see which awards you can still get with this save, and which are close.",
        when: "When you hunt achievements, or want to know how long you have played.",
    }
    PAGE_OVERVIEW = "Overview" {
        what: "The state of this game on one page: your progress, the open profile, the last runs and what needs attention.",
        why: "It saves you from looking through every page to know that all is well.",
        when: "When you open the manager, or come back after a while.",
    }
    PAGE_HEALTH = "Health" {
        what: "Checks the install and the mods for broken files, missing parts, conflicts and old versions. It says what each finding means, and offers a repair where there is one.",
        why: "Many crashes come from things that are listed here.",
        when: "After you added mods, after an update of the game, or when it crashes.",
    }
    PAGE_TELEMETRY = "Telemetry" {
        what: "What the manager wrote down about your runs: when you played and how long, which runs ended badly and where the game crashed, and how many files each mod brought.",
        why: "It shows whether crashes began with a certain mod, with dates and not from memory.",
        when: "When the game crashes more than once, or you wonder which mods bring the most.",
    }
    PAGE_GAMES = "Games" {
        what: "Every game that the manager knows, where it is installed, and what is supported for it.",
        why: "You can add a game, forget one, or see why one is not recognised.",
        when: "When a game is missing or was moved to another drive.",
    }
    PAGE_BYTES = "Bytes" {
        what: "Shows any file as the bytes it is made of, with their meaning beside them. You can search, compare, change and undo. Nothing is written before you save it.",
        why: "You can look into a file that no other page can read, and see what a mod changed in it.",
        when: "When you make or repair a mod, or follow a guide that names a place in a file.",
    }
    PAGE_MEMORY = "Memory" {
        what: "Shows values of the game while it runs, such as health or money, and lets you hold or change them. It works in the running game only, and your save stays as it is until you save in the game.",
        why: "You can try out a value at once, without a new save and without a start of the game.",
        when: "While the game runs and you want to test something, or look for the place of a value.",
    }
    GROUP_MODS = "Mods" {
        what: "The pages about what is added to the game: what it brings, what is installed, and how something new gets in.",
        why: "Everything that changes the game is in this group.",
        when: "When you want to add, remove or sort mods.",
    }
    GROUP_PLAY = "Play" {
        what: "The pages about playing: the start, your saves, your progress and the map.",
        why: "Everything about your playthrough is in this group.",
        when: "When you want to know how far you are, or what to do next.",
    }
    GROUP_MANAGE = "Manage" {
        what: "The pages about the install as a whole: its state, its checks, its figures and your other games.",
        why: "Everything that keeps the game running well is in this group.",
        when: "When something does not work, or when you want an overview.",
    }
}
