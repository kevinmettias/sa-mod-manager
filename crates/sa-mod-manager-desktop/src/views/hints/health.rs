//! What is said about the Health page.

hints! {
    PAGE = "Health" {
        what: "What the last check of this game found with the open profile: what has to be mended, what needs a look, and what is good to know. Below the title stand the profile and the time of the check.",
        why: "Most things that make a game crash or a mod do nothing are named here before you lose an evening to them.",
        when: "After you added mods, after an update of the game, or when it does not start.",
    }
    CHECKING = "The game is being checked" {
        what: "The manager is reading the game folder, the mods and the saves. It changes nothing, and what an earlier check found stays on the page until the new answer is there.",
        why: "You see that the answer is still on its way, and you can use the rest of the window meanwhile.",
        when: "While the sign turns, wait a moment before you trust what stands below it.",
    }
    LOOK_AGAIN = "Look again" {
        what: "Checks the game, its mods and its saves once more with the open profile. It only reads, so nothing is repaired or changed.",
        why: "The page then tells how things stand now, and not how they stood before you did something about them.",
        when: "After you mended something by hand, or changed files outside the manager.",
    }
    VERDICT = "What the check comes to" {
        what: "The whole check in one line. Red means that something has to be mended, amber that you can play but something may not work, green that nothing of that kind was found. Notes, and what was put aside, do not count.",
        why: "You need not read every finding to know whether it is worth starting the game.",
        when: "Before you play with a profile that you have changed.",
    }
    SAFE_FIXES = "Apply the safe fixes" {
        what: "Does everything that is listed here at once, without asking again. It changes the open profile, or takes sections that no profile uses out of the loader's settings. No file of a mod is deleted, and the check runs again.",
        why: "Small repairs whose answer is known need not be looked up and done one by one.",
        when: "When you have read the list and agree with every line of it.",
    }

    ERRORS = "Has to be mended" {
        what: "What was found broken: the game, or a mod that is on, does not work as it is. These findings always count and cannot be put aside. Where files can be installed from here, the finding stands first.",
        why: "The reasons for a crash are kept apart from what is only good to know.",
        when: "First of all, before you start the game or change anything else.",
    }
    WARNINGS = "Needs a look" {
        what: "What may not work as it should although the game can be started. Each card says what was found and, where something is known to help, what that is.",
        why: "A mod that does nothing is often explained here, long before anything crashes.",
        when: "When a mod does not do what its author promises, or after you added several at once.",
    }
    FOR_MODS = "Before the first mod" {
        what: "What mods need in order to work in this game. No mod of this profile is on yet, so none of it is a fault, and the game can be played as it is.",
        why: "Set up once, it lets your first mod work at the first start.",
        when: "Before you turn on the first mod of a game.",
    }
    NOTES = "Worth knowing" {
        what: "What the check saw that is not wrong. Each line opens with a click and then tells all of it. None of them counts as a problem.",
        why: "You learn how the manager sees your game, which makes the other findings easier to understand.",
        when: "When something behaves in a way you did not expect, and nothing above explains it.",
    }
    FINDING = "One finding" {
        what: "One thing that the check found, with its reason and what helps. Its sign is red when it has to be mended, amber when it needs a look, and has the colour of the window when only mods need it. The buttons below act on it.",
        why: "What is wrong and what can be done about it stand together, so nothing has to be looked up.",
        when: "Read it from the top to the bottom, do what it says, and then look again.",
    }
    NOTE = "One note" {
        what: "Something the check saw that is not wrong. A click opens it and shows the whole text, and what can be done from here if you want to.",
        why: "It takes only one line until you are interested in it.",
        when: "When its title names a mod or a file that you wonder about.",
    }
    WHAT_IT_MEANS = "What it means" {
        what: "What is wrong in plain words, and what does not work because of it.",
        why: "You can judge whether it matters for the way you play.",
        when: "Read it before you follow the advice below.",
    }
    WHAT_HELPS = "What helps" {
        what: "The way to mend what is told above. Words on a grey ground are commands to type into a terminal. Where a button does the same, it stands below.",
        why: "You need not search for the cure yourself.",
        when: "Once you have read what is wrong, and before you try anything else.",
    }
    EVIDENCE = "Names and numbers" {
        what: "The files, values and lines that the finding rests on, just as the check read them. The text can be marked and copied. When there are many, a click opens and closes the list.",
        why: "They lead you straight to the file that is meant.",
        when: "When you want to look for yourself, or when somebody who helps you asks for details.",
    }
    INSTALL = "Install the missing files" {
        what: "Copies the loader files that are missing from this mod into the game folder. You are asked first and see every file. A file that is replaced is kept, and Take out under Loader files brings it back.",
        why: "Windows loads these files before the game starts, so they only work when they really lie in the folder.",
        when: "When the check says that a loader is missing and one of your mods brings it.",
    }
    UNDO_INSTALL = "Undo the install" {
        what: "Puts the game folder back as it was before an install that was broken off halfway. You are asked first. What had been copied is taken out, and what had been replaced returns.",
        why: "A folder with half of the files is worse than one with none of them.",
        when: "After the computer or the manager stopped in the middle of an install.",
    }
    SEE_RUNS = "See the runs" {
        what: "Opens the Telemetry page, which tells about the last runs: how long they took, how smooth they were and how they ended.",
        why: "One bad run looks different from a game that stops every time.",
        when: "When the finding is about a crash or a run that ended in an odd way.",
    }
    OPEN_SAVES = "Open the saves" {
        what: "Opens the Saves page with every save of this game, its copies and its history.",
        why: "What the finding says about a save can be looked at and put right there.",
        when: "When a save is broken or missing, or has changed outside the manager.",
    }
    OPEN_LIBRARY = "Open the library" {
        what: "Opens the Library page, where every mod stands with its state and its switch.",
        why: "The mod that is meant can be turned off, repaired or removed there.",
        when: "When the finding is about a mod itself and not about the game.",
    }
    SHOW_FILE = "Show the file" {
        what: "Opens the file browser of Windows at the first file that this finding names and that is there. The file itself is not opened or changed.",
        why: "You need not click your way through the folders of the game.",
        when: "When you want to see what lies beside the file, or look into it with a tool of your own.",
    }
    PUT_ASIDE = "Put aside" {
        what: "Takes this finding off the list because you know it and it does not matter. It no longer counts on any page. It comes back by itself when it says something else, and you can bring it back at the end of this list.",
        why: "What is new stands out again once the things you know about are out of the way.",
        when: "When a warning is about something that you did on purpose.",
    }
    PUT_ASIDE_LIST = "Findings that do not count" {
        what: "Everything you have put aside, together with what the package of this game knows as harmless. The check still finds all of it, but none of it counts on any page.",
        why: "Nothing disappears for good, and you can change your mind.",
        when: "When something makes trouble and you want to be sure that you did not put its reason away.",
    }
    ASIDE_FINDING = "A finding that does not count" {
        what: "The title of something the check still finds, although it no longer counts. The whole of what it says stands in this hint.",
        why: "You can read it again without bringing it back first.",
        when: "Before you decide whether it should count again.",
    }
    KNOWN_HARMLESS = "Known as harmless" {
        what: "The package of this game says that this finding is not a problem, so it never counts. You did not put it aside, which is why there is no button to bring it back.",
        why: "You are not sent after things that look wrong and are not.",
        when: "When you wonder why a line here has no button.",
    }
    TELL_AGAIN = "Tell it again" {
        what: "Puts the finding back into the list above, where it counts again on every page.",
        why: "Something that did not matter then may matter with the mods you use now.",
        when: "When you put it aside by mistake, or want to look for a problem from the beginning.",
    }

    SETUP = "How it is set up" {
        what: "What the check learned about your game, such as its program, its loader, its saves and how the last run ended. These are plain facts, and none of them is a fault.",
        why: "Many mods work only with a certain version or loader, and here you see which one you have.",
        when: "When you read what a mod needs, or when somebody who helps you asks about your game.",
    }
    FACT = "A fact about the game" {
        what: "One thing the check learned about your game. Its name stands at the left and what was found at the right. This hint tells all of it, also what does not fit into the line.",
        why: "It is what was really found on this computer, and not what a store or a download page says.",
        when: "When you compare your game with what a mod asks for.",
    }

    KEPT = "Kept and can be brought back" {
        what: "Everything the manager keeps so that a step can be undone: loader files it installed, removed mods, copies of its own records, versions of your saves and earlier versions of mods.",
        why: "Trying things out costs little when the way back is known.",
        when: "When you removed or changed something and want it back, or when the disk is getting full.",
    }
    LOADER_FILES = "Loader files in the game folder" {
        what: "Files of mods that were put into the game folder for good, unlike all others, which are only there while you play. Opened, it lists them by mod, each with a button that takes them out.",
        why: "The manager remembers what it put there and what it replaced, so the folder can be clean again.",
        when: "Before you remove the loader, change to another one, or let the store repair the game.",
    }
    LOADER_INSTALL = "Loader files of one mod" {
        what: "What was installed from this mod, and when. Green: every file is still there as it was put. Amber: a file is gone or was changed since, or the install was not finished.",
        why: "A mod that replaces the loader or an update of the game often changes these files unseen.",
        when: "When mods suddenly stop working after the game was updated or repaired.",
    }
    TAKE_OUT = "Take out" {
        what: "Removes these files from the game folder and puts back what they had replaced. You are asked first. If one of them is gone or was changed since, it stops and changes nothing.",
        why: "The game folder is then as it was before the install, while the mod stays in the library.",
        when: "When you no longer need the loader, or want to install a newer one.",
    }

    TRASH = "Trash" {
        what: "Removed mods, and the records and backups of old runs, are moved in here instead of being deleted. Opened, it lists them by the time they were removed. Old runs, under Look closer, deletes what is older than 7 days.",
        why: "A mod that was removed too early can be brought back, with nothing to download.",
        when: "When you miss a mod that you removed, or want to free space on the disk.",
    }
    TRASH_READ = "Refresh the trash" {
        what: "Reads again from the disk what is in the trash. Nothing in it is changed.",
        why: "It then also lists what was removed from the command line while this window was open.",
        when: "When something you have just removed is not in the list yet.",
    }
    REPLACE_EXISTING = "Replace files that exist now" {
        what: "Decides what happens when the old place is in use again. Off: nothing is restored and you are told why. On: what is there now is moved into the trash first, so it is not lost either.",
        why: "A newer version is not overwritten by an older one without your consent.",
        when: "Turn it on when a restore was refused and you do want the older one back.",
    }
    TRASH_BATCH = "One removal" {
        what: "One step of a removal: how many things went and how large they are. A removed mod often takes several lines, one for its files, one for its setup and one for the profiles it was in. This hint names what is in this line.",
        why: "You bring back exactly the parts that you want.",
        when: "Look at the time first. Lines with nearly the same time belong to one removal.",
    }
    TRASH_RESTORE = "Restore from the trash" {
        what: "Moves everything of this line back to where it was, and takes the line out of the trash. You are asked first. If something is at the old place now, the switch above decides what happens to it.",
        why: "It undoes the step, so nothing has to be downloaded or set up again.",
        when: "When a mod was removed by mistake, or a clean-up took away a record you still need.",
    }
    TRASH_MORE = "Older removals" {
        what: "The list shows the newest removals only. So many older ones are in the trash as well. They take up space, and the command line can restore them.",
        why: "The page stays short, and you still know that there is more.",
        when: "When what you look for was removed a long time ago.",
    }
    TRASH_EMPTY = "Empty all trash" {
        what: "Deletes everything in the trash from the disk, also what is not shown here. You are asked first. After that nothing can bring it back. Only a line that is broken or unfinished stays.",
        why: "It gives the space back, which can be a lot after large mods were removed.",
        when: "When the disk is full and you are sure that you will not miss anything in the list.",
    }

    STATE_BACKUPS = "State backups" {
        what: "Copies of what the manager itself writes down for this game: profiles, the setup of each mod, settings and notes. Files of the game, the mods and the trash are not part of them.",
        why: "Hours spent on ordering mods and choosing options are not lost with one wrong click.",
        when: "When a profile was deleted or spoiled, or the manager can no longer read its own records.",
    }
    BACKUP_MODE = "Automatic copies" {
        what: "When a copy is made by itself, and how many are kept. The usual every-write means before every change, destructive-only only before big steps such as deleting a profile, and off means never. It is set in the settings file of the manager.",
        why: "You see whether there is a way back without having to think of it yourself.",
        when: "Before you change much at once, to be sure that copies are being made.",
    }
    BACKUP_CREATE = "Create a state backup now" {
        what: "Copies the profiles, settings and notes as they are at this moment. No second copy is made when nothing has changed since the last one. The oldest copies beyond the number that is kept are moved away.",
        why: "You know exactly which copy leads back to the state that worked.",
        when: "Once everything works well, and before you rearrange many mods.",
    }
    BACKUP_READ = "Refresh the state backups" {
        what: "Reads the list of copies again from the disk and changes none of them.",
        why: "Copies that were made while this card was open appear as well.",
        when: "After you changed a profile and want to see the copy that was made of it.",
    }
    BACKUP_VERIFY = "Verify the chosen copy" {
        what: "Reads the copy that is chosen in the list below and compares every file with the check number that was noted when it was made. Nothing is changed, and the result stands at the bottom of the window.",
        why: "A copy is only worth something when it can still be read.",
        when: "After trouble with the disk, or before you rely on an old copy.",
    }
    BACKUP_PRUNE = "Prune the state backups" {
        what: "Removes the oldest copies beyond the number that is kept, after asking you. What only they held is deleted, and this window cannot bring it back.",
        why: "Old copies are of little use once many newer ones have been made.",
        when: "Hardly ever by hand, because every new copy does the same by itself.",
    }
    BACKUP = "One state backup" {
        what: "A copy of the manager's records under the time it was made. The line tells how many files it holds, how large it is and what it was made for. The coloured line is the one that Verify looks at.",
        why: "The reason tells you which change it was made before, and so which copy you want.",
        when: "When you look for the last moment at which everything was right.",
    }
    BACKUP_RESTORE = "Restore a state backup" {
        what: "Puts the profiles, settings and notes back as they are in this copy. You are asked first. The copy is checked, and the present state is copied before, so this can be undone too. The mods and the game are not touched.",
        why: "One step brings back every profile, instead of ticking mods one after the other.",
        when: "When a profile is spoiled or gone and you know when it was still right.",
    }
    BACKUP_CHOOSE = "Choose" {
        what: "Marks this copy as the one that the Verify button looks at. Nothing is restored by it.",
        why: "Every copy can be tested, and not only the newest one.",
        when: "Before you restore an old copy that you do not quite trust.",
    }
    BACKUP_INCOMPLETE = "Incomplete" {
        what: "This copy was not finished, for example because the computer was turned off. It cannot be restored, so it has no Restore button.",
        why: "You do not rely on something that is only half there.",
        when: "When you see it, choose the next older copy instead.",
    }
    BACKUP_ERROR = "Why this copy cannot be read" {
        what: "What went wrong when the copy in the line above was read. It stays where it is and is not repaired.",
        why: "A damaged copy is told apart from one that you can use.",
        when: "When you look for a copy to restore: take one without such a line.",
    }

    RETENTION = "Update retention" {
        what: "When a mod is updated, the version before it is kept. In this card the oldest of these versions can be moved to the trash, down to the number that you give for each mod. Opening it changes nothing.",
        why: "Versions of large mods fill a disk quickly, and you rarely go back further than one or two.",
        when: "When the manager's folder has grown large after many updates.",
    }
    KEEP_VERSIONS = "Keep versions per mod" {
        what: "How many earlier versions of each mod are to stay, from 0 to 50. It counts only for the two buttons beside it and is 3 again after the next start. The version in use always stays.",
        why: "You decide between room on the disk and the way back.",
        when: "Before you click Check or Prune to trash. Drag it sideways, or click it and type.",
    }
    RETENTION_CHECK = "Check what would go" {
        what: "Counts what would be removed with the number beside it, and how much space that is. It changes nothing, and the answer stands at the bottom of the window.",
        why: "You see whether it is worth it before anything is moved.",
        when: "Always before Prune to trash, above all with a low number.",
    }
    RETENTION_PRUNE = "Prune to trash" {
        what: "Moves the older versions beyond the number into the trash at once, with old records of updates and downloads older than 90 days. The version in use stays, and so does what a rollback still needs.",
        why: "The list of versions gets short again, and the trash still gives everything back.",
        when: "After Check, when the numbers are what you want. The space is only free once the trash is emptied.",
    }

    TOOLS = "Tools" {
        what: "Commands that look closer at one thing or clean something up. None of them runs by itself.",
        why: "They answer questions that the check above does not ask.",
        when: "When the findings above do not explain a problem, or when you want to tidy up.",
    }
    LOOK_CLOSER = "Look closer" {
        what: "Commands in groups by what they are about: the game folder, old records, a single file, or the open profile. What they find stands at the bottom of the window, and for the game folder here as well.",
        why: "You find the right one without knowing what it is called.",
        when: "When you have a suspicion and want to test it.",
    }
    FOR_GAME_FOLDER = "Game folder" {
        what: "Three commands about the folder of the game as it lies on the disk. All of them only read it, and none changes a file in it.",
        why: "They tell whether the base below all mods is as it should be.",
        when: "After an update or a repair by the store, or when the game no longer starts without mods.",
    }
    CHECK_PROGRAMS = "Check the programs" {
        what: "Looks whether the programs and loaders are there that the game and its mods need. It only reads. The answer stands below, and every part it looked at is listed in a card of its own.",
        why: "A missing loader makes every mod fail at once, and this names it.",
        when: "When none of your mods works, or after you installed the game again.",
    }
    REMEMBER = "Remember it as it is" {
        what: "Writes down the size and the fingerprint of the game's main files as they are now. It replaces the note from the last time and changes no file of the game. It is refused while the files of a run are still in place.",
        why: "Later you can see to the file what an update or another program has changed.",
        when: "Right after a clean install, or once the game runs well.",
    }
    CHANGED_SINCE = "What changed since" {
        what: "Compares the game's main files with what Remember it as it is wrote down, and says which are changed or gone. It only reads, and files that were added are not reported.",
        why: "It finds out whether something outside the manager has touched the game.",
        when: "After an update of the game, or when it behaves differently although you changed nothing.",
    }
    BASELINE_RESULT = "The noted state of the game" {
        what: "The answer of the last of the two commands above: what was written down about the game's main files, or how they differ from it now.",
        why: "A difference here explains problems that no mod can explain.",
        when: "After each click on one of the two, and whenever you think an update came in between.",
    }
    PROGRAMS_RESULT = "What is there of the programs" {
        what: "What the last look at the programs and loaders came to: whether what the game needs is there, and how many of the optional ones are not.",
        why: "Only what is needed has to be there. Optional parts are missing in most games.",
        when: "After a click on Check the programs. The card below names each part.",
    }
    FOR_CLEANING = "Clean up" {
        what: "Commands that remove what the manager no longer needs. Your profiles, your mods and your saves stay as they are.",
        why: "Many runs leave many records, and a short list is easier to read.",
        when: "Now and then, or when the manager's folder has grown large.",
    }
    OLD_RUNS = "Old runs" {
        what: "Moves the records and backups of all but the newest 20 runs into the trash, with leftovers of broken imports. You are asked first. Then it also deletes for good what has been in the trash for more than 7 days.",
        why: "It frees much space without touching a mod, a profile or a save.",
        when: "When the disk fills up. Restore first what you still want out of the trash.",
    }
    UNUSED_PROFILES = "Unused profiles of the loader" {
        what: "Takes the sections of profiles that no longer exist out of the settings file of the loader. You are asked first. Only sections the manager wrote itself are removed, never your own.",
        why: "The file stays short, and the loader cannot be set to a profile that is gone.",
        when: "After you deleted or renamed profiles.",
    }
    FOR_ONE_FILE = "One file" {
        what: "Two commands for a single file that you choose. Both only read it, and what they find stands at the bottom of the window.",
        why: "You can look into a file that is not part of the game or the library yet.",
        when: "When somebody sent you a save, or a download looks damaged.",
    }
    INSPECT_SAVE = "Inspect a save file" {
        what: "Asks for a save and tells what is in it: its place, its name, how far it is, and whether its check number is right. The save is not changed.",
        why: "A wrong check number means that the save is damaged, or was changed by a tool that did it badly.",
        when: "Before you put a save from somebody else into your folder.",
    }
    INSPECT_ARCHIVE = "Inspect an archive" {
        what: "Asks for one of the large files in which the game packs its data, and tells how much is in it and whether it is sound. The file is not changed.",
        why: "One damaged archive can crash the game at a place that seems to have nothing to do with it.",
        when: "When the game stops while it loads, or after a mod replaced a whole archive.",
    }
    FOR_THIS_PROFILE = "This profile" {
        what: "Two commands about the open profile as a whole: write down exactly what it consists of, and compare it with such a record later.",
        why: "You can prove that two setups are the same, or find out where they differ.",
        when: "Before you help each other with a problem, or before you change a profile that works.",
    }
    SAVE_RECORD = "Save a record" {
        what: "Writes a small file into the manager's folder at once, without asking for a name. It holds the mods of the open profile with their fingerprints, the version of the game and the version of the saves it plays on.",
        why: "It tells later what the profile was made of, even when mods were updated since.",
        when: "When everything works, or before you report a problem to the author of a mod.",
    }
    COMPARE_RECORD = "Compare with a record" {
        what: "Asks for a record and compares it with what is on the disk now. Nothing is changed. The differences are named at the bottom of the window.",
        why: "It says at once which mod is another version than it was then.",
        when: "When a profile that used to work no longer does.",
    }
    PROGRAMS = "Programs and loaders" {
        what: "Every part that Check the programs looked at, each with where it was found or what is missing.",
        why: "You see which part is meant, and not only how many are missing.",
        when: "When the line above says that something is missing.",
    }
    PROGRAM_PART = "A part the game or its mods need" {
        what: "One program or loader. Green: it is there. Red: it is missing and needed. Amber: it is missing, and only some mods need it.",
        why: "The colour tells whether you have to do something about it.",
        when: "Go through the red ones first, and look at the amber ones when a mod asks for them.",
    }

    SOURCES = "Sources and progress" {
        what: "Where the mods and their updates come from, what else the game needs, and how far this profile is from being finished.",
        why: "These things are slow to change, so they stand apart from what the check found.",
        when: "When you look for updates, or build a profile that you want to pass on.",
    }
    UPDATES = "Updates of the library" {
        what: "What the last search for newer versions of your mods found. Opened, it lists every mod that was looked up, and you choose when and for which mods is searched.",
        why: "Authors often repair crashes in newer versions, and here you see that there is one.",
        when: "Every few weeks, or when a mod makes trouble that others have reported too.",
    }
    READ_CACHE = "Read cache" {
        what: "Shows again what the last search for updates found, from a file on the disk. No internet is needed, and nothing new is looked up.",
        why: "It also shows a search that was made from the command line.",
        when: "When you searched outside this window and want to see the answer here.",
    }
    CHECK_NOW = "Check now" {
        what: "Asks the page of every mod whose source you have confirmed for its newest version. Nothing is downloaded or changed. Which mods are asked follows the choice that held when the manager started.",
        why: "One click replaces a visit to the page of every single mod.",
        when: "Before a longer playthrough, while there is still time to update.",
    }
    DETECT_SOURCES = "Detect sources" {
        what: "Reads the readme files and notes of your mods and looks for the pages they come from. You are asked first. What it finds is stored as a suggestion, and is only used once you confirm it in the details of the mod.",
        why: "A mod can only be checked for updates when its page is known.",
        when: "Once after you imported many mods by hand.",
    }
    ROLL_BACK_LAST = "Roll back last batch" {
        what: "Puts every mod of the newest update back to the version it had before. You are asked first. The files of the open profile are then put together again.",
        why: "You need not find out which of the new versions causes the trouble before you can play.",
        when: "When the game crashes or looks wrong right after an update of several mods.",
    }
    CHECK_SCOPE = "Check scope" {
        what: "Decides for which mods a newer version is looked up: for all that you have, or only for those of the active profile. The choice is saved at once and counts from the next start of the manager.",
        why: "Fewer mods mean a quicker search, and fewer questions to pages that allow only so many.",
        when: "When you have many mods and play with few of them.",
    }
    SCOPE_LIBRARY = "Whole imported library" {
        what: "Looks for newer versions of every mod you have imported, also of those that are off everywhere.",
        why: "All your mods stay up to date, whichever profile you open next.",
        when: "When you switch between profiles often.",
    }
    SCOPE_PROFILE = "Active profile" {
        what: "Looks for newer versions only of the mods in the profile that is active.",
        why: "The search is quick, and tells only of what you play with.",
        when: "When you play one profile for a long time.",
    }
    CHECK_ON_START = "Check when the manager starts" {
        what: "On: every start of the manager looks for newer versions by itself. Only the versions are read, and nothing is installed. It counts from the next start.",
        why: "You hear of an update without having to think of it.",
        when: "When you open the manager only now and then. Leave it off if you often work without the internet.",
    }
    CHECK_INTERVAL = "Minutes between automatic checks" {
        what: "How often newer versions are looked up while the manager is open, in minutes. 0 means never, and one week is the most. It counts from the next start of the manager.",
        why: "A window that stays open for days still hears of updates.",
        when: "When you leave the manager open all the time. 1440 is once a day.",
    }
    STOP_ON_ERROR = "Update all stops at the first failure" {
        what: "On: when one mod cannot be updated, the ones after it are left as they are. Off: it is passed over and the others are still updated. It counts from the next start of the manager.",
        why: "Either you look at each problem at once, or one bad mod does not hold up all others.",
        when: "Turn it on when your mods depend on each other.",
    }
    KEY_STATE = "Whether a key for Nexus is there" {
        what: "Nexus answers questions about newer versions only with a personal key. This says whether the manager has one, and whether it is kept by Windows or comes from an environment variable.",
        why: "Without it mods from Nexus are left out of every search, and you would not know why.",
        when: "When no mod from Nexus ever shows a newer version.",
    }
    KEY_FIELD = "Your key for Nexus" {
        what: "Paste the personal key from your account on Nexus Mods here. It is shown as dots, and is only stored once you click Save key.",
        why: "With it the manager can ask for the versions of your mods in your name.",
        when: "Once, if you use mods from there.",
    }
    KEY_SAVE = "Save key" {
        what: "Stores the key from the field in the Credential Manager of Windows, where only your user account can read it. It replaces an earlier one and is not written into any settings file.",
        why: "You need to paste it only once, and it cannot be passed on together with your settings.",
        when: "After you pasted the key, or when you made a new one on the page.",
    }
    KEY_CLEAR = "Clear key" {
        what: "Removes the stored key from the Credential Manager of Windows, after asking you. A key in an environment variable stays. The key itself stays valid until you withdraw it on the page of Nexus.",
        why: "Nobody who uses this computer after you can use it.",
        when: "When you give the computer away, or replaced the key.",
    }
    BATCHES = "Recent batches" {
        what: "The last updates that were applied, one line for each time. The number says how many there are. A click opens or closes the list.",
        why: "You can go back to an earlier update, and not only to the newest one.",
        when: "When a problem began some updates ago.",
    }
    BATCH = "One update of several mods" {
        what: "Its number, which begins with its time, how it ended, and how many of its mods were really updated. An update that ended with applied is complete, partially-applied and failed are not, and rolled-back was undone.",
        why: "You see at a glance which update did not go through.",
        when: "When you look for the update after which something changed.",
    }
    ROLL_BACK = "Roll back this update" {
        what: "Puts the mods that this update changed back to the versions they had before it. You are asked first. Other mods are not touched.",
        why: "It undoes one update and leaves the later ones of other mods in place.",
        when: "When you know which update brought the trouble.",
    }
    NOT_LOOKED_UP = "No answer about updates yet" {
        what: "No newer versions were looked up for these mods so far, so there is nothing to list. Check now asks the pages of the mods.",
        why: "An empty list does not mean that everything is up to date.",
        when: "After you imported your first mods, once their pages are known.",
    }
    UPDATE_ROW = "The version of one mod" {
        what: "The version you have and, behind the arrow, the newest one. After that stands where it was looked up and what the answer rests on. A coloured line has a newer version. Updates are applied from the Library.",
        why: "You can decide mod by mod whether the step is worth it.",
        when: "After a search, for the mods that you really play with.",
    }
    UPDATE_STATUS = "How the version stands" {
        what: "The answer for this mod in one word. With update-available there is a newer one, installed-newer means that yours is newer than the page, needs-version that yours is not known, and unknown that the page gave no clear answer.",
        why: "It keeps a mod that is up to date apart from one nobody could look up.",
        when: "When a mod that you expect to be old shows no arrow.",
    }

    DEPENDENCIES = "Dependencies" {
        what: "What the game or its mods need besides the mods themselves, as the package of the game and your own settings name it. Opened, it says for each whether it is there.",
        why: "One small library that is missing can keep dozens of mods from working.",
        when: "When a mod asks for something that you do not know.",
    }
    DEPENDENCY = "Something that is needed" {
        what: "One helper that mods rely on. It counts as there when one of its files lies in the game folder. Green is there, amber is missing, and grey is missing but the game works without it.",
        why: "You see what to get before a mod fails for want of it.",
        when: "Before you add a large mod that names it in its instructions.",
    }
    FETCH = "Fetch" {
        what: "Prepares the download and loads nothing yet: a second click, on Confirm fetch, starts it. Only places named by the package or your settings are used.",
        why: "Nothing comes from the internet by one careless click.",
        when: "When the line says that something is missing and you want to have it.",
    }
    CONFIRM_FETCH = "Confirm fetch" {
        what: "Downloads the file now and compares it with the fingerprint in the catalog. If they differ, it is refused. It is saved in the manager's folder and not installed: add it on the Import page, until then it stays missing.",
        why: "You get exactly the file that was meant, and not one that somebody swapped.",
        when: "Right after Fetch, if you really want the file.",
    }

    DEV_LINKS = "Development links" {
        what: "Folders on your disk that take part in a profile where they lie, without being imported. The manager copies them into the game at every run.",
        why: "Whoever makes a mod can change a file and try it in the game, without packing and importing it each time.",
        when: "When you are building a mod of your own, or changing one.",
    }
    LINK_TARGET = "Where the folder goes" {
        what: "The place inside the game folder to which the files are to be copied, seen from the game folder. It has to be typed before the folder is chosen.",
        why: "Nobody but you knows where the game expects the files of your mod.",
        when: "Before you click Link folder.",
    }
    LINK_FOLDER = "Link a folder" {
        what: "Asks for a folder and makes it part of the open profile. The folder stays where it is and is only read. At every run its files are copied to the place that is typed beside this button.",
        why: "What you save in your editor is in the game at the next start.",
        when: "When you begin to work on a mod and have the folder with its files.",
    }
    LINK = "A linked folder" {
        what: "The folder at the left of the arrow is copied to the place at its right when the game is started. All linked folders of this game are listed, also those that this profile does not use.",
        why: "You see which of your working folders end up in the game, and where.",
        when: "When a change of yours does not show up in the game.",
    }
    LINK_KIND = "How the folder takes part" {
        what: "The word dev stands for a working folder of yours that is copied at every run, and adopt for a folder that was in the game already and is now looked after by the manager.",
        why: "It tells whether the files come from outside or belong to the game folder.",
        when: "Before you unlink something and are not sure where its files live.",
    }
    UNLINK = "Unlink" {
        what: "Takes the folder out of every profile and moves what the manager noted about it into the trash. You are asked first. The folder itself and all files in it stay as they are.",
        why: "Finished work no longer finds its way into the game.",
        when: "When the mod is done and you import it like any other, or when you gave it up.",
    }
    REFRESH_LINK = "Refresh baseline" {
        what: "Notes how the files of this folder look now, so that the line below counts changes from this moment on. The files are only read.",
        why: "After a test that went well you see only what you changed since.",
        when: "Once a state of your mod works, before you go on.",
    }
    LINK_DRIFT = "What changed in the folder" {
        what: "How many files of the linked folder were changed, added or removed since it was linked, or since Refresh baseline.",
        why: "A change you did not make, or forgot, is seen before it reaches the game.",
        when: "Before you test, to be sure that your last change was saved.",
    }

    GATE = "Completion gate" {
        what: "A list of questions that have to be answered before a profile can be called finished: are all mods checked, do they fit together, was it played, are the saves safe. Opened, it can be measured.",
        why: "You see what is still open, and need not go by a feeling.",
        when: "Before you pass a profile on, or start a long playthrough with it.",
    }
    MEASURE = "Measure gate" {
        what: "Goes through all questions for the open profile and writes the answers below. It reads the game, the mods and the records of your runs, and changes none of them.",
        why: "The answers come from the files, and not from memory.",
        when: "After you changed the profile, or have played with it for the first time.",
    }
    GATE_SUMMARY = "How the questions were answered" {
        what: "How many are in order (ok), want a look (attention), stop the profile (blocked), can only be judged by you (manual), and have no answer yet (unknown).",
        why: "Once nothing is blocked and nothing wants attention, only your own judgement is left.",
        when: "After each measurement, to see whether you came closer.",
    }
    GATE_STATUS = "The answer to one question" {
        what: "Green means that it is in order, amber that you should look at it, red that it keeps the profile from being finished. Grey stands for what only a person can judge, or what cannot be answered yet.",
        why: "The colours lead you to what is left to do.",
        when: "Go for the red ones first, then for the amber ones.",
    }
    GATE_ITEM = "One question of the gate" {
        what: "The short name of one thing that is looked at. The line in this hint says what it asks, and the words at the right tell what was found.",
        why: "You learn what a finished profile means here.",
        when: "When a name such as corpus or preflight tells you nothing.",
    }
    GATE_DETAIL = "What was found" {
        what: "The reason for the answer: what was counted, which mods are meant, or what is still missing.",
        why: "It names what you have to do so that the answer changes.",
        when: "When the sign at the left is not green.",
    }
    GATE_OTHER = "Measured for another profile" {
        what: "The figures above belong to the profile that is named here, and not to the one that is open. Measure gate answers the questions for the open one.",
        why: "You do not take the state of one profile for that of another.",
        when: "After you changed to another profile.",
    }

    RUN_RECORDS = "Records of the last run" {
        what: "Under which number the manager wrote down the last run, how it ended, and where its journal lies. Opened, it shows both.",
        why: "With them the right record is found among many.",
        when: "When you search the logs yourself, or send them to somebody who helps you.",
    }
    LAST_RUN = "The last run" {
        what: "How the last run ended, the number the game gave back when it closed, and in brackets the name of the run. An exit code of 0 means that it closed in the usual way.",
        why: "Another number often stands for a crash, and can be looked up.",
        when: "After the game disappeared without a message.",
    }
    LATEST_JOURNAL = "The latest journal" {
        what: "The file in which the manager wrote down every step of the newest run: which files it put into the game and which it took out again.",
        why: "It is what the manager cleans up with, and proves what was in the game.",
        when: "When a file is in the game folder and you do not know where it comes from.",
    }

    SAVE_SETS = "Save sets" {
        what: "A save set keeps saves apart from the others, with every state they had. A profile that plays on one gets its saves before the game starts, and the progress is kept in it afterwards. The saves of the game itself stay as they are.",
        why: "Two games that should not mix each keep their own saves, and an old state can be looked up again.",
        when: "When you play a second game beside your main one, or try a mod that could harm a save.",
    }
    SETS = "All save sets" {
        what: "Every set of this game, with how many states of it were kept. The line in the accent colour is the one that the open profile plays on.",
        why: "You see which games you have, and which one the next start goes on with.",
        when: "When you want to go on with another game, or look up what one of them had.",
    }
    SETS_READ = "Read the save sets again" {
        what: "Reads the sets, their states and the list of games again from the disk. No save is changed.",
        why: "What another window or a command did shows up here.",
        when: "When a set is missing that you have just made somewhere else.",
    }
    SET_NAME = "Name of a new save set" {
        what: "How the new set is to be called. The name must not be in use yet, and nothing is made before you click the button beside it.",
        why: "A good name says which game it is, such as the profile and the month.",
        when: "Before you make a set.",
    }
    SET_CREATE = "Copy the game's saves into it" {
        what: "Makes a new set with this name and copies the saves into it that the game has now. The saves of the game stay where they are, and no profile plays on the set until you choose it.",
        why: "You get a second game that begins where the first one is.",
        when: "Before you try something with a mod that your main game should not have.",
    }
    BOUND_SET = "What this profile plays on" {
        what: "The saves that the next start uses. Without a set these are the ones in the game's own folder, unless the profile is set to keep saves of its own.",
        why: "You know which game goes on before you press Play.",
        when: "Before you start the game, above all after a change of the profile.",
    }
    KEEP_NOW = "Keep the saves as they are" {
        what: "Adds the saves that the game has now to the set of this profile as its newest state. The next start goes on from it. Earlier states stay, and the saves of the game are not changed.",
        why: "What was saved without the manager is not lost to the set.",
        when: "After you played without the manager, or put a save into the folder yourself.",
    }
    PLAY_ON_OWN = "Play on the game's own saves" {
        what: "The open profile plays on no set any more. It happens at once and deletes no save: the set stays in the list, and you can choose it again.",
        why: "The profile goes back to the saves that every other one uses.",
        when: "When you are through with a second game, or chose the wrong set.",
    }
    SAVE_SET = "A save set" {
        what: "Saves that are kept apart, with the number of states that were kept and when the last one was.",
        why: "The newest one tells which game you played last.",
        when: "When you look for a certain game among several.",
    }
    SET_STATES = "States" {
        what: "Lists below this line every state of the set that was kept, the newest first, and lets you see what came since each of them. It only reads.",
        why: "A set forgets nothing: here is what it had, and when.",
        when: "When you want to know how far a game was on a certain day.",
    }
    STATES_CLOSE = "Fold the states away" {
        what: "Closes the list of the states below this set.",
        why: "The other sets are in sight again.",
        when: "When you have found what you looked for.",
    }
    SET_IS_OURS = "This profile's set" {
        what: "The open profile plays on this set: the next start puts its saves in place, and what you achieve is kept in it as a new state.",
        why: "You see at once which set the next game goes to.",
        when: "Before you start the game with a profile that you have not used for long.",
    }
    PLAY_ON_SET = "Play on it" {
        what: "Lets the open profile play on this set from the next start on, in place of what it uses now. No save is moved or deleted.",
        why: "You change from one game to the other without copying files.",
        when: "When you want to go on with this game.",
    }
    STATE = "One kept state" {
        what: "The saves as they were at one moment, why they were kept, and what is known of them. A state is written once and not changed afterwards.",
        why: "It is a point that you can compare with, however much you played since.",
        when: "When you look for the state before something went wrong.",
    }
    STATE_IS_ACTIVE = "Goes on from here" {
        what: "The next game on this set begins with the saves of this state. It is the newest one, unless you went back to another.",
        why: "You see what you will find in the game.",
        when: "Before you start, when a set had several states on one day.",
    }
    COMPARE_STATE = "What came since" {
        what: "Compares this state with the one that the next game goes on from: which save files are new, changed or gone, and what lies between them in progress and money.",
        why: "You see what the games since then brought, without starting the game.",
        when: "When you wonder whether an evening was kept, or how far you were back then.",
    }
    COMPARE_CLOSE = "Close the comparison" {
        what: "Takes the comparison below this line away.",
        why: "The list is short again.",
        when: "When you have read it.",
    }
    MORE_STATES = "Older states" {
        what: "Lists all states of this set, and with a second click only the newest again.",
        why: "A set that is played for months has many of them.",
        when: "When the state that you look for is older than those shown.",
    }
    DIFF_TOTAL = "The save files since then" {
        what: "How many save files came, changed or went from this state to the one that the next game goes on from.",
        why: "Without a change nothing was saved in between.",
        when: "When you want to be sure that a game was kept.",
    }
    DIFF_PROGRESS = "What changed in the save" {
        what: "What the save of this state said, and after the arrow what the present one says, as far as the saves of this game can be read.",
        why: "It is the progress of all games since then in one line.",
        when: "When you compare two evenings, or look for the moment at which something was lost.",
    }
    DIFF_FILE = "A save file that differs" {
        what: "One file that is not the same in both states, and what became of it: new, changed or gone.",
        why: "The number in its name is the slot in the game, so you see which game was saved.",
        when: "When you use several slots and want to know which one a game wrote.",
    }
    OTHER_TOOLS = "Files of other tools" {
        what: "For recordings, emulator states and other files that belong to one of these states: brings a folder in as a new state, or notes a file beside one. A click unfolds it.",
        why: "What another tool made can be found again with the save that it belongs to.",
        when: "When you test with such a tool. For playing it is not needed.",
    }
    PROVIDER = "The tool" {
        what: "Which tool the files come from. Both buttons need it, and bringing a folder in takes one of these: save-file, runtime, emulator, input-lab or xvpe.",
        why: "The manager checks some kinds of files, and has to know which it has.",
        when: "Before you bring something in or note a file.",
    }
    FORMAT = "The form of the file" {
        what: "In what form the file is, in words of your own. It may stay empty, and it is only noted beside the file.",
        why: "It helps you to tell two files of one tool apart later.",
        when: "When a tool writes several kinds of files.",
    }
    IMPORT_SNAPSHOT = "Bring a folder in" {
        what: "Asks for a folder and copies what is in it into this set as its newest state. The next game of the set goes on from it. The folder itself is not changed.",
        why: "Saves that another tool made become part of this game.",
        when: "When you have saves from elsewhere that this set should go on with.",
    }
    LINKED_STATE = "The state that a file belongs to" {
        what: "Which state the next file is noted beside. At first it is the one that the next game goes on from.",
        why: "A recording is of use only with the save that it begins with.",
        when: "Before you note a file that belongs to an older state.",
    }
    LINK_FILE = "Note a file" {
        what: "Asks for a file and notes its place and its fingerprint beside the chosen state. The file is not copied, so it has to stay where it is.",
        why: "You find it again with the save that it belongs to, and see whether it was changed.",
        when: "After a recording or a test that began with this state.",
    }
    LINKED_FILE = "A noted file" {
        what: "A file of another tool that belongs to a state, with the place where it lies. The manager keeps no copy of it.",
        why: "You know which file goes with which save.",
        when: "When you want to repeat a test.",
    }
    UNLINK_FILE = "Take it away" {
        what: "Forgets that this file belongs to the state. It happens at once, and the file itself is not touched.",
        why: "Files that no longer exist need not stand here.",
        when: "When you noted the wrong file.",
    }
    PAST_GAMES = "Played on save sets" {
        what: "The last games that were played on a set of this game, the newest first. Games on the game's own saves are on the Saves page.",
        why: "You see which game brought which progress, and that it was kept.",
        when: "When some progress is missing and you want to know where it went.",
    }
    IN_PLAY = "The game is running" {
        what: "The game was started with the saves of this set. When it closes, they are kept as a new state, and nothing has to be done for it.",
        why: "You know where the progress of the present game will be kept.",
        when: "While you play. Do not copy saves by hand before the game is closed.",
    }
    NOTHING_PLAYED = "Nothing played on a set" {
        what: "No game of this list was started with a save set. As long as a profile plays on the game's own saves nothing is noted here.",
        why: "An empty list is no sign of a fault.",
        when: "Before your first game on a set.",
    }
    INTERRUPTED = "A game that was cut off" {
        what: "The manager put saves in place for this game and could not tidy up afterwards, because it or the computer was stopped. The progress may lie only in the save folder and not be in the set yet.",
        why: "You learn of it before another start mixes the saves up.",
        when: "When you see it, keep its progress with the button below before you play again.",
    }
    RECOVER = "Keep its progress" {
        what: "Keeps the progress of the game that was cut off as the newest state of its set, and then puts back the saves that were there before and are in no set. You are asked first.",
        why: "Neither the progress nor your other saves are lost.",
        when: "After a crash of the computer or the manager, once the game is really closed.",
    }
    PAST_GAME = "One game on a set" {
        what: "When it began, on which set, how long it took, which save files it brought, and with what error the game closed, if it did.",
        why: "It tells which evening brought which progress, and whether it was kept.",
        when: "When you look for the game in which something was lost.",
    }
}
