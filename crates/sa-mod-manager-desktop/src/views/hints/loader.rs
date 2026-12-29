//! What is said about the page of the folder loader.

hints! {
    PAGE = "The loader" {
        what: "The loader brings mods into the game while it starts. It gives each mod a folder of its own and hands its files to the game while it runs. Here stand the folders of the mods that are on, with their numbers. Where two bring the same file, the higher number wins.",
        why: "One number decides which of two mods you see, without deleting or renaming any file.",
        when: "When two mods fight over the same file, or one of them does not show up in the game.",
    }
    WRITE = "Write to the game" {
        what: "Writes the numbers of this page into the settings file of the loader, at once and without asking. A start from this manager does the same by itself, so it is only needed for a start without it.",
        why: "The game then takes the same order of mods, whichever way you start it.",
        when: "When you start the game from its own folder or with another program, after you changed a number.",
    }

    FOLDER = "The folder of a mod" {
        what: "One mod in the loader. Drag it up to let it win over those below. After a click the cards beside the list tell only about it, and after a second one about all again. A double click opens its details, a right click its menu.",
        why: "The order from top to bottom is the order in which the mods win.",
        when: "When this mod should win over another one, or give way to it.",
    }
    LOADED = "Loaded or not" {
        what: "Off: the loader passes this folder over, and its files stay installed. On: it is loaded again, with the number that the order of the mods gives. A number you gave before is not remembered. It counts from the next start.",
        why: "You can try the game without one mod, and need not take it out of the profile.",
        when: "When you look for the mod that causes a problem: turn them off one after the other.",
    }
    MENU = "What can be done with it" {
        what: "Opens a menu for this mod: let it win over all others or give way to them, go back to the usual number, look at its files or open its details. A right click on the row opens the same menu.",
        why: "It does with one click what would take a long way of dragging.",
        when: "When a mod is to stand at the very top or the very bottom.",
    }
    NUMBER = "The number of the folder" {
        what: "The higher the number, the more mods it wins over. It comes from the order of the mods in the Library until you give one here. Drag it sideways, or click it and type. 0 means that the folder is not loaded.",
        why: "A number of your own stays, also when the order of the mods changes.",
        when: "When a mod has its own advice about its number, or two of them have the same one.",
    }
    BAR = "How high the number is" {
        what: "The bar shows the number as a part of the highest one there is. It is coloured where you gave the number yourself, and grey where the order of the mods gives it.",
        why: "You see at a glance which mods you have placed by hand.",
        when: "When you wonder why a mod does not follow the order of the Library.",
    }
    WINS = "Files it wins" {
        what: "How many of the files that other loaded folders bring as well come from this mod. Green means that it wins all of them, amber that at least one comes from another mod. Files that nobody else brings are not counted.",
        why: "A mod that wins none of them may leave no trace in the game.",
        when: "When a mod shows up only in part. A click on the row shows who wins the others.",
    }
    OUT_OF_USE = "Not loaded" {
        what: "The folders below have the number 0. The loader passes them over, and their files stay installed. They stand here by name, because they win and lose nothing.",
        why: "You see what is on in the profile and still has no effect in the game.",
        when: "When a mod is on in the Library and does nothing: look whether it stands here.",
    }
    WIN_ALL = "Win over all others" {
        what: "Moves this mod to the top of the list. It gets a number above all others, and where there is no room for one, as few of the others as possible get a new number too.",
        why: "Every file that it shares with another mod then comes from it.",
        when: "For a mod whose author says that it has to be loaded last.",
    }
    GIVE_WAY = "Give way to all others" {
        what: "Moves this mod to the bottom of the loaded ones, with a number below all others. It stays loaded, and its files count wherever nobody else brings the same.",
        why: "A large pack fills the gaps and leaves the rest to the mods that you chose one by one.",
        when: "For a big collection that brings many files you have better ones for.",
    }
    FOLLOW = "Follow the order of the mods again" {
        what: "Forgets the number that you gave and takes the one that the order of the mods in the Library gives. It is saved at once for this profile, and the row may move.",
        why: "The Library then decides again, and there is one place less to look after.",
        when: "When you gave the number only to try something, or no longer know why.",
    }
    FILES = "Its files" {
        what: "Opens the Content page and looks there for the name of this mod, so that its files are listed. Nothing is changed.",
        why: "You see what the mod brings, and which of its files another mod wins.",
        when: "When you want to know what a mod with an unclear name does.",
    }
    DETAILS = "Details of the mod" {
        what: "Opens the window with everything about this mod: the texts of its author, its conflicts and your notes. The numbers stay as they are.",
        why: "What its author advises about the order of loading is often in its texts.",
        when: "Before you give it a number by hand.",
    }

    PICKED = "The folder you look at" {
        what: "The mod whose row you clicked. While it is chosen, everything below tells only what concerns it.",
        why: "With many mods, one question can be answered without reading the whole list.",
        when: "When you want to know why this one mod does not do what it should.",
    }
    PLACE = "Where it stands" {
        what: "The number of the folder, its place among those that are loaded, counted from the top, and the name of the folder. Place 1 wins over all others.",
        why: "The place says more than the number alone, because only the order counts.",
        when: "After you moved it, to see where it ended up.",
    }
    KINDS = "What is in it" {
        what: "How many files the folder has, and of which kinds they are. Files whose names tell nothing are counted, but belong to no kind.",
        why: "A folder of sounds and one of cars rarely get in each other's way.",
        when: "When you want to guess which mods can meet in the same files.",
    }
    LOOK_AT_ALL = "Look at all of them again" {
        what: "Closes this card, and the cards below tell about all folders again. No number is changed.",
        why: "Everything that was left out for the one mod comes back.",
        when: "When you have found out what you wanted to know about it.",
    }

    DECIDE = "What the numbers decide" {
        what: "Every group of folders that bring the same files, with the one that wins at the front. Only these files depend on the numbers. All others are loaded whatever the number is.",
        why: "Most mods never meet, so only what stands here needs your decision.",
        when: "After you added a mod, and when something in the game looks other than it should.",
    }
    NO_MEETING = "The numbers change nothing" {
        what: "No two loaded folders bring the same file or, while you look at one mod, none of them shares a file with it. So no mod cancels another one out here.",
        why: "You can rule out the order as the reason for a problem.",
        when: "When a mod does not work and you are looking for the reason: it is not this one.",
    }
    MEETING = "Folders that have the same files" {
        what: "The mod at the front has the highest number, so the files named below come from it. Those behind it bring them as well, and theirs are not used. The rest of their files still counts.",
        why: "It names the mods that meet, which the game never tells you.",
        when: "When a car, a texture or a sound in the game is not the one that you wanted.",
    }
    CHANGE_WINNER = "Change" {
        what: "Opens a list of the mods that meet here, to choose the one that is to win. The one that wins now is marked.",
        why: "You need not work out which number it takes.",
        when: "When the wrong one of them is seen in the game.",
    }
    WHICH_WINS = "Which of them wins" {
        what: "Below stand all mods that bring these files. A click on one gives it a number above the others.",
        why: "You choose the mod, and the manager finds the number.",
        when: "When you know which mod you would like to see.",
    }
    LET_WIN = "Let this one win" {
        what: "Gives this mod a number above the others that meet here, at once and for this profile. It may then win over other mods too. The number can be taken back with Follow the order of the mods again.",
        why: "One click is enough, and no other mod loses its number without need.",
        when: "When this is the mod you want to see. The next start of the game shows it.",
    }
    TIED = "The same number" {
        what: "These folders have the same number, and the loader does not say which one it takes then. It can be another one after the next change.",
        why: "Different numbers make the game look the same at every start.",
        when: "When you see this, choose the one that is to win with Change.",
    }
    SAME_FILE = "A file that several mods have" {
        what: "The path of the file inside the folders of the mods. The mod named first above delivers it, and the same file of the others is not used.",
        why: "The name often tells which car, weapon or place is meant.",
        when: "When you want to know what in the game depends on this choice.",
    }
    SAME_FILES = "Files that several mods have" {
        what: "How many files all of these mods bring. A click opens or closes the list with their paths.",
        why: "A few files are often a small overlap, and many mean that two mods do the same thing.",
        when: "When you decide whether you need both of the mods.",
    }

    MERGED = "Put together from several folders" {
        what: "Files that the loader does not choose from one folder but builds from the lines of all of them. None of these mods loses its own part. They are not counted among the files that one mod wins.",
        why: "Such mods can be used together, although they change the same file.",
        when: "When two mods bring the same settings file and you wonder whether they get along.",
    }
    MERGED_FOLDERS = "Mods whose lines are joined" {
        what: "The mods whose versions of these files are joined line by line. Only where two of them change the same line does the higher number win.",
        why: "You see who takes part in a file that belongs to several.",
        when: "When a value in the game is not the one that a mod promises.",
    }
    MERGED_FILES = "Files that are joined" {
        what: "The files that the mods above have in common and that the loader puts together from all of them.",
        why: "They are safe to share, unlike the files in the card above.",
        when: "When the text of a mod tells you to change one of these files by hand.",
    }

    LAST_RUN = "The last run" {
        what: "What the loader wrote into its log when the game last ran. Its first warnings stand here word for word, the rest is counted, and the lines that it writes on every healthy run are folded below.",
        why: "A mod with a broken or missing file is often named here.",
        when: "After the first start with a new mod, and whenever one does nothing.",
    }
    CLEAN_RUN = "A run without a warning" {
        what: "The loader had nothing to complain about when the game last ran. It says nothing about changes that you made since then.",
        why: "It rules out a file that could not be read.",
        when: "When you look for the reason of a problem. If you changed something, start the game once more.",
    }
    BESIDE = "Mods without the loader" {
        what: "Mods of this profile that are on and go straight into the folder of the game, so they have no number here. Where two of them bring the same file, the order of the mods in the Library decides.",
        why: "You need not wonder why a mod that is on is missing in the list.",
        when: "When you look for a mod on this page and do not find it.",
    }
    BESIDE_MOD = "A mod without a number" {
        what: "This mod is on, and its files are put into the folder of the game itself for each run. The loader has nothing to do with it.",
        why: "Its place in the Library decides what it wins, and not this page.",
        when: "When it should win over another one: move it in the Library.",
    }
}
