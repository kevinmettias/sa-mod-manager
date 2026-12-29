//! What is said about the Content page and its list of files.

hints! {
    CONTENT = "Content" {
        what: "Lists every file that the mods of the open profile put into the game folder when you play, with the mod each one comes from. Nothing on this page copies or deletes a file.",
        why: "You see what the game will get before it starts, and which mod wins where two bring the same file.",
        when: "When a mod does not show up in the game, or when you want to know what a mod changes.",
    }
    READ_AGAIN = "Read again" {
        what: "Reads the folders of all mods that are on once more and builds this list anew. The files are only looked at, none of them is changed.",
        why: "The list then matches the disk, also after changes from outside the manager.",
        when: "After you added, deleted or edited files in the folder of a mod yourself.",
    }
    READING = "Reading the files" {
        what: "The manager is looking through the folders of every mod that is on. What it finds appears by itself once this is done.",
        why: "You know that the page is not broken, and you can use the other pages meanwhile.",
        when: "Shortly after the start, and after you switched to another profile or game.",
    }
    NOT_COMPARED = "The files could not be compared" {
        what: "The files of the mods could not be read, so the manager cannot say what they bring and which one wins. The reason stands below.",
        why: "The reason tells you what is in the way, which is where to begin.",
        when: "When nothing is listed here: remove the cause, then click Read again on the Content page.",
    }
    NOT_READ = "Mods that were not read" {
        what: "These mods are on in the profile, but their files could not be found in the library. This list cannot say what they bring.",
        why: "You know that the list is not complete, and which mods are missing in it.",
        when: "When a file that you expect is not listed, since importing the mod again brings its files back.",
    }
    ALL_KINDS = "All" {
        what: "Shows the files of every kind. The figure says how many files the mods of this profile bring together. A file that two mods bring counts once.",
        why: "It is the way back from a single kind, and the figure tells how much the profile changes.",
        when: "When you have looked through one kind and want to see everything again.",
    }
    KIND = "Kind of file" {
        what: "Shows only the files of this kind. The figure says how many of them the mods of this profile bring. A kind without files has no button here.",
        why: "A long list becomes short, and some kinds are shown in a table that fits them better.",
        when: "When you look for one thing, such as the sounds or the settings that your mods bring.",
    }
    ABOUT_KIND = "What this kind is" {
        what: "Tells what files of the chosen kind are for. The words come with the package of the game, because the kinds differ from game to game.",
        why: "You know what such a file does before you decide which mod may bring it.",
        when: "When the name of a kind tells you nothing yet.",
    }
    SEARCH_FILES = "Search the files" {
        what: "Shows only files whose path or whose mod has these letters in it, in one piece. Capital letters make no difference. It looks within the kind that is chosen above.",
        why: "You find one file among thousands without opening a single folder.",
        when: "When a crash report or a text names a file, and you want to know which mod brings it.",
    }
    BY_FOLDER = "By folder" {
        what: "Lists the files in the folders of the game they go to. Folders open and close with a click, and at the right stands the mod whose copy is used.",
        why: "You see which mods meet in the same place.",
        when: "When you know where in the game something belongs and want to see who changes it.",
    }
    BY_MOD = "By mod" {
        what: "Lists the mods in the order of the profile, and below each one all files it brings, also those that another mod wins.",
        why: "You see how much a mod really adds, and how much of it is covered by others.",
        when: "When you wonder whether a mod is worth keeping, or what goes away when you turn it off.",
    }
    SHARED = "Shared" {
        what: "Shows only the files that more than one mod brings. Another click shows all files again. The figure counts them in the whole profile.",
        why: "The game can use only one copy of such a file, so these are the places where mods get in each other's way.",
        when: "When a mod has no effect, or when two mods do not go together.",
    }
    OPEN_ALL = "Open every folder" {
        what: "Opens all folders and mods of this list, so that every file has a line of its own.",
        why: "You can look through everything by scrolling, without a click for each folder.",
        when: "When the list is short, or when you do not know in which folder to look.",
    }
    CLOSE_ALL = "Close every folder" {
        what: "Closes all folders and mods of this list. Only the lines are hidden, the files stay as they are.",
        why: "The list shrinks to its top level, where the figures of the folders stand below each other.",
        when: "When you opened a lot and have lost the overview.",
    }
    FILES_SHOWN = "Files that are listed" {
        what: "How many files the list shows now, and how many the chosen kind has in all. The others are hidden by the search or by Shared.",
        why: "A shortened list can look like a complete one, and this figure tells them apart.",
        when: "When a file seems to be missing: empty the search and turn Shared off to see all of them.",
    }
    IN_LOADER_FOLDERS = "Files in several folders of the loader" {
        what: "How many files lie in more than one of the folders that the loader reads. It takes the copy from the folder with the highest number.",
        why: "A folder with a low number can be covered by another one without any message in the game.",
        when: "When a mod in one of these folders does nothing.",
    }
    CHANGE_NUMBERS = "Change the numbers" {
        what: "Opens the page of the loader, where each folder has a number. This click only leads there and changes nothing.",
        why: "There you see which folders have the same files, and can let one of them win.",
        when: "When the game shows the wrong one of two mods.",
    }
    FOLDER = "Folder" {
        what: "A folder of the game into which mods put files. A click opens or closes it, a right click offers to copy its path. The figure counts its files with those of all folders below it, and the warning sign those that several mods bring.",
        why: "You see which mods meet in one place without opening every folder.",
        when: "When you want to know who changes a certain part of the game.",
    }
    MOD_IN_LIST = "Mod" {
        what: "A mod with every file it brings. A click opens or closes it, a right click leads to its details. At the right stand the kinds of its files, and how many of the shared files it wins.",
        why: "A mod that wins few of its shared files shows little of itself in the game.",
        when: "When a mod is on and you see nothing of it.",
    }
    FILE = "File" {
        what: "A file that the game folder gets at this place when you play with this profile. No other mod brings it, so there is nothing to decide. A right click opens its menu.",
        why: "The path tells where the file goes, and the mod tells where to look when it causes trouble.",
        when: "When a crash report or the text of a mod names this file.",
    }
    SHARED_FILE = "File of several mods" {
        what: "More than one mod brings this file, and the game can have only one copy of it. The line names the mod whose copy is used. The files of the others are kept in the library. A right click opens its menu.",
        why: "You can decide file by file which mod counts, and leave the order of the mods alone.",
        when: "When the wrong version of something shows up in the game.",
    }
    UNDECIDED_FILE = "File without a winner" {
        what: "Rules of this profile name different mods for this file, and they cancel each other out. No mod puts it into the game.",
        why: "It explains why none of these mods has an effect here.",
        when: "When a line is marked in red: open “Files with a fixed winner” on the Play page and keep only one of the rules.",
    }
    FILE_MENU = "More for this file" {
        what: "Opens the menu of this file. It copies the path, leads to the details of the mods that bring the file, and lets you choose the winner where several mods of the profile have it.",
        why: "It is the same menu as with a right click on the line, and easier to find.",
        when: "When you found the file you were looking for and want to do something with it.",
    }
    OPEN_OR_CLOSE = "Open or close" {
        what: "Shows or hides what is in this folder or mod. It does the same as a click on the line.",
        why: "You keep only those folders open that you want to look at.",
        when: "When this menu is open already and you only want to look inside.",
    }
    MOD_DETAILS = "Details of the mod" {
        what: "Opens the sheet of this mod with its files, its texts, its conflicts and your notes. Opening it changes nothing.",
        why: "Everything about one mod is in one place, and there you can also change where its files go.",
        when: "When you found the mod behind a file and want to know more about it.",
    }
    COPY_TARGET = "Copy the path" {
        what: "Puts the path of this file or folder into the clipboard. It begins inside the game folder and has no drive letter.",
        why: "You can paste it into a search, a rule of the profile or a message without a typing mistake.",
        when: "When you want to write a rule for this file, or ask somebody about it.",
    }
    WHO_WINS = "Which mod wins this file" {
        what: "The mods that bring this file. The one that loads last stands at the top and wins, unless a rule says otherwise. The one that wins now is marked.",
        why: "You see all who want this place, and can give it to another one with a click.",
        when: "When two mods change the same thing and you like the other version better.",
    }
    LET_WIN = "Let this mod win" {
        what: "Gives this file to this mod from the next start on. It is written into the open profile as a rule. No file of a mod is changed, and the same menu takes the rule back.",
        why: "You settle one file and leave all others as they are.",
        when: "When you like most of one mod but want this one thing from another.",
    }
    BY_ORDER = "Go by the order of the mods again" {
        what: "Deletes the rule that you made for this file. The order of the mods decides again, as it does for files without a rule.",
        why: "The fewer exceptions there are, the easier it is to see why a mod wins.",
        when: "When you changed the order of the mods, or no longer need this exception.",
    }
    WIDE_RULE = "A rule for several files" {
        what: "A rule of this profile covers this file together with others, so the choice above is off. You can remove the rule under “Files with a fixed winner” on the Play page.",
        why: "A second rule for this file alone could name another mod, and then no copy would be used at all.",
        when: "When you want to choose the winner of this file and the names cannot be clicked.",
    }
    LOADER_WARNED = "Warnings of the last run" {
        what: "The loader wrote into its log that something was not loaded as it should be. It goes on after each of these lines, so the game can have started all the same.",
        why: "A mod that was left out is often named here, together with the file that is at fault.",
        when: "When a mod does nothing in the game, or after the first start with a new mod.",
    }
    LOADER_LINE = "Line from the log" {
        what: "One line of the log, word for word as the loader wrote it when the game last ran.",
        why: "These words can be searched for, because others have often met the same line.",
        when: "When you ask for help or look on the page of the mod for a known problem.",
    }
    MORE_LINES = "More in the log" {
        what: "This page shows only the first lines. The others are in the log file of the loader in the game folder.",
        why: "The first problem often causes those that follow, so it is the one to solve first.",
        when: "When the lines above do not name the mod you are looking for.",
    }
    USUAL_LINES = "Lines that are no problem" {
        what: "The loader writes these lines on every run, also when all is well. The package of the game knows them and gives the reason for each. A click opens or closes the list.",
        why: "You need not look for a mistake where there is none.",
        when: "When you read the log yourself and one of these lines worried you.",
    }
    USUAL_LINE = "Line that is no problem" {
        what: "One line that the loader writes on every run, and below it the reason why it does. It is not counted as a warning.",
        why: "You can leave it aside when you read the log.",
        when: "When you want to know what a line in the log means, although the game runs well.",
    }
    SCRIPT_HEALTH = "Health of the scripts" {
        what: "What is wrong with the scripts that lie in the game folder itself, as the last reading of the files found it. The list below shows the files of the profile instead. A click opens or closes this part.",
        why: "A script that lacks a helper can stop the game, and here you find out which script it is.",
        when: "After a crash, or when a script does not react to its key.",
    }
    REFUSED_PLUGINS = "Plugins that are not loaded" {
        what: "Helper files for scripts that lie in the game folder and are refused when the game starts, because a newer one has taken their place. The figure says how many there are.",
        why: "You know that these files have no effect, even though they are there.",
        when: "When a script still asks for one of them, so that you can look for a newer version of that script.",
    }
    REFUSED_PLUGIN = "Plugin that is not loaded" {
        what: "This file lies in the game folder, but it is refused at the start, because a newer plugin has taken its place.",
        why: "Its name helps you to find the mod that brought it.",
        when: "When you clean up the game folder, or when a script asks for this plugin.",
    }
    DOUBLE_TEXTS = "Texts with the same name" {
        what: "Scripts keep their texts in files, and each text has a name. Here several files use one name, and the text of the file that is read last is the one you see. Each line gives the name and the files.",
        why: "It explains why a menu or a message shows the words of another mod.",
        when: "When a script shows a text that does not belong to it.",
    }
    DOUBLE_TEXT = "Text with several files" {
        what: "The name of one text, and behind it the files that each have words for it. Only the words of the file that is read last are shown.",
        why: "The names of the files tell you which mods are in each other's way.",
        when: "When you look for the mod whose text covers that of another.",
    }
    SCRIPT_NEEDS = "Scripts to look at" {
        what: "Scripts that need a plugin which is not there, marked with MISSING, and scripts that reach into the memory or the files of the computer, marked with elevated. The second is no mistake, only good to know.",
        why: "A missing plugin is a common reason for a crash, and its name tells you what to download.",
        when: "When a script does nothing and you want to know which plugin to install for it.",
    }
    SCRIPT_LACKS = "Script without its plugin" {
        what: "This script calls on a plugin that is not in the game folder. The plugins that are missing stand behind the word MISSING.",
        why: "You need not guess why the script fails, because the missing file has a name.",
        when: "Before you play with this script: look for the plugin on the page the script is from, and import it.",
    }
    SCRIPT_REACH = "Script with more access" {
        what: "This script does more than most: it changes the memory of the game, loads other programs or works with files on the disk. Which of these it does stands behind its name.",
        why: "Good scripts need this too, but you should trust the place where you got it.",
        when: "When you do not know where this script is from, or when the game crashes since you have it.",
    }
    GROUP = "Group of files" {
        what: "Files that belong together under one heading. A click opens or closes the group. Behind its name stands how many files it has, and how many of them more than one mod brings.",
        why: "Each group can be looked at by itself, which keeps a long list readable.",
        when: "When you want to see the files of one folder or one mod and hide the rest.",
    }
    SECTION = "Part of the list" {
        what: "One part of the files of this kind, as the package of the game sorts them. The figure beside the title counts the lines below. A file that stands in the line of another one is not counted.",
        why: "Files with different jobs are kept apart, so you do not mistake one for the other.",
        when: "When you want to know whether the part you need is there at all.",
    }
    MORE_ROWS = "Files that are not shown" {
        what: "The table ends after 3,000 lines. The files that do not fit in are there and are used all the same, they only have no line here.",
        why: "The page stays quick even with a very large mod.",
        when: "When the file you want is not in the table: type a part of its name into the search above.",
    }
    COLUMN_KIND = "Kind" {
        what: "This column tells what kind of file it is, such as a picture, a sound or a setting.",
        why: "You see what a file is for without knowing its ending.",
        when: "When files of several kinds stand in one table.",
    }
    COLUMN_FILE = "File" {
        what: "This column has the path of the file inside the game folder. The folders are grey and its own name is bright. Where it is too long, the first folders are left out.",
        why: "You see where the file goes, and can find it there while the game runs.",
        when: "When you compare the list with the instructions of a mod.",
    }
    COLUMN_WINNER = "Winner" {
        what: "This column names the mod whose copy of the file the game gets. It is coloured where other mods bring the same file and lose.",
        why: "It tells you which mod you really see in the game.",
        when: "When two mods change the same thing and you want to know which one counts.",
    }
    COLUMN_COMPANIONS = "Companions" {
        what: "This column has the files that belong to the one in the same line, because they lie beside it and have the same name. Often they hold its settings or its texts.",
        why: "You see at once whether a file has settings that you can change.",
        when: "When you look for the settings of a script or plugin.",
    }
    COLUMN_OVERWRITES = "Overwrites" {
        what: "This column names the mods that bring the same file and lose it to the winner. Their copies stay in the library and are not used. It is only there when a file is shared.",
        why: "It shows which mods lose a part of themselves in this profile.",
        when: "When a mod from this column does not look as it should in the game.",
    }
}
