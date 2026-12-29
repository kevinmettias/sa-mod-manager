//! What is said about the Games page and the list of games in the bar at the top.

hints! {
    GAMES = "Games" {
        what: "All supported games that were found: in your Steam libraries, beside the open one, and in folders that the manager remembers. Below the covers stands what is known about the game that is open.",
        why: "You switch between your games here and see how far you are in each.",
        when: "When you want to play or mod another game, or look up something about the open one.",
    }
    GAMES_LOOK_AGAIN = "Look again" {
        what: "Searches the Steam libraries and the remembered folders once more, and reads the newest save of each game anew. It only reads and changes nothing.",
        why: "A game that you have just installed or moved shows up without a restart.",
        when: "After you installed a game, or when the progress below a cover is older than your last save.",
    }
    GAMES_WAITING = "Looking for your games" {
        what: "The Steam libraries and the folders that the manager remembers are being searched. The games appear here as soon as that is done, and their progress some seconds later.",
        why: "You know that the list is not empty, only not ready yet.",
        when: "Right after the start. Wait a moment, nothing has to be clicked.",
    }
    GAMES_NONE = "No supported game was found" {
        what: "Neither your Steam libraries nor the folders that the manager remembers hold a game that it knows. A game from another store is opened by choosing its folder.",
        why: "You know that the search is over, and what to do next.",
        when: "When your game does not come from Steam, or lies on a drive that was not connected.",
    }
    CHOOSE_FOLDER = "Choose a folder…" {
        what: "Opens the folder picker of Windows. Choose the folder that has the program of the game in it, and it is opened as a game. Nothing is copied or moved.",
        why: "It reaches every game on this computer, whatever store it came from.",
        when: "When the search did not find your game.",
    }
    GAME_COVER = "A game on this computer" {
        what: "Below the cover stand how far its newest save is, by the game's own percentage where it has one, the mods that are on in its active profile, your time in it, and when you played last. The mark Open is on the open game. A click opens a game on its Overview.",
        why: "You see how your games stand beside each other, and one click takes you to any of them.",
        when: "When you want to switch to another game, or cannot decide what to play.",
    }
    GAME_ROW = "A game to choose" {
        what: "A click opens this game, and the page that you are on then shows it. The green bar is how far its newest save is, by the game's own percentage where it has one. Below stand its active profile and when you played last.",
        why: "You change the game without leaving the page you work on.",
        when: "When you want to look something up in another game, or compare two of them.",
    }
    GAME_TAKE_OFF = "Take it off" {
        what: "Takes this game off the shelf. Its folder is gone already, so only the note about it is deleted, at once and without a question. If the game comes back, its folder can be opened again.",
        why: "The shelf then shows only games that can still be opened.",
        when: "When you removed the game for good. If its drive is only not connected, leave it here.",
    }

    NO_GAME_OPEN = "No game is open" {
        what: "The chosen folder holds no game that the manager knows, or it is not clear which of several is meant. The coloured line says which of the two it is.",
        why: "It explains why the rest of this page is empty.",
        when: "When you chose a folder yourself and expected its game here.",
    }
    THE_OPEN_GAME = "The open game" {
        what: "From here on, the page is about the game that is open now: its folder, its versions, where its mods go and what they need.",
        why: "What is fixed about a game stands apart from the choice between your games.",
        when: "When a guide asks for a folder, a version or a program file of the game.",
    }
    INSTALL = "The install" {
        what: "Where this game lies on the disk, and by what the manager knew it. The two buttons at the end of a line copy its path or show it in the file browser.",
        why: "With the same game on the computer twice, you see which of the two gets your mods.",
        when: "When another program asks where the game is installed.",
    }
    INSTALL_FOLDER = "Folder" {
        what: "The folder of the game. The manager keeps its own things for this game in a folder named .sa-mod-manager inside it, with your mods, profiles, logs and backups.",
        why: "It is the place that most guides mean when they speak of the game folder.",
        when: "When you want to look at the files of the game, or make a copy of all that the manager keeps.",
    }
    INSTALL_PROGRAM = "Executable" {
        what: "The program file by which the manager recognised the game. Its name and its place tell which game this folder holds.",
        why: "If another edition was recognised than you expect, this file shows it.",
        when: "When a mod or a tool asks you to point at the program of the game.",
    }
    INSTALL_SIGN = "Recognized by" {
        what: "What else the manager went by when it recognised the game, such as that the game lies in a folder within the one you chose.",
        why: "You can follow why this folder was taken and not the one around it.",
        when: "When the folder above is not the one that you chose.",
    }
    INSTALL_PACKAGE = "Package" {
        what: "The name of the package that teaches the manager this game: its folders, its saves, its checklist and its map. A package is a folder of text files and data beside the program.",
        why: "What the manager can do for a game is written there and not in the program itself.",
        when: "When you report a problem with this game, or want to add something to what is known about it.",
    }
    KEEP_ON_SHELF = "Keep it on the shelf" {
        what: "Writes this folder into the list of games that the manager remembers. It is not in a Steam library, so it would not be found again by itself. No file of the game is changed.",
        why: "The game then stands among the covers each time, like those from Steam.",
        when: "When you opened a game from another store, or a second copy, and want to come back to it.",
    }
    GAME_VARIANT = "A version of the game" {
        what: "One way in which this install can be started, such as an edition or an episode with a program of its own. Opened, it names its programs and tells how the manager works with it.",
        why: "Some mods fit only one version, and a profile can be tied to the right one.",
        when: "When a mod asks for a certain version, or you want to play an episode with mods of its own.",
    }
    VARIANT_ID = "Id" {
        what: "The short name of this version in the files of the manager. Profiles and commands use it to say which one is meant.",
        why: "It is what a command line needs, where the long name above does not work.",
        when: "When you use the manager from the command line, or read the file of a profile.",
    }
    VARIANT_PROGRAMS = "Programs" {
        what: "The program files of this version that were found in the game's folder. One of them is started when you play, unless the profile names a launcher of its own.",
        why: "You see at once whether the file that a mod asks for is there.",
        when: "When a guide tells you to start or replace a certain program.",
    }
    VARIANT_PLACEMENT = "Placement" {
        what: "The rule by which each part of a mod gets to its folder. With “destination-map” the package of the game names a folder for every kind of file.",
        why: "Files end up in the right place, however the author of a mod has packed them.",
        when: "When a file of a mod went to a folder that you did not expect.",
    }
    VARIANT_DEPLOYMENT = "Deployment" {
        what: "How the files of the mods get to the game, unless a profile sets its own way. “copy” copies them into the game's folder, “link” links them to the library, and “overlay” only shows them to the game while it runs.",
        why: "It tells whether a start takes time and disk space for copying.",
        when: "When a start takes long, or before you look for the files of a mod in the game's folder.",
    }
    VARIANT_LOAD_ORDER = "Load order" {
        what: "How the game's own loader sorts what it finds: “profile” by the order of your profile, “alphabetical” by name, “none” not at all. Which mod wins a shared file is decided by your order in every case.",
        why: "You know whether your order also counts for what the loader starts by itself.",
        when: "When two mods only work if one of them is started first.",
    }
    VARIANT_CONFLICTS = "Conflicts" {
        what: "When two mods count as being in each other's way. With “path” they do as soon as both bring the same file. “resource-identity” leaves out the files that the loader puts together by itself.",
        why: "It explains why some files that two mods share are reported and others are not.",
        when: "When you wonder why two mods that change the same file are not listed as a conflict.",
    }
    VARIANT_LAUNCH = "Launch" {
        what: "How the game is started. With “exe” a program file is started: the launcher that the profile names, or else one of the programs above that is there.",
        why: "You know which file has to work when the game does not come up.",
        when: "When nothing happens after you pressed Play.",
    }
    VARIANT_SAVES = "Saves" {
        what: "How the saves of the game are found. With “rule-scan” the package names the folders and the file names, and the manager looks for files that fit.",
        why: "Your saves are found without you having to say where they are.",
        when: "When you miss a save on the Saves page and wonder where it is looked for.",
    }
    VARIANT_BOOTSTRAP = "Bootstrap" {
        what: "How the manager checks what has to lie in the game's folder before any mod can work. With “verification-rules” it goes through a list of files that the package names.",
        why: "What the Health page says about loaders and helper programs comes from this.",
        when: "When that page says that something is missing and you wonder how it knows.",
    }
    VARIANT_EPISODES = "Episodes" {
        what: "The extra stories that belong to this version, as far as they were found in the install.",
        why: "You see whether the episode that a mod is made for is there.",
        when: "Before you add a mod for one of the episodes.",
    }
    VARIANT_PROFILE = "Profile for this variant" {
        what: "Makes a new profile that starts this version, and opens it. No mod is on in it. It gets the name typed for a new profile under Profile at the top, or else the id above, with a number if that is taken.",
        why: "Mods that fit only one version stay apart from all others.",
        when: "Before you add the first mod for an episode or another edition of the game.",
    }

    ABOUT_THIS_GAME = "About this game" {
        what: "What the package of this game says about its mods: where their files belong, which tool can take some of them over, and what else has to be installed.",
        why: "Many questions about putting a mod in by hand are answered here.",
        when: "Before you import your first mod for this game, or when one does not work.",
    }
    WHERE_MODS_GO = "Where mods go" {
        what: "The places in the game's folder where the kinds of mod files belong, and what the manager does not do by itself. Mods that you import are placed by such rules, so there is nothing to do here.",
        why: "You can check whether a mod is packed in the way this game needs it.",
        when: "When a mod does nothing, or when its instructions name other folders than the manager.",
    }
    PLACEMENT_RULE = "A rule of this game" {
        what: "One line from the package of the game. A name with a slash at its end is a folder within the game's folder. A word in pointed brackets stands for a name that differs from mod to mod.",
        why: "You find out where the files of a mod are, without searching the whole folder.",
        when: "When you put something in by hand, or want to look at a file that a mod brought.",
    }
    DEPENDENCIES = "Dependencies" {
        what: "Helper programs and libraries that mods of this game rely on, each with a sign whether it was found in the game's folder. This list only tells. The Health page can fetch some of them for you.",
        why: "One missing library can be the reason why many mods do nothing.",
        when: "Before your first mod, or when a mod names something that you do not know.",
    }
    NEEDED_PROGRAM = "A helper for mods" {
        what: "One program or library that mods rely on. A green tick: it is there. An amber sign: it is missing. A grey line: it is missing as well, but the game works without it.",
        why: "You see exactly which one is missing and need not compare folders.",
        when: "When a mod names it in its instructions, or when several mods fail at once.",
    }
    TOOL_PACKAGE = "A package for an archive tool" {
        what: "Packs files of one of your mods so that the tool in the title can put them into the archives of the game. The manager only writes the package. You apply it in the tool, and no archive is changed here.",
        why: "The large archives are changed by a tool that is made for them, and you stay in control of it.",
        when: "When the files of a mod have to go into one of the game's archives and not beside them.",
    }
    TOOL_MOD = "Mod" {
        what: "The mod whose files are packed. A click lists every mod of the library.",
        why: "The files are taken from the library, so you need not unpack the download again.",
        when: "First of all, before you fill in the archive and the folder.",
    }
    TOOL_MOD_CHOICE = "A mod to pack" {
        what: "Chooses this mod for the package. Nothing is written until you press the button that exports it.",
        why: "Every mod you imported can be packed, whether it is on or not.",
        when: "When this is the mod whose files belong into an archive.",
    }
    TOOL_ARCHIVE = "Archive" {
        what: "The archive of the game that is to receive the files. Write its path from the game's folder on. A whole path works too, as long as the archive lies in that folder.",
        why: "The tool then knows by itself which archive it has to open.",
        when: "Take it from the instructions of the mod, which usually name the archive.",
    }
    TOOL_DESTINATION = "Destination" {
        what: "The folder within the archive that the files go into. Left empty, they go to its top.",
        why: "The game only finds a file in the folder where it expects it.",
        when: "When the instructions of the mod name a folder within the archive.",
    }
    TOOL_EXPORT = "Export the package" {
        what: "Writes the package into a new folder of its own, within the folder .sa-mod-manager of the game. The line at the bottom of the window tells the whole path. No archive and no file of the game is changed.",
        why: "You can look through the package before the tool does anything with it.",
        when: "Once the mod and the archive are filled in. Then open the package in the tool.",
    }
    TOOL_ALL_FILES = "Include all files" {
        what: "Puts every file of the mod into the package. When it is off, only the kinds of files that the game keeps in its archives are taken.",
        why: "Some settings and text files are not among those kinds and would be left out.",
        when: "When a file of the mod is missing in the package. Leave it off otherwise, or readme files go in too.",
    }

    CONNECTIONS = "Connections" {
        what: "How the manager works together with two other programs: Steam, which can start your games through it, and Vortex, whose downloads it can take over.",
        why: "You can go on using what you are used to.",
        when: "Once after you installed the manager, or when you come from Vortex.",
    }
    ASK_AT_STEAM = "Ask when Steam starts a game" {
        what: "Steam then starts a supported game through the manager. A small window asks first whether to play the active profile, to play without mods, or to open the manager. An entry in the game's launch options at Steam does this.",
        why: "You press Play in Steam as always, still choose your mods, and Steam counts your hours.",
        when: "When you like to start your games from Steam and want to play them with mods.",
    }
    ASK_STATE = "Games that ask" {
        what: "For how many of your games from Steam the question is switched on. Green means all of them, amber only some, and grey none.",
        why: "You see whether a game that came later still starts without the question.",
        when: "After you installed another game, or when Steam starts one without asking.",
    }
    ASK_ON = "Turn on for all Steam games" {
        what: "Writes the entry into Steam's launch options of every supported game, after a copy of Steam's settings was made. Steam has to be closed. If a game has launch options of your own, it stops and changes nothing.",
        why: "One click does it for all games, and it is noted what stood there before.",
        when: "Once, and again after you installed another supported game.",
    }
    ASK_OFF = "Turn off" {
        what: "Takes the entry out of Steam's launch options for every game and puts back what stood there before. Options that you changed yourself since then are left alone. Steam has to be closed.",
        why: "Steam then starts your games directly, as it did before.",
        when: "When the question is in your way, and always before you delete the manager.",
    }
    ASK_RESULT = "What the last change did" {
        what: "What was written for Steam when you pressed one of the two buttons: for how many games, how many entries were changed, and where the copy of Steam's settings lies, if one was made.",
        why: "With that copy the settings can be brought back as they were.",
        when: "Right after the click, or when Steam starts a game in an odd way since then.",
    }
    VORTEX = "Downloads of Vortex" {
        what: "Vortex is another mod manager. What you downloaded with it for this game can be taken into the library here. Its own files stay where they are.",
        why: "You need not download your mods a second time.",
        when: "When you used Vortex for this game before and want to go on with this manager.",
    }
    VORTEX_IMPORT = "Import Vortex downloads" {
        what: "Imports every download for this game that is not in the library yet, while you go on working. Names and versions are taken from the names of the files. No mod is turned on by it, and nothing is deleted.",
        why: "A whole collection comes over with one click instead of one mod at a time.",
        when: "Once when you move over, and again after you downloaded something new with Vortex.",
    }
}
