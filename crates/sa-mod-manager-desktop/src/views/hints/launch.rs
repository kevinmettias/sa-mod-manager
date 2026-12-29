//! What is said about the Play page: how the game is started, its environment and its runs.

hints! {
    FILES_AND_SETTINGS = "Files and settings of this profile" {
        what: "Rules that belong to the open profile only: files that are left out, hidden or taken from a certain mod, and lines that are changed in settings files. Every rule can be taken away again.",
        why: "You can settle a quarrel between mods without changing any of the mods.",
        when: "When two mods do not get along, or when only one file of a mod is in your way.",
    }
    OTHER_WAYS = "Other ways to play" {
        what: "Ways to start the game that this profile is not set to now, and the tools you added. What is started from here runs once and leaves the chosen way as it is.",
        why: "You can try another way without giving up the one that works.",
        when: "When something goes wrong in the game and you want to know whether the way it is started matters.",
    }
    GAME_FOLDER_NOW = "In the game folder" {
        what: "What lies in the folder of the game right now: the programs and loaders it needs, files that no mod of this profile brings, and what earlier runs left behind.",
        why: "It tells a clean game folder from one with leftovers in it.",
        when: "When the game behaves as if a mod was still on, or before you ask somebody for help.",
    }

    LAUNCH_OPTIONS = "How it is launched" {
        what: "How the mods get to the game, and which saves the game finds, when you press Play. The way for the mods is kept with this profile. The saves are chosen for the next launch only.",
        why: "Speed, disk space and the safety of your game files can be weighed for each profile.",
        when: "Once when you set up a profile, and again when the game folder has to stay untouched.",
    }
    WAY_OF_MODS = "Mods" {
        what: "How the files of the mods reach the game: copied into its folder for the run, in a second copy of the whole game, or laid over it while it runs. The choice is kept with this profile.",
        why: "The same mods can be played the quick way, or the way that never touches your game.",
        when: "When you set up a profile. If you are not sure, keep “In the game folder”, which every new profile starts with.",
    }
    MODE_IN_GAME_FOLDER = "In the game folder" {
        what: "Copies the files of the mods into the folder of the game for the run. Files of the game that they replace are kept aside first. When the game ends, the mods are taken out and the old files are put back.",
        why: "It needs no second copy of the game and no other program.",
        when: "For everyday play. Choose another way when the folder of the game must not change at all.",
    }
    MODE_ISOLATED = "Isolated" {
        what: "Plays from a second copy of the game, which the manager makes beside the first and puts the mods into. The first launch takes some minutes and can need much disk space. The copy is made anew when the profile or the game changed.",
        why: "The game you installed stays as it is, even when the computer stops in the middle of a run.",
        when: "When you try risky mods, or also want to play the same game without any.",
    }
    MODE_VIRTUAL = "Virtual files" {
        what: "Lays the mods over the game while it runs: the game sees them in its folder although nothing was copied there. It needs an extra program that is not part of the manager, and it is experimental.",
        why: "No mod has to be copied before the start, and none has to be taken out afterwards.",
        when: "When a profile is so large that copying it takes long, and you do not mind trying something new.",
    }
    SAVES_OF_LAUNCH = "Saves" {
        what: "Which saves the game finds when it starts the next time. The choice counts for one launch. After that it is the default vault again.",
        why: "Each playthrough can keep saves of its own, so that mods cannot spoil the saves of another one.",
        when: "Before you start a profile whose mods change what is written into a save.",
    }
    SAVES_DEFAULT = "Saves of this profile" {
        what: "Isolated and virtual launches get a place for the saves of this profile alone. The first time you are asked whether to take over the saves you have or to start empty. In the game folder, your usual saves are used.",
        why: "You need not think about saves: they are kept apart wherever the game is kept apart.",
        when: "Nearly always. Choose something else only if this launch shall use other saves.",
    }
    SAVES_SHARED = "Shared saves" {
        what: "The game reads and writes its usual save folder, as it does without the manager. The manager swaps nothing before the start and puts nothing back afterwards.",
        why: "Every way of playing sees the same saves.",
        when: "When an isolated or virtual launch shall go on with your usual playthrough.",
    }
    SAVES_NAMED = "A save set" {
        what: "A group of saves with a name of its own. It is put in place before the game starts, your progress is kept in it, and your usual saves are put back when the game ends.",
        why: "A second playthrough cannot overwrite the first one.",
        when: "When you play the game twice side by side, or somebody else plays on this computer.",
    }
    CLOUD_SAVES = "Allow a save folder that a cloud service keeps in step" {
        what: "The manager does not swap saves in a folder of OneDrive, Dropbox or Google Drive, as both could write there at the same moment. This allows it all the same. It is remembered, also for a start from Steam.",
        why: "Save sets then work although your documents are in a cloud folder.",
        when: "When a launch stops because of the cloud folder. Pause the cloud service while you play, or saves can get mixed up.",
    }

    BEFORE_PLAY = "Before you play" {
        what: "A look at the profile before the game starts: whether something is in the way, and what would be put into the game. The switches below say how strict the start is.",
        why: "What is missing is found here in a moment, and not by a crash after the loading screen.",
        when: "After you added, removed or reordered mods.",
    }
    CHECK_PROBLEMS = "Check for problems" {
        what: "Goes through the mods that are on: missing requirements, mods that exclude each other, a wrong order, files that are gone. The result is shown below. Nothing is changed.",
        why: "You learn what would stop Play, and what may make trouble, without waiting for the game.",
        when: "After you changed the mods of the profile, or when Play refuses to start.",
    }
    PREVIEW_CHANGES = "Preview changes" {
        what: "Works out what a launch would copy into the game: how many files, how much, from which mods, and what is left out. Nothing is written.",
        why: "It shows whether a mod really brings something, and which one is the largest.",
        when: "Before the first start of a new profile, or when you wonder what a mod adds.",
    }
    CHECK_CLEAR = "Nothing stands in the way" {
        what: "The check found nothing that stops a launch. Warnings, if there are any, are listed below. They do not stop it either.",
        why: "You can press Play and need not expect the manager to refuse.",
        when: "Right after a check. Check again when you change the mods, as this is not renewed by itself.",
    }
    CHECK_BLOCKER = "It stands in the way" {
        what: "Something that stops Play, in the words of the check. Mostly it names the mod or the file that it is about.",
        why: "It is said before anything is copied, so the folder of the game stays clean.",
        when: "Put it right before you play, for instance by turning the named mod on or off. The last switch of this card lets you play all the same.",
    }
    CHECK_WARNING = "A warning of the check" {
        what: "Something that does not stop Play but may make trouble, such as a game that was updated after the mods were made for it.",
        why: "When the game misbehaves, these are the first things to look at.",
        when: "Read them after every change of the mods. Those that you know already can stay.",
    }
    PLANNED_FILES = "Files" {
        what: "So many files a launch copies into the game, from all mods of the profile together. Files that are skipped, that give way to another mod or that are there already are not counted.",
        why: "A number that is much too small shows that a mod brings nothing.",
        when: "After “Preview changes”, to see at a glance how much the profile does to the game.",
    }
    PLANNED_SIZE = "Size" {
        what: "How much disk space the files take that a launch copies into the game.",
        why: "It tells why a start takes a while, and whether the drive has room for it.",
        when: "When starting takes long, or the drive of the game is nearly full.",
    }
    PLANNED_MODS = "From mods" {
        what: "How many mods take part in the launch. What each of them brings is listed below, the largest first.",
        why: "Compared with the number of mods that are on, it shows whether one of them does nothing.",
        when: "When a mod has no effect and you want to know whether it takes part at all.",
    }
    PLANNED_SHARED = "In several mods" {
        what: "So many files are brought by more than one mod. Only one copy can be used: that of the mod that comes later in the order, or of the mod you chose under “Files with a fixed winner”.",
        why: "Here mods can cancel each other out without a message.",
        when: "When a mod works only in part. A high number is normal for mods that belong together.",
    }
    PLANNED_MISSING = "Parts that are gone" {
        what: "These folders or files of a mod should be copied but are no longer where the manager keeps the mod, so the game starts without them.",
        why: "A mod with half of its files can crash the game, and this names the half that is missing.",
        when: "When you moved or deleted files of a mod by hand. Import the mod again to put it right.",
    }
    BROUGHT_MOD = "What a mod brings" {
        what: "One mod with the number and the size of the files it puts into the game. The bar compares it with the largest mod of the profile. A click opens the details of the mod.",
        why: "You see which mods make the start slow or fill the drive.",
        when: "When you want to make a profile smaller, or a mod brings less than you expect.",
    }
    LEFT_OUT = "What is not copied" {
        what: "Files that this launch leaves alone, and why: a rule of the profile skips them, another mod brings the same file and comes later, or the very same file is in the game folder already.",
        why: "Nothing is left out without a word.",
        when: "When you miss a file of a mod in the game.",
    }
    LOADER_PROFILE = "Let the loader use this profile" {
        what: "At the launch, writes this profile into the settings file of the loader, which brings mods into the game while it starts, and notes that so it can be taken back. The loader then keeps its priorities and hidden files even when the game is started without the manager.",
        why: "The order of the mods is the same whichever way the game is started.",
        when: "When you sometimes start the game outside the manager and want the same mods there.",
    }
    FORCE_PLAY = "Play even if a check fails" {
        what: "Play starts the game although the check found something that would stop it. What was passed over is written into the record of the run. It goes off by itself when you open another profile or game.",
        why: "You are not locked out when you know better than the check.",
        when: "When you have read what stands in the way and are sure that it does no harm. The game can crash if you are wrong.",
    }

    TOOLS = "Run targets and tools" {
        what: "Programs that you want to start from the manager besides the game, such as a map editor or an archive tool. They stand in the menu beside the Play button at the top.",
        why: "Everything you need for modding is started from one place.",
        when: "When you use the same helper program again and again.",
    }
    TOOL_ROW = "A tool you added" {
        what: "One of your own programs, with where it lies and what it is told at its start. Choose it in the menu beside the Play button to start it.",
        why: "You need not look for the program in its folder.",
        when: "Look here when a tool does not start: its path may have changed.",
    }
    TOOL_REMOVE = "Remove the tool" {
        what: "Takes this entry off the list and out of the menu beside the Play button. The program itself stays where it is. You are not asked first, but it is quickly added again.",
        why: "The menu keeps only what you use.",
        when: "When you no longer use the tool, or it was moved and you want to add it anew.",
    }
    TOOL_NAME = "Name" {
        what: "What the tool is called in the menu beside the Play button. Any words will do. It is filled in from the file when you choose one with “Browse…” and this is still empty.",
        why: "A clear name is found faster than the name of a file.",
        when: "Fill it in before you press “Add tool”, which needs a name and a path.",
    }
    TOOL_ARGS = "Args" {
        what: "Extra words that the program gets at its start, also called arguments. They mostly begin with a minus sign and switch something on. It may stay empty.",
        why: "Many programs open a file or skip a question when they are told to in this way.",
        when: "Only when the guide of the tool names such words.",
    }
    TOOL_PATH = "Path" {
        what: "Where the program lies on your computer, with its folders and its name, down to the .exe. “Browse…” fills it in for you.",
        why: "The manager finds the program without searching the drive.",
        when: "For every tool you add. Choosing the file is easier than typing this.",
    }
    TOOL_BROWSE = "Browse…" {
        what: "Opens the file window of Windows, where you choose the program. Its path is filled in here, and its name too if you have not written one.",
        why: "You need not type a long path without a mistake.",
        when: "Whenever you add a tool.",
    }
    TOOL_ADD = "Add tool" {
        what: "Puts the program with this name, path and arguments on the list and into the menu beside the Play button. It is not started yet, and it is kept for the next time you open the manager.",
        why: "One click starts it from now on.",
        when: "When name and path are filled in.",
    }

    WINNERS = "Files with a fixed winner" {
        what: "Rules that give one file, or a group of files, to a certain mod when several mods bring it. The other mods' copies of it are not used. All other files still follow the order of the mods.",
        why: "You can take the best part of each mod, which the order alone cannot do.",
        when: "When two mods are fine together except for a few files.",
    }
    WINNER_FILE = "File that several mods bring" {
        what: "The path of the file as seen from the folder of the game, or only its name, which then counts in every folder. A star stands for any letters, a question mark for one. Capitals make no difference.",
        why: "One rule can cover a single file or a whole group.",
        when: "Take the path from the list of shared files on the Content page, so that it is spelled right.",
    }
    WINNER_MOD = "Mod that wins" {
        what: "The short name, or id, by which the manager knows the mod whose copy shall be used. The mod has to be in this profile.",
        why: "It says clearly which of the copies you want.",
        when: "The id stands in the details of the mod in the Library.",
    }
    WINNER_SET = "Set winner" {
        what: "Keeps the rule in this profile. It takes the place of an earlier rule for the same file and counts from the next launch on. No file of a mod is changed.",
        why: "A quarrel over a file is settled once and for all launches.",
        when: "When both fields are filled in.",
    }

    HIDDEN_FILES = "Files hidden from the loader" {
        what: "Files that stay in their folder, but that the loader, which brings mods into the game while it starts, does not load in this profile. The rules are written into the settings of the loader.",
        why: "A mod can be used without the part of it that makes trouble, and nothing is deleted.",
        when: "When a single file of a mod in the loader's folder crashes the game or looks wrong.",
    }
    HIDDEN_FIELD = "File to hide" {
        what: "The name of the file that the loader shall pass over. A star stands for any letters, so *.txt hides every text file.",
        why: "One line is enough for a file, or for all files of a kind.",
        when: "When you know which file it is, for instance from the log of the loader.",
    }
    HIDDEN_ADD = "Ignore file" {
        what: "Adds the rule to this profile. The loader passes over the file at the next start of the game. Take the rule away again and the file is loaded as before.",
        why: "You can try what the game is like without the file.",
        when: "When you look for the file that causes a problem, one after the other.",
    }

    SKIPPED_FILES = "Files skipped in this profile" {
        what: "Files of the mods that a launch of this profile never copies into the game. The mod keeps them, and other profiles still use them.",
        why: "You get rid of one part of a mod without taking the mod apart.",
        when: "When a mod brings something you do not want, such as another menu picture or an extra script.",
    }
    SKIPPED_FIELD = "File to skip" {
        what: "The name of the file, which counts in every folder, or its path from the folder of the game. A slash at the end means a whole folder. A star stands for any letters, a question mark for one.",
        why: "One rule can leave out a file, a folder or everything of a kind.",
        when: "When you know what to leave out. “Preview changes” counts what is skipped, so you see whether the rule fits.",
    }
    SKIPPED_ADD = "Skip file" {
        what: "Adds the rule to this profile. It counts from the next launch on, and you can take it away again at any time.",
        why: "You can try the mod without the file and go back with one click.",
        when: "When you have written down what to leave out.",
    }

    PATCHES = "Profile patches" {
        what: "Small changes to settings files and other text files of the game. They are made after the mods were copied, and the file is put back as it was after the run. No mod is changed.",
        why: "A setting can be different in each profile, and an update of the mod does not undo it.",
        when: "When you want another value in a settings file of the game or of a mod, in this profile only.",
    }
    PATCH_KIND = "Kind of change" {
        what: "What the patch does to the file. set-key and remove-key work on a setting by its name, the other four on whole lines. Rest on an entry of the menu to read what it does.",
        why: "Most changes need only “set-key”, and the others are there for files with no settings in them.",
        when: "Choose it first, as it decides which of the fields below are used.",
    }
    PATCH_SET_KEY = "set-key" {
        what: "Gives a setting a new value. If the file does not have the setting yet, it is added. It uses the fields for the key and the value, and the section if there is one.",
        why: "The rest of the file stays as it is, so it goes on working when a mod changes other lines.",
        when: "For nearly everything in a settings file, such as a distance, a size or a switch.",
    }
    PATCH_REMOVE_KEY = "remove-key" {
        what: "Takes a setting out of the file, so that the game or the mod uses its own standard value. It uses the field for the key, and the section if there is one.",
        why: "You need not know what the standard value is.",
        when: "When a mod sets something that is better left alone.",
    }
    PATCH_REPLACE_LINE = "replace-line" {
        what: "Puts your line in the place of every line that contains the match text. It uses the fields for the match text and the line.",
        why: "It works in files that are lists of lines and have no settings with names.",
        when: "When one line of a list is wrong, for instance the numbers of one vehicle.",
    }
    PATCH_REMOVE_LINE = "remove-line" {
        what: "Takes out every line that contains the match text. Choose a text that stands in no other line, or more is lost than you want.",
        why: "An entry that breaks the game can be left out without touching the mod.",
        when: "When a list names something that is not there, or that you do not want.",
    }
    PATCH_INSERT_AFTER = "insert-after" {
        what: "Puts your line below every line that contains the match text. The old line stays.",
        why: "In many lists the place of a line decides whether it counts.",
        when: "When the guide of a mod says to add a line below a certain other one.",
    }
    PATCH_APPEND_LINE = "append-line" {
        what: "Adds your line at the end of the file. It uses only the field for the line.",
        why: "It is the easiest way to add something where the order does not matter.",
        when: "When the guide of a mod says to add a line to a file and names no place for it.",
    }
    PATCH_FILE = "File to change" {
        what: "The path of the text file as seen from the folder of the game, such as data/settings.ini. It is the file as it lies there after the mods were copied.",
        why: "It does not matter which mod brings the file, or whether it is one of the game.",
        when: "For every patch. “Find configs” under “Settings from two presets” lists settings files that mods bring.",
    }
    PATCH_MATCH = "Match text" {
        what: "A piece of text that marks the line you mean. Every line that contains it is meant. It is used by replace-line, remove-line and insert-after.",
        why: "You need not count lines, whose numbers change with every update.",
        when: "Copy it from the file, and take enough of the line that no other one has the same words.",
    }
    PATCH_LINE = "New line" {
        what: "The whole line as it shall stand in the file. It is used by replace-line, insert-after and append-line, and may stay empty for the others.",
        why: "You decide every letter of it, as many files are strict about commas and spaces.",
        when: "Copy a line of the file that works, and change only what has to be different.",
    }
    PATCH_KEY = "Name of the setting" {
        what: "The word at the left of the equals sign or the colon in the file, also called the key. It is used by set-key and remove-key.",
        why: "The setting is found wherever it stands in the file.",
        when: "Copy it from the file as it is written there.",
    }
    PATCH_VALUE = "Value of the setting" {
        what: "What the setting shall be: the part at the right of the equals sign or the colon. It is used by set-key.",
        why: "The old value is back after the run, so you can try one after the other.",
        when: "When you know what values the setting takes. The file itself or the guide of the mod often says so.",
    }
    PATCH_SECTION = "Section" {
        what: "The heading in square brackets above the setting, for files that have such headings. When this is empty, the setting is looked for under every heading.",
        why: "Some files have the same setting under several headings, and only one of them is meant.",
        when: "When the file has lines such as [Graphics] and the setting stands below one of them.",
    }
    PATCH_ADD = "Add patch" {
        what: "Keeps the change with this profile. The file is changed at each launch from now on and put back afterwards. The bin at the listed file takes all changes of that file away again.",
        why: "The change is made for you every time, also when the mod is updated.",
        when: "When the fields for the kind of change you chose are filled in.",
    }

    REMIX = "Settings from two presets" {
        what: "When two mods bring the same settings file, only one copy of it is used. This takes single settings out of the other copy and keeps them as patches of this profile. No mod is changed.",
        why: "You can have the look of one graphics preset with a few values of another.",
        when: "When you cannot decide between two presets and want a mixture of them.",
    }
    REMIX_FIND = "Find configs" {
        what: "Lists the settings files that the mods of this profile bring, with how many settings each has and which mods it comes from. Nothing is changed.",
        why: "You need not know the paths, and choose the file from the list.",
        when: "As the first step, before you compare two mods.",
    }
    REMIX_FOUND = "Settings files that were found" {
        what: "How many settings files the mods of this profile bring. They are listed below.",
        why: "None at all means that the mods bring no file with settings that can be mixed.",
        when: "After “Find configs”.",
    }
    REMIX_FILE_ROW = "A settings file of the profile" {
        what: "A file with settings, how many it has, and the mods that bring it. Only where several mods are named there is something to mix.",
        why: "You see where two mods want different settings.",
        when: "Look for a file with more than one mod, and press “Use” beside it.",
    }
    REMIX_USE = "Use" {
        what: "Writes the path of this file into the field below. Nothing is compared or changed yet.",
        why: "It is quicker than typing the path, and spelled right.",
        when: "When this is the file whose settings you want to mix.",
    }
    REMIX_FILE = "Settings file to mix" {
        what: "The path of the settings file as seen from the folder of the game. “Use” in the list above fills it in.",
        why: "The same file is then looked up in each mod that brings it.",
        when: "Before you compare or mix anything.",
    }
    REMIX_FROM = "Mod to take settings from" {
        what: "The id of the mod whose copy of the file is not used now. A comparison also works without it and then takes the next mod in line. “Mix into patches” and “Take” need it.",
        why: "It matters when three or more mods bring the same file.",
        when: "Write the id as it stands in the list of settings files above.",
    }
    REMIX_ONLY = "Only these settings" {
        what: "Names the settings to take: Section/Key for one, Key alone for one in any section, Section/* for a whole section, with commas between them. Empty means every setting that differs.",
        why: "You take the few values that you like and leave the others.",
        when: "Before “Mix into patches”, when you do not want everything of the other mod.",
    }
    REMIX_PREVIEW = "Preview differences" {
        what: "Compares the two copies of the file and lists each setting that differs, with both values. Nothing is changed.",
        why: "You see what mixing would change before you do it.",
        when: "After you chose the file, and before “Mix into patches”.",
    }
    REMIX_MIX = "Mix into patches" {
        what: "Keeps the chosen settings of the other mod as patches of this profile. They are written into the file at each launch, after the copy that wins. Take them away again under “Profile patches”.",
        why: "Both mods stay as they are and can be updated.",
        when: "When the preview shows the differences that you want.",
    }
    REMIX_RECIPE = "Recipe file" {
        what: "The path of a text file that lists what to take from which mod, for several files at once. The command line of the manager reads the same kind of file.",
        why: "A mixture that took you an evening can be used again in another profile.",
        when: "When you or somebody else has such a file. Without one, leave this empty.",
    }
    REMIX_APPLY = "Apply recipe" {
        what: "Reads the recipe file and keeps all its settings as patches of this profile, one after the other. Where two of them set the same thing, the later one counts.",
        why: "A whole mixture is set up with one click.",
        when: "In a new profile that shall have the same mixture.",
    }
    REMIX_COMPARED = "The two copies" {
        what: "The file that was compared. The winner is the mod whose copy the game gets now, the overlay is the mod whose settings you could take. The number says how many settings differ.",
        why: "You can be sure that the right two mods were compared.",
        when: "Read it first, before you take a setting from the list below.",
    }
    REMIX_DIFFERENCE = "A setting that differs" {
        what: "The setting, then its value in the copy that the game gets (base) and in the other mod (overlay). The L with a number is the line in the file. Absent means that this copy does not have the setting.",
        why: "Both values stand side by side, so you can decide for each of them.",
        when: "When you look for the one value that makes the two presets look different.",
    }
    REMIX_TAKE = "Take" {
        what: "Keeps this one setting with the value of the other mod, as a patch of this profile. It counts from the next launch on. The field for the mod has to be filled in.",
        why: "You can mix two presets one value at a time and see what each does.",
        when: "When you like this value of the other mod better.",
    }

    ISOLATED_COPY = "Isolated copy" {
        what: "The second copy of the game that was made for this profile. The profile is played another way now, so the copy only lies there. It can still be played from once, or be deleted.",
        why: "It can take as much room as the game itself, and you see here that it exists.",
        when: "When you need disk space, or want to try the profile apart from your installed game.",
    }
    COPY_PROGRESS = "How far the copy is" {
        what: "The share of the files that is copied. The words above say what is being done now, with the number of files.",
        why: "You can judge whether to wait or to do something else.",
        when: "While the copy is made. It can take some minutes, and the window can stay open beside it.",
    }
    COPY_READY = "The copy is ready" {
        what: "The copy fits the profile and the game as they are now, so a launch starts from it at once.",
        why: "You know that the next start is quick.",
        when: "Look here after you changed mods or the game was updated.",
    }
    COPY_BEHIND = "The copy is behind" {
        what: "The copy was made for an older state of the profile or of the game, and lacks what changed since. A launch makes it anew first.",
        why: "It explains why the next start takes longer.",
        when: "Press “Make it anew” now if you do not want to wait later.",
    }
    COPY_PARTS = "What the copy is made of" {
        what: "How many files of the game and of the mods are in the copy, and how much was really copied. That can be far less than the whole, as some drives let two files share the same space until one is changed.",
        why: "You see what the copy costs in disk space.",
        when: "When the drive gets full and you wonder what takes the room.",
    }
    COPY_SHARES = "Files shared with the originals" {
        what: "Not every file of this copy is one of its own. Some are the same file as in the game folder or in the library of mods, so what changes one of them changes both.",
        why: "It names the gap in the protection that the copy gives.",
        when: "Before you run a mod or a tool in the copy that writes into files of the game.",
    }
    COPY_DIFFERS = "Files that are not as they were made" {
        what: "The check found files of the copy that are gone or have changed since it was made. Your installed game is not meant by this.",
        why: "A damaged copy is told from a mod that does not work.",
        when: "Press “Make it anew” when you see this.",
    }
    COPY_MAKE = "Make the copy" {
        what: "Copies the game and the mods of this profile into a folder of its own, which can take some minutes. Your installed game is only read.",
        why: "The first launch then starts at once.",
        when: "Now, if you want to play later and not wait then. Otherwise the first launch does it.",
    }
    COPY_MAKE_ANEW = "Make it anew" {
        what: "Copies the game and the mods again. The old copy goes to the trash of the manager, so it takes room until the trash is emptied.",
        why: "Everything that went wrong in the copy is gone, and it fits the profile again.",
        when: "After the profile changed, or when “Check its files” found something.",
    }
    COPY_CHECK = "Check its files" {
        what: "Compares every file of the copy with the record of how it was made and says how many are missing or changed. Log files are left out. Nothing is changed.",
        why: "It shows whether a tool, a mod or the drive damaged the copy.",
        when: "When the game crashes from the copy but runs well from its own folder.",
    }
    COPY_PLAY_ONCE = "Play from it once" {
        what: "Starts the game from the copy this one time. The way that is chosen for the profile stays as it is.",
        why: "You can compare the two ways without changing a setting.",
        when: "When you want to know whether a problem comes from the folder of the game.",
    }
    COPY_SHOW = "Show it" {
        what: "Opens the folder of the copy in the file window of Windows. Files that you change there are changed in the copy.",
        why: "You can look into a log or a settings file of the copy yourself.",
        when: "When a guide asks you for a file from the folder of the game, and you play from the copy.",
    }
    COPY_DELETE = "Delete the copy" {
        what: "Moves the copy to the trash of the manager. You are asked first. Your installed game, your mods and the profile stay, and the copy can be made again at any time.",
        why: "It gives the space of a whole game back once the trash is emptied.",
        when: "When you no longer play this profile from its copy.",
    }

    VIRTUAL_FILES = "Virtual files" {
        what: "Starts this profile once with its mods laid over the game and not copied into it. The profile is set to another way now, which stays chosen. It is experimental.",
        why: "You can try this way before you choose it for the profile.",
        when: "When you want to see whether your mods work without being copied.",
    }
    VIRTUAL_READY = "The provider is there" {
        what: "The extra program that lays the mods over the game was found on this computer, and it can do both things needed: lay files over a game and start it.",
        why: "Virtual files can be used without installing anything more.",
        when: "Look here first when a launch with virtual files does not work.",
    }
    VIRTUAL_MISSING = "The provider is missing or too limited" {
        what: "Virtual files need an extra program, the provider, which is not part of the manager. It was not found, or the one that is there cannot do what is needed. The words say which.",
        why: "You learn it here, and not from a launch that fails.",
        when: "Choose “In the game folder” or “Isolated” if you do not want to install anything.",
    }
    VIRTUAL_WRITES = "The game may change its own files and those of the mods" {
        what: "Allows a launch in which the game can change files that are there already, in its own folder and in the library of mods. The manager looks afterwards whether files of the mods changed. It goes off when you open another game.",
        why: "Nothing is risked without your word.",
        when: "Turn it on when you can live with a changed file, for instance because you have the mods as archives.",
    }
    VIRTUAL_PLAY = "Play with them once" {
        what: "Starts the game this one time with the mods laid over it. The way that is chosen for the profile stays as it is.",
        why: "It is the quickest test of whether virtual files work for you.",
        when: "Before you set the profile to “Virtual files”.",
    }

    EARLIER_RUNS = "Files of earlier runs" {
        what: "Launches whose mod files still lie in the folder of the game. Usually they are taken out when the game ends. After a crash, a power cut or a forced end they can stay.",
        why: "Leftovers of one profile would mix with the mods of the next.",
        when: "After a crash, or when the manager says that a run is left to clean up.",
    }
    EARLIER_RUN = "A run that left files" {
        what: "One launch that has not been tidied up, with what is known of it. Blue means that the game still runs, yellow that it ended, red that nobody can say or that its record cannot be read.",
        why: "You can tell a game that is still open from one that left something behind.",
        when: "Before you press “Clean”, to be sure that the game is closed.",
    }
    RUN_CLEAN = "Clean" {
        what: "Takes the files of this run out of the folder of the game and puts back the files that they had replaced. You are asked first. A game that still runs keeps its files.",
        why: "The folder of the game is then as it was before that launch.",
        when: "When the game of this run is closed and its files are still there.",
    }
    RUN_CLEAN_ALL = "Clean all that ended" {
        what: "Does the same for every run whose game has ended: the files of the mods are taken out and the replaced files put back. You are asked first.",
        why: "One click tidies up after several crashes.",
        when: "When the list has more than one run in it.",
    }
    RUNS_LOOK_AGAIN = "Look again" {
        what: "Reads the records of the runs once more and looks which games are still open. Nothing is changed.",
        why: "The list then shows how it is now, and not how it was when the window opened.",
        when: "After you closed the game, or ended it in the Task Manager.",
    }
    PROGRAMS = "Programs and loaders" {
        what: "The programs that this game and its mods are known to use, and whether each of them lies in the folder of the game. Not every one is needed.",
        why: "A loader that is not there explains why a whole kind of mods does nothing.",
        when: "When scripts, plugins or added models do not show up in the game.",
    }
    PROGRAM_ROW = "A program or loader" {
        what: "One file that belongs into the folder of the game, with the place where it is looked for. The tick means that it is there, the minus that it is not.",
        why: "You see the exact place, so you can compare it with the guide of a mod.",
        when: "When a mod says that it needs this program.",
    }

    UNMANAGED = "Unmanaged files" {
        what: "Files in the folders for mods that no mod of this profile brings. You put them there by hand, or a tool left them. The manager never changes or deletes them. The list is as old as the last reading of the files.",
        why: "Such files can act in every profile, also when all mods are off.",
        when: "When the game shows a mod that is not on.",
    }
    UNMANAGED_FILE = "A file that no mod brings" {
        what: "Its place, as seen from the folder of the game. The manager leaves it alone: only you can take it away, in the file window of Windows.",
        why: "The path mostly tells which mod or tool it came from.",
        when: "Import it as a mod if you want to be able to turn it on and off.",
    }
    UNMANAGED_MORE = "More files than are listed" {
        what: "The list ends after its first two thousand files. So many more were found.",
        why: "The window stays quick with a folder full of files.",
        when: "Such a number mostly means that a whole mod was unpacked into the folder of the game by hand.",
    }

    LAST_CRASH = "The last run crashed" {
        what: "The game ended by itself with an error the last time you played. The words say in whose file it happened, as far as Windows noted it. The card goes when a later run ends well.",
        why: "You need not search the logs to know where to begin.",
        when: "Right after a crash, before you change anything or play again.",
    }
    CRASH_FACTS = "Time, error and place" {
        what: "When it crashed and after how long, the kind of error as Windows calls it, and the exact place: the file, and how far into it. The same place twice is the same crash.",
        why: "Somebody who knows the mod can often tell the cause from these words.",
        when: "Copy it into the question when you ask for help in a forum.",
    }
    CRASH_MEANING = "What it says" {
        what: "What the place of the crash means in plain words, what you can try, and how often the game crashed at this very place before.",
        why: "A crash that comes back at one place has one cause that can be found.",
        when: "Before you turn off mods at random.",
    }
    CRASH_WAY = "Who was on the way" {
        what: "The files whose code called on until the game crashed, read from the memory dump. The report has every place.",
        why: "A crash often comes to light in the game or in Windows, while a mod or another program brought it about.",
        when: "When the place of the crash itself says little.",
    }
    SINCE_GOOD_RUN = "Since it last ran well" {
        what: "Compares the mods with the last run of this profile that lasted at least five minutes and did not crash. Mods that were added since, and those that were taken off, are listed.",
        why: "What is new since a good run is the first thing to suspect.",
        when: "When the game worked last time and does not any more.",
    }
    CHANGED_MOD = "A mod that came or went" {
        what: "“new” was not on in the last good run, “off” was on then and is not now. A click opens the details of a mod that is still in the library.",
        why: "Turning a new mod off and playing again is the quickest test there is.",
        when: "Begin with the mods marked as new. A mod that is off can be the cause too, when another one needs it.",
    }
    CRASH_MOD = "Look at the mod" {
        what: "Opens the details of the mod whose file the game crashed in: its version, its files and the switch that turns it on or off.",
        why: "You can look for a newer version, or play once without it.",
        when: "When the crash names a mod. It is the first one to look at, though not always the guilty one.",
    }
    WITHOUT_COMPATIBILITY = "Without the compatibility mode" {
        what: "Shows what Windows chose for the programs of this game, and takes it away when you agree. It is kept, so that it can be put back.",
        why: "Windows sets this by itself after a crash and does not say so. A part of it then stands between the game and its graphics.",
        when: "When the game crashes at the start and the compatibility mode was one of those that called each other.",
    }
    CRASH_REPORT = "Its report" {
        what: "Opens the text that the manager wrote after the crash: the error, the memory it touched, who called whom, and the last lines of the logs of the game.",
        why: "Everything that helpers ask for is in one file.",
        when: "When you want to know more, or somebody in a forum asks for your crash log.",
    }
    CRASH_DUMP = "Memory dump" {
        what: "Shows a file in its folder that Windows wrote at the crash. It holds the memory of the game at that moment and can be very large. Special programs open it. You can delete it at any time.",
        why: "People who write mods can find the exact fault with it.",
        when: "When the author of a mod asks you for it. Otherwise it only takes room.",
    }
    CRASH_HANG_DUMP = "Dump of when it hung" {
        what: "Shows a file in its folder that was written when the game no longer answered. It holds the memory of the game at that moment, and special programs open it.",
        why: "A game that freezes leaves no error, so this is the only trace of the cause.",
        when: "When the author of a mod asks what the game was doing when it froze.",
    }
    CRASH_HEALTH = "Check the health" {
        what: "Opens the Health page, which looks through the install and the mods for known problems and offers a repair where there is one.",
        why: "Many crashes come from something that this page finds by itself.",
        when: "When the crash names no mod, or you do not know where to begin.",
    }
    EVERY_CRASH = "Every crash" {
        what: "Opens the Telemetry page, where all crashes that Windows still remembers are sorted by place and day.",
        why: "It shows whether this crash is the same as before or a new one.",
        when: "When the game crashes now and then and you want to see a pattern.",
    }

    PAGE_FAILED = "This page cannot be shown" {
        what: "A file that the page needs, mostly the newest save, could not be read. Your saves were not changed by that.",
        why: "You see what is wrong and not an empty page.",
        when: "Often the game was just writing the save. “Read again” is then enough.",
    }
    FAILURE_REASON = "The reason" {
        what: "The exact words of the error, with the file that could not be read.",
        why: "Whoever helps you needs these words and not a description of them.",
        when: "When “Read again” does not help. “Copy the text” takes it along.",
    }
    SHOW_THAT_SAVE = "Show that save" {
        what: "Shows the page for the newest save that can be read. The manager stays with that save until you choose “The newest save” in the list at the top.",
        why: "You can go on although your newest save is broken or was just being written.",
        when: "When “Read again” does not help and you want to see your progress all the same.",
    }
    READ_AGAIN = "Read again" {
        what: "Reads the saves and everything that this page needs from the disk once more. Nothing is changed.",
        why: "A file that was only busy for a moment can be read the second time.",
        when: "First of all, above all when the game was saving just now.",
    }
    ALL_SAVES = "All saves" {
        what: "Opens the Saves page with every save, the copies that were kept of them, and their history.",
        why: "An older copy of a broken save can be put back there.",
        when: "When the newest save can really not be read any more.",
    }
    COPY_REASON = "Copy the text" {
        what: "Puts the words of the error on the clipboard, so that you can paste them into a message.",
        why: "Nothing gets lost or mistyped on the way to somebody who can help.",
        when: "When you ask for help or report a fault of the manager.",
    }
    NO_SAVE = "There is no save to read yet" {
        what: "The manager found no save of this game in the places where the game keeps them. Nothing is broken: the page fills itself after you saved once.",
        why: "You know that the page waits for a save and not for a setting.",
        when: "If you have saved already, look where the manager searches with the button below.",
    }
    SAVE_PLACES = "See where the saves are looked for" {
        what: "Opens the Saves page, which names the folder that the manager reads.",
        why: "A game with its saves in another place is soon found out.",
        when: "When you know that there are saves but none is shown.",
    }
    MESSAGE_LINE = "What went wrong" {
        what: "The first line of a message about something that failed. The whole of it is told here.",
        why: "The page stays usable, and you still learn what is not right on it.",
        when: "When what the page shows seems old or incomplete.",
    }
    COPY_MESSAGE = "Copy the whole message" {
        what: "Puts the message on the clipboard with all its lines, also those that are not shown here.",
        why: "Helpers get everything, and you need no screenshot.",
        when: "When you want to ask somebody about it, or to search the web for it.",
    }
}
