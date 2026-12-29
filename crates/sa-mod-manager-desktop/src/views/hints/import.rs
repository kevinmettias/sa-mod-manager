//! What is said about the Import page and the library.

hints! {
    IMPORT = "Import" {
        what: "Here mods come into the library. A package is only looked at first, and nothing is written until you click one of the import buttons. An import copies its files into the library, while the package and the game folder stay as they are.",
        why: "You know what a mod does to the game before you let it in.",
        when: "When you downloaded a mod, or want a newer version of one you have.",
    }
    IMPORT_ALL = "Import all" {
        what: "Copies all packages of this page that are ready into the library, one after another, and switches them on in the open profile. A package that still needs a choice, or that cannot be read, is left out.",
        why: "One click does what would take one for each package.",
        when: "When you brought several mods at once and have looked through them.",
    }
    DROP = "Drop your mods here" {
        what: "Drop packages or the folders of mods on the window, and each of them is read and listed below. A click opens the same window as Choose files. The library and the game stay as they are until you import.",
        why: "You can bring many mods at once, without unpacking any of them.",
        when: "When the download is done and its folder is open beside this window.",
    }
    CHOOSE_FILES = "Choose files" {
        what: "Opens a window in which you pick one package or several of them. They are read and listed on this page, and nothing is imported yet.",
        why: "You reach packages in any folder of your computer.",
        when: "When the package does not lie in the folder whose downloads are listed below.",
    }
    CHOOSE_FOLDER = "A folder" {
        what: "Opens a window in which you pick the folder of one mod that is unpacked already. It is read like a package, and the folder itself is not changed.",
        why: "You need not pack a mod again to bring it into the library.",
        when: "When you unpacked a mod yourself, or when you are making one of your own.",
    }
    PACKAGES = "Packages on this page" {
        what: "The packages that you brought here, with how far each of them has come. The list is forgotten when the manager is closed, what was imported is not.",
        why: "You see which mods are done and which still wait for you.",
        when: "While several packages are read or imported one after another.",
    }
    CLEAR_DONE = "Clear the finished ones" {
        what: "Takes the packages off this page that are in the library, and those that cannot be imported. No file is deleted, and the mods stay in the library.",
        why: "Only what still needs you is left in the list.",
        when: "After an import, before you bring the next mods.",
    }
    PACKAGE_LINE = "Package" {
        what: "A package on this page. A click shows what it brings. At the end of the line stands what comes next, or a sign: a clock while it waits, a tick once it is in the library, and a warning sign when it cannot be imported.",
        why: "You can look through one package while another one is still being read.",
        when: "When you want to see the files, the texts or the parts of this package.",
    }
    PUT_AWAY = "Take it off this page" {
        what: "Removes the package from this list and nothing else. The file stays where it is, and a mod that is in the library stays there. You can bring the package here again at any time.",
        why: "The list shows only what you still want to look at.",
        when: "When you looked at a package and do not want it, or when its import is done.",
    }
    CHOOSE_PART = "Choose" {
        what: "Shows this package with its parts, of which you have to pick at least one. Until then nothing of it would get into the game, so it cannot be imported.",
        why: "Many mods come in several versions in one package, and only you know which one you want.",
        when: "When this button stands where other packages have Import.",
    }
    IMPORT_ONE = "Import" {
        what: "Copies the files of this package into the library and switches the mod on in the open profile. A version that you have already is replaced, but kept, so that you can go back to it.",
        why: "It is the short way for a mod that you know, without opening it first.",
        when: "When its line shows nothing that worries you, such as files shared with other mods.",
    }
    IMPORT_ON = "Import and switch on" {
        what: "Copies the files of this package into the library and switches the mod on in the open profile. The game gets them at its next start with this profile. The package itself stays where it is.",
        why: "Nothing more is needed to play with the mod.",
        when: "When you have looked at the files below and want the mod in your next game.",
    }
    ONLY_LIBRARY = "Only into the library" {
        what: "Copies the files of this package into the library and leaves every profile as it is. The game does not get the mod until you switch it on.",
        why: "You can collect mods now and decide later which profile gets them.",
        when: "When you are not sure about a mod yet, or when it is for another profile.",
    }
    REPLACE = "Replace the one you have" {
        what: "Puts the files of this package into the library in place of those you have of this mod. The old version is kept, and the details of the mod lead back to it. Each profile keeps the mod on or off as it is.",
        why: "You get the newer version without changing the order or the rules of a profile.",
        when: "When you downloaded a newer version of a mod you have.",
    }
    NEEDS_CHOICE = "A choice is needed" {
        what: "The author packed several parts, and none of them is chosen yet. The import buttons appear as soon as you pick a part below.",
        why: "It keeps a mod out of the library that would do nothing in the game.",
        when: "Before the import, when a package comes in several versions or sizes.",
    }
    READING_PACKAGE = "Reading what it brings" {
        what: "The manager looks into the package and compares its files with those of the mods that are on. Nothing is written into the library or the game while it does.",
        why: "Afterwards you see every file with its place in the game.",
        when: "Right after you brought a package, and again after each choice of its parts.",
    }
    PUTTING_IN = "Putting it into the library" {
        what: "The files of the package are being copied into the library. If that fails, the library is put back as it was before.",
        why: "You can use the other pages in the meantime, and find the mod in the list once it is there.",
        when: "While an import runs, which takes longer for a large package.",
    }
    WAITS = "Waits for its turn" {
        what: "This import begins by itself as soon as the work before it is done. The words tell what that is, because only one piece of work runs at a time.",
        why: "You can ask for several imports and need not stay beside them.",
        when: "When you clicked an import button and nothing seems to happen.",
    }
    NOT_YET = "Not yet" {
        what: "Takes the import back before it begins. The package stays on this page and can be imported later. Nothing has been written until now.",
        why: "You can change your mind as long as the import waits.",
        when: "When you clicked too early and want to choose other parts first.",
    }
    REFUSED = "This cannot be imported" {
        what: "The package could not be read or imported, for the reason that stands here. Nothing of it was added to the library.",
        why: "The reason tells whether a password, a new download or another program is what you need.",
        when: "When the manager stops at a package: remove the cause, then click Read it again.",
    }
    PASSWORD = "Password" {
        what: "The password that the author gave the package. It stays in memory while the manager is open and is never written down. The Enter key reads the package with it.",
        why: "Without the right word nobody can look into such a package, the manager neither.",
        when: "When the reason above speaks of a password, which often stands on the page the package is from.",
    }
    READ_PACKAGE_AGAIN = "Read it again" {
        what: "Tries once more to read this package, with the password if you typed one. Nothing is imported by it.",
        why: "You need not take the package off the page and bring it back.",
        when: "After you typed the password, or when the download was not finished the first time.",
    }
    IN_LIBRARY = "It is in the library" {
        what: "The import is done, and the files of the mod lie in the library. The words tell whether it is on in the open profile. The game gets the files of a mod that is on at its next start.",
        why: "You know whether something is left to do before you play.",
        when: "Right after the import.",
    }
    WAITS_FOR_YOU = "Waits for your word" {
        what: "There is an installer in this package, or a whole archive or game folder. Such mods can change more than others, so the game does not start with this one until you have clicked Let it run.",
        why: "Nothing that goes that deep gets into your game without you knowing it.",
        when: "Before you play: look through the files, and ask yourself whether you trust the place they are from.",
    }
    LET_IT_RUN = "Let it run" {
        what: "Says that you have looked at this mod and agree to it. From then on the game starts with it like with any other mod. The files are not changed by this.",
        why: "The manager asks for this only once for each mod.",
        when: "When you know the files and trust the place where you got them.",
    }
    STEPS_LEFT = "Steps left for you" {
        what: "The mod has parts that the manager cannot put into the game, because another program has to do it. They are listed under To do by hand, and in the details of the mod, where you can tick them off.",
        why: "Without them the mod may be missing something in the game.",
        when: "Before you play with this mod for the first time.",
    }
    SWITCH_ON = "Switch it on" {
        what: "Turns this mod on in the open profile, so that the game gets its files at the next start. You can turn it off again in the list of mods.",
        why: "You need not look for it in the list first.",
        when: "When you put it only into the library and want to play with it after all.",
    }
    DETAILS = "Details" {
        what: "Opens the sheet of this mod with its files, texts, conflicts and notes. Opening it changes nothing.",
        why: "There you can go back to an earlier version, or change where its files go.",
        when: "When you want to know more about a mod that is in the library, or set it up.",
    }
    SHARES = "Files it shares" {
        what: "Mods that are on bring some of the same files, and the game can have only one copy of each. The last sentence tells whether this package would win them. You can choose the winner of each file later on the Content page.",
        why: "You see before the import which of your mods it would cover.",
        when: "When you add a mod that changes the same thing as one you have.",
    }
    PACKAGE_WARNING = "Warning about this package" {
        what: "Something that the manager noticed while it read the package. A warning does not stop the import.",
        why: "It often tells why a mod would not work as it is, for example because something is missing.",
        when: "Before you import, and again when the mod does not work in the game.",
    }
    PARTS = "Parts to choose from" {
        what: "The author packed several parts, and you choose which of them get into the game. The figures say how many are chosen and how many there are. After each click the package is read again, and nothing is written yet.",
        why: "You take only the versions and extras that you want.",
        when: "Before the import, and later by importing the same package again.",
    }
    ONE_OF = "One of" {
        what: "The parts in this line bring the same files, so only one of them can count. When you pick one, the others are taken out by themselves.",
        why: "You cannot mix up two versions that would cover each other.",
        when: "When a mod comes in several sizes or colours.",
    }
    PART = "Part of the package" {
        what: "One folder of the package that you can take or leave. A tick means that it is chosen, a plus that it is left out. Parts that are left out are kept in the library but do not get into the game.",
        why: "You decide what the mod changes, without touching its files.",
        when: "When the texts of the mod tell you to use only one of its folders.",
    }
    PACKAGE_NAME = "Name of the mod" {
        what: "What the mod is called, from what its author wrote into the package or from the name of its file. The tile beside it is made from this name.",
        why: "You recognise the mod by it, even when the file has an odd name.",
        when: "When you brought several packages and want to know which one you look at.",
    }
    PACKAGE_FACTS = "About this package" {
        what: "Who made the mod and which version it is, as far as the package says so, then the number of its files and how large they are together.",
        why: "The version tells you whether the package is newer than the mod you have.",
        when: "Before you replace a mod, or when you look for its author.",
    }
    ABOUT_MOD = "What the mod is" {
        what: "What the author says about the mod, from the data that came with the package. A long text is cut off here.",
        why: "You need not remember what you downloaded weeks ago.",
        when: "When the name of the package tells you nothing, or before you read more under Texts.",
    }
    PACKAGE_FILE = "File of the package" {
        what: "The name of the file or folder that you brought. The manager reads it from there and never changes it.",
        why: "You find the package again, or can delete it once the mod is in the library.",
        when: "When you want to know where a download lies.",
    }
    SIDE_FILES = "Goes into the game" {
        what: "Shows the files that the game would get, in the folders they go to. A warning sign marks those that a mod you have on brings too. You only look at them here.",
        why: "You see what a mod changes before you let it in.",
        when: "Before every import, and most of all when the mod is from a place you do not know.",
    }
    SIDE_STEPS = "To do by hand" {
        what: "Shows the parts of the package that another program has to put into the game, each with the reason. The manager keeps them in the library and leaves the rest to you.",
        why: "You know before the import whether a mod means work for you.",
        when: "Before you decide for a mod, and again right after the import.",
    }
    SIDE_TEXTS = "Texts" {
        what: "Shows the texts that came with the package, such as the instructions and the list of changes. You can read them here without unpacking anything.",
        why: "Many authors write there which other mods theirs needs.",
        when: "When you import a mod for the first time, or when it does not work.",
    }
    SIDE_ADVICE = "What the texts say" {
        what: "Shows the lines of the texts that say where files go or what the mod needs, with how the manager understands them. Some of them it follows by itself, the others wait until you click Follow this.",
        why: "You need not read a long text to find the sentence that matters.",
        when: "When some files of the package do not go where they should.",
    }
    SIDE_LEFT_OUT = "Stays in the library" {
        what: "Shows the files that do not get into the game: texts, pictures and the parts that you did not choose. The import keeps them in the library with the mod.",
        why: "You see whether something was left out that the mod needs.",
        when: "When a mod seems to bring too few files.",
    }
    KINDS = "Kinds of files" {
        what: "Of which kinds the files are that would get into the game, with the most frequent kind first. No more than five kinds are named.",
        why: "It tells quickly whether a mod changes pictures, sounds or how the game works.",
        when: "When you want to know roughly what a package does.",
    }
    BROUGHT_FOLDER = "Folder in the game" {
        what: "A folder of the game into which this package puts files. A click opens or closes it. The figure counts the files in it and in all folders below it, and the warning sign those that a mod you have on brings too.",
        why: "You see where the mod reaches into the game.",
        when: "When you look through a package before the import.",
    }
    BROUGHT_FILE = "File in the game" {
        what: "The game gets this file at this place when the mod is on. None of the mods that are on brings the same one. As long as you only look, nothing is written.",
        why: "It is a file that this mod does not take from another one.",
        when: "When you want to be sure that a package puts its files into the right folder.",
    }
    BROUGHT_SHARED = "File that you have already" {
        what: "This package and a mod that is on bring the same file, and the game can have only one copy of it. Below stands which one would win after the import. Nothing is lost, as both copies are kept in the library.",
        why: "You know which of your mods would show less of itself.",
        when: "When you add a mod that changes the same thing as another one.",
    }
    STEP_TOOL = "Program for this step" {
        what: "The program or the way that this file needs, because the manager cannot put it into the game by itself. This is only a sign and cannot be clicked.",
        why: "You know what to have ready before you begin.",
        when: "When you do the steps that are left after the import.",
    }
    STEP_FILE = "File for this step" {
        what: "The file that you have to use yourself, with the folder of the package it lies in. The reason stands below it. After the import it lies in the library with the mod.",
        why: "You find the right file among all the others.",
        when: "When the other program asks you which file to open.",
    }
    STEP_WORDS = "Words of the author" {
        what: "The line in the texts of the package that speaks of this file, word for word.",
        why: "It often says which version is the right one for your game.",
        when: "When you do not know how to do this step.",
    }
    LEFT_OUT_FILE = "File that is not used" {
        what: "This figure is the size of the file. Behind it stand its name and the folder of the package it lies in. It is kept in the library and does not get into the game.",
        why: "A large file that stays out can be a part that you forgot to choose.",
        when: "When you miss something in the game that the page of the mod shows.",
    }
    DOWNLOADS = "Your downloads" {
        what: "The packages in the folder that your browser saves into, the newest first. The list renews itself every few seconds. Folders in it are not looked into, and of a package in several files only the first is listed.",
        why: "A mod is one click away as soon as its download ends.",
        when: "Right after a download, or when you look for a mod that you saved earlier.",
    }
    READING_FOLDER = "Reading the folder" {
        what: "The manager looks which packages lie in this folder. It reads only their names, sizes and dates, and changes nothing.",
        why: "The list stands here as soon as this is done.",
        when: "When you open this page, or when you have chosen another folder.",
    }
    OTHER_FOLDER = "Look into another folder" {
        what: "Opens a window in which you choose the folder whose packages are listed here. The choice is remembered. No file is moved.",
        why: "Everything you download for the game is listed, even when it is not in the usual place.",
        when: "When your browser saves into another folder, or when you collect your mods in one.",
    }
    USUAL_FOLDER = "Look into the Downloads folder again" {
        what: "Goes back from the folder that you chose to the usual one for downloads. Your own folder and its files stay as they are.",
        why: "You need not look for the usual folder yourself.",
        when: "When your next mods are in the usual place again.",
    }
    SEARCH_DOWNLOADS = "Find a download" {
        what: "Shows only the downloads that have all your words in their name. The words can stand in any order, and capital letters make no difference.",
        why: "You find one package in a folder full of other files.",
        when: "When you know a part of the name but not when you saved it.",
    }
    DOWNLOAD = "Download" {
        what: "A package in this folder, with when it was saved and how large it is. A click brings it to this page, where it is read and shown. Nothing is imported by it, and the file stays where it is.",
        why: "You need not open the folder to bring a mod here.",
        when: "When you want to see what is in a package that you downloaded.",
    }
    IMPORTED_LAST = "Imported last" {
        what: "The mods that came into the library last, each with the time of its last import and whether it is on in the open profile. No more than 14 are listed.",
        why: "You find a new mod again without searching the whole list.",
        when: "When something is wrong in the game since you added a mod.",
    }
    IMPORTED_MOD = "Mod that was imported" {
        what: "A mod from your last imports. Its sign is coloured while it is on in the open profile, and grey while it is off or only in the library. The button at the right opens its details.",
        why: "You see whether you will meet the new mod in your next game.",
        when: "When you forgot to turn on something that you imported.",
    }
    ADOPT = "Mods that are already in the game folder" {
        what: "Finds mods that somebody put into the game folder by hand, and makes a profile of them if you want. Looking for them changes nothing. A click opens or closes this part.",
        why: "You can go on with a game that was modded before, without starting all over.",
        when: "When you use the manager for the first time with a game that has mods already.",
    }
    FIND_INSTALLED = "Discover installed mods" {
        what: "Looks through the game folder for folders of mods, files of loaders and changed files, and lists them below. Nothing is copied, moved or changed.",
        why: "You learn what lies in the game folder before you decide anything.",
        when: "Before you make a profile of an old setup, or when you do not remember what is in it.",
    }
    FOUND_FOLDERS = "Mod folders" {
        what: "How many folders with a mod were found in the game folder. Each of them is listed below and becomes one mod of the new profile.",
        why: "If it is far from what you expect, the mods may have been put somewhere else.",
        when: "Right after the search, before you make the profile.",
    }
    LOADER_FILES = "Loader files" {
        what: "How many files and folders were found that load mods when the game starts. They are only counted here and do not become part of the profile.",
        why: "A figure of 0 tells you that the mods in the folder may not be loaded at all.",
        when: "When you want to know whether the old setup could work.",
    }
    ROOT_PLUGINS = "Plugins at the root" {
        what: "How many plugins lie right beside the program of the game, and not in a folder for mods. They are only counted here and do not become part of the profile.",
        why: "They go on working beside the profile, and can get in the way of the same plugin in a mod.",
        when: "When the game does something that no mod of the profile explains.",
    }
    CHANGED_FILES = "Changed files" {
        what: "How many of the files that mods often replace are there in the game folder. The manager cannot tell whether they were really changed, because an untouched game has some of them too.",
        why: "It is a hint of how much of the old setup lies outside the folders for mods.",
        when: "When you think about a fresh copy of the game before you make the profile.",
    }
    FOUND_FOLDER = "Folder with a mod" {
        what: "A folder that was found in the game. Beside it stands the mod of your library that it seems to be, with how sure that is, and the number of its files. The profile uses the mod, or the folder itself where none fits.",
        why: "You can see whether a folder was taken for the wrong mod.",
        when: "Before you make the profile, most of all where the figure is low.",
    }
    ADOPT_NAME = "Name of the profile" {
        what: "The name of the new profile. If you leave it empty, the manager makes up one that begins with adopted. A name that exists already is refused, unless Merge is on.",
        why: "You find the old setup again among your profiles.",
        when: "Before you click Make a profile of them.",
    }
    ACTIVATE = "Activate" {
        what: "Makes the profile the active one as soon as it is made. The active profile is the one that is used when the game is started from Steam.",
        why: "The game goes on with the mods it had, without another step.",
        when: "When you want to play with the old setup right away.",
    }
    MERGE = "Merge" {
        what: "Adds the folders to the profile whose name you typed, if it exists already. Only those that it does not have yet are added. While this is off, a name that exists is refused.",
        why: "You can bring a profile up to date without making a second one.",
        when: "When you put more mods into the game folder by hand since the last time.",
    }
    MAKE_PROFILE = "Make a profile of them" {
        what: "Writes a profile with the folders of this list. A folder that fits no mod of your library is used from where it lies, so keep it there. No file of the game folder is copied, moved or deleted.",
        why: "Afterwards you can turn each of these mods on and off here.",
        when: "When the list above looks right.",
    }
    ADVICE_KIND = "What the line asks for" {
        what: "How the manager understands this line of the text. Green means that it is quite sure, blue that you should read the line yourself, and orange that it is a warning.",
        why: "You see which lines need your eyes.",
        when: "Before you click Follow this, or when the mod does not work.",
    }
    ADVICE_MOVE = "From where to where" {
        what: "Before the arrow stands the file or folder of the package, and behind it the place in the game where the text wants it.",
        why: "You can compare it with where the manager puts the files by itself.",
        when: "When you wonder whether to follow the text.",
    }
    FOLLOW = "Follow this" {
        what: "Writes this place into the settings of the mod. From the next start on these files are put there too, beside what the mod brings already. You can change it in the details of the mod.",
        why: "You do what the author asks without copying a file yourself.",
        when: "When a file of the mod is missing in the game and the text tells where it belongs.",
    }
    ADVICE_QUOTE = "The line of the text" {
        what: "What the author wrote, word for word. A long passage is cut off on the page and stands here as a whole.",
        why: "You can judge for yourself whether the manager understood it.",
        when: "When the short words above it seem wrong to you.",
    }
    ADVICE_PLACE = "Where this stands" {
        what: "The text of the package and the line in it that these words are from.",
        why: "The sentences around it often say more, such as for which version it holds.",
        when: "When you want to read on: the same text is listed under Texts.",
    }
    HOW_FOLLOWED = "How they were followed" {
        what: "What the manager made of the words of the author when it chose the places of the files. A click opens or closes the notes.",
        why: "You can see why a file goes to a certain folder, or why a line was passed over.",
        when: "When a file is not where the instructions want it.",
    }
}
