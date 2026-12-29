//! What is said about the Saves page, the save picker and what is asked about a save.

hints! {
    SAVES = "Saves" {
        what: "All saves of this game in one place: the ones the game finds now, the ones kept for the open profile, and the copies that were taken of them.",
        why: "You see how far each save is without starting the game, and you find the way back when one is lost.",
        when: "Before you try new mods, and whenever a save is missing, broken or older than you remember.",
    }
    LOOK_AGAIN = "Look at the save folder again" {
        what: "Lists the saves, their copies and the history again from the disk. No file is changed. Backup settings below that you typed in and did not store go back to what is stored.",
        why: "What another program did in the folder shows up without closing the manager.",
        when: "After you copied, renamed or deleted a save by hand.",
    }
    OPEN_EDITOR = "Save editor" {
        what: "Opens the window that shows the values inside a save and lets you change them. Nothing is written until you have looked at the changes and pressed Apply to save there.",
        why: "Money, weapons or a mission that got stuck can be put right without playing hours again.",
        when: "When something in a save went wrong, or you want to look up a value in it.",
    }
    RECORD = "Record" {
        what: "Notes for every save in the folder its name, size and date, and that it belongs to the open profile. The note goes into the manager's own history. The saves themselves are not touched.",
        why: "Later the manager can tell which profile an old save was made with, instead of guessing it by dates.",
        when: "After you played without the manager, because starts from here are noted by themselves.",
    }
    SNAPSHOT_NOW = "Snapshot now" {
        what: "Copies the saves of the game's folder into a new dated folder of copies. Your saves stay as they are. The oldest copies beyond the number to keep are deleted. No copy is made while Do nothing is chosen for the backups.",
        why: "A copy that you took yourself is the surest way back, whatever a mod or a mission does next.",
        when: "Before a mission you may regret, a new mod, or an edit of the save.",
    }

    OF_PROFILE = "Saves of this profile" {
        what: "The saves that belong to the open profile and are kept apart from those of other profiles. The next launch puts them into the game's folder, and what you save while playing comes back here.",
        why: "A profile with many mods and one without any cannot spoil each other's saves.",
        when: "When you want to know from which save the next launch goes on.",
    }
    OF_PROFILE_BEFORE = "Earlier saves of this profile" {
        what: "Older states of this profile's saves, the newest first. Each one is whole and can be looked at or gone back to. Looking changes nothing.",
        why: "A session in which you saved leaves such a state, so a bad evening is not the end of a playthrough.",
        when: "When a mission is stuck, a save got damaged, or you want to undo what you did in the last session.",
    }
    IN_FOLDER = "Saves in the game's folder" {
        what: "The save files that lie where the game itself looks for them right now. The game shows the same ones in its own menu for loading.",
        why: "It tells you what the game will find when it is started without the manager.",
        when: "When a save does not appear in the game, or you are not sure which one is the newest.",
    }

    SNAPSHOTS = "Snapshots" {
        what: "Dated copies of the game's saves, made at each launch, before a Restore and with Snapshot now. They lie in the backup folder, where the game does not look for its saves.",
        why: "A save that was overwritten or damaged can be put back from here.",
        when: "When you want to return to how your saves were on an earlier day.",
    }
    OVERWRITE_NEWER = "Allow overwriting newer saves" {
        what: "Restore refuses to replace a save that is newer than its copy. With this switch on it does so all the same. The saves of now are copied first in either case.",
        why: "Off, it keeps you from losing the last hours of play to an older copy by mistake.",
        when: "Turn it on only when you have played on and want to go back to the older copy on purpose.",
    }
    SNAPSHOT_DAY = "Snapshots of one day" {
        what: "The copies that were taken on this day, and how many there are. A click folds the day out or in.",
        why: "You find a copy by the day you played, without reading long names of folders.",
        when: "When you remember on which day your save was still good.",
    }
    SNAPSHOT = "Snapshot" {
        what: "One copy of all your saves at the time given on the left. Below it stands the newest save in it with its progress. Nothing saved since means that it equals the copy before.",
        why: "Time and progress together tell you which copy is the one you want back.",
        when: "Read it before you press Restore, to be sure that you take the right one.",
    }
    RESTORE = "Restore" {
        what: "Puts this copy back into the game's folder, after asking you. Files of the same name are replaced, others stay, and the saves of now are copied first. If the folder holds saves that are not of the copy's profile, they stay, and that profile's next launch begins with the copy.",
        why: "It brings back a lost or damaged save with its own date, and the copy of the saves of now undoes it.",
        when: "When the game does not load your save any more, or you want to play from an earlier point.",
    }

    MORE = "More about saves" {
        what: "Three parts that open with a click: how copies are kept, a search for the mods that an old save was made with, and what was noted about your saves.",
        why: "They are needed seldom, so they stay out of the way of the saves themselves.",
        when: "When you want to change how many copies stay, or look into the past of a save.",
    }
    POLICY = "Backups and save folder" {
        what: "Sets for the open profile what is copied before the game starts, how many copies stay, and in which folders the saves and their copies are. It counts once you press Save for this profile.",
        why: "A profile for trying things out can keep more copies than the one you play every day.",
        when: "When the copies take too much room, or the manager looks for the saves in the wrong folder.",
    }
    BEFORE_LAUNCH = "Before each launch" {
        what: "Chooses whether the manager copies your saves each time it starts the game with this profile.",
        why: "A copy from right before the start lets you undo a whole session.",
        when: "Look here when you wonder why there are so many copies, or none at all.",
    }
    COPY_SAVES = "Copy the saves" {
        what: "Before the game starts, the saves are copied to the backup folder. Where nothing was saved since the last copy, that one is used again and no second one is made.",
        why: "You never have to think about it, and a copy is there when you need one.",
        when: "This is the right choice for nearly everybody, above all while you try out mods.",
    }
    ASK = "Ask" {
        what: "Does the same as Copy the saves at the moment: the saves are copied before each start, and no question appears.",
        why: "Your saves are safe with it, so a profile that is set to this needs no change.",
        when: "Choose Copy the saves instead, which says plainly what happens.",
    }
    DO_NOTHING = "Do nothing" {
        what: "No copy is made before a start, and Snapshot now makes none either. Copies that exist already stay, and can be restored as before.",
        why: "It saves room and a moment at the start where the saves are looked after by something else.",
        when: "Only when another program copies your saves already, or you do not care about them.",
    }
    KEEP = "Snapshots to keep" {
        what: "How many of the newest copies stay, from 1 to 100. Beyond them the last copy of each of 30 earlier days stays too. All others are deleted when the next copy is taken.",
        why: "It keeps the folder small, and Progress over the saves on the Completion page still has a point for each day.",
        when: "Raise it before you try many mods in a row, and lower it when the disk gets full.",
    }
    SAVE_FOLDER = "Save folder" {
        what: "The folder in which the game keeps its saves. Leave it empty, and the manager looks for it in the places where this game usually writes.",
        why: "All pages about saves, progress and the map read the saves from here.",
        when: "Fill it in when your saves are not listed although the game loads them.",
    }
    BACKUP_FOLDER = "Backup folder" {
        what: "The folder into which the copies of your saves go. Left empty, it is a folder of the manager inside the game folder. Copies that are in the old place are not moved.",
        why: "On another disk the copies also survive when the one with the game breaks.",
        when: "When you want the copies on a second disk or in a folder that is backed up online.",
    }
    KEEP_POLICY = "Save for this profile" {
        what: "Stores the four settings above in the open profile. They count from the next copy on. Other profiles, your saves and the copies that exist stay as they are.",
        why: "Until you press it, what you typed above has no effect. The button is here only while something is changed.",
        when: "After you changed one of the four settings.",
    }
    GENERAL_POLICY = "Use the general settings" {
        what: "Removes what this profile says about copies and folders, without asking. It follows the general settings of the manager again. No save and no copy is touched.",
        why: "One change of the general settings then reaches this profile too.",
        when: "When a profile no longer needs settings of its own.",
    }

    RECONSTRUCT = "Which mods was a save made with?" {
        what: "Takes the date of a save and lists the mod archives in your mod folders that are dated shortly before it. That is a guess by dates and no record. Nothing is changed.",
        why: "A save that needs certain mods often loads again once you know which ones they were.",
        when: "When a save from long ago does not load, and nobody wrote down its mods.",
    }
    WHICH_SAVE = "The save to look into" {
        what: "The path of the save whose mods you look for. A file name alone is enough for a save that the manager has noted once. Empty means the newest save in the game's folder.",
        why: "You can also ask about a save that lies somewhere else, for example in an old backup.",
        when: "Before you press Find out, unless it is your newest save that you wonder about.",
    }
    FIND_OUT = "Find out" {
        what: "Compares the date of the save with the dates of the archives in your mod folders and writes the closest ones below. It only reads.",
        why: "It spares you comparing the dates of dozens of downloads by hand.",
        when: "Once the save is named in the field beside it.",
    }
    FOUND_MODS = "What was found" {
        what: "Up to 12 mod archives that are older than the save, the closest first. High stands for less than 6 hours before it, medium for less than 2 days, low for longer. A recorded profile is what the manager really noted.",
        why: "Archives with high and dates close together were most likely put in for that save.",
        when: "Use it as a list of what to try first, and not as a proof.",
    }
    HISTORY = "History of saves" {
        what: "What the manager noted about your saves: copies taken, saves recorded, and saves that changed while the game ran. The number counts these notes, not the saves.",
        why: "It answers when a save was last written, and with which profile.",
        when: "When a save looks different from what you remember, and you want to know what happened to it.",
    }
    HISTORY_NOTE = "A note about a save" {
        what: "One thing that happened to your saves: how long ago, what it was, which save or copy, and the open profile of that moment. The note cannot be changed, and a click does nothing.",
        why: "This card has the whole note, with sizes and folders that do not fit into the line.",
        when: "When you look for the session in which a save was made or changed.",
    }

    SAVE = "A save" {
        what: "One save with its name, its progress and when it was made. The percentage and the bar are what the game itself counts. Below stand how long it was played, the district and the file, as far as the save tells them.",
        why: "You recognize a save by its place and progress, not by a file name.",
        when: "Compare them here before you load, edit or go back to one.",
    }
    SAVE_PLACE = "Where this save was made" {
        what: "A piece of the map around the place where you stood when you saved. A click shows this save on the Map page. The save is not changed.",
        why: "A place is remembered better than a date.",
        when: "When two saves have nearly the same progress and you want to know which is which.",
    }
    ON_MAP = "Map" {
        what: "Opens the Map page for this save, with what it has done and what is still missing. The Completion page shows the same save from then on. Nothing in the save is changed.",
        why: "You can also plan with a save that is not the newest one.",
        when: "When you want to see where in the game this save still has something to find.",
    }
    ON_CHECKLIST = "Checklist" {
        what: "Opens the Completion page for this save, with everything that is done and missing in it. The Map page shows the same save from then on. Nothing in the save is changed.",
        why: "Two saves can be compared by what they still lack.",
        when: "When you want to know what this save needs for 100 percent.",
    }
    EDIT = "Edit" {
        what: "Opens this save in the save editor. Opening changes nothing. The save is protected there until you say that you want to change it, and it is written only after a last look.",
        why: "You get to the values of exactly this save with one click.",
        when: "When you want to put something right in it, or look a value up.",
    }
    GO_BACK = "Go back to it" {
        what: "Has the profile go on from this older state, at once and without a question. The game's folder gets it with the next launch. Nothing is deleted: the newer state stays in the list and can be gone back to in the same way.",
        why: "It undoes one or more sessions without copying files by hand.",
        when: "When the newest save is damaged, stuck, or not what you wanted.",
    }
    STORY = "The story it belongs to" {
        what: "The game has more than one story with saves of its own, and this one belongs to the story named here. The colour stands for the same story everywhere.",
        why: "Saves of different stories lie in one folder and are easily mixed up.",
        when: "Before you load or edit a save, to be sure that it is of the right story.",
    }
    SHOWN_NOW = "Shown now" {
        what: "The Completion page and the Map page show this save at the moment. Map or Checklist on another save changes that.",
        why: "It explains why the checklist and the map look as they do.",
        when: "When the map marks something as missing that you are sure you have found.",
    }

    PICKER = "Save" {
        what: "Tells which save this page shows, and opens the list of all others when you click it. Choosing one changes no save. It only decides whose progress you look at.",
        why: "The checklist and the map can show an old save as well as the newest one.",
        when: "When the progress on this page is not the one you expect.",
    }
    READ_AGAIN = "Read the save and the game's files again" {
        what: "Reads the save, the files of the map and the pictures of the game anew. It only reads, and what is on the disk stays as it is.",
        why: "Usually a new save is noticed by itself. This helps where that did not work.",
        when: "After you exchanged game files, or when the page shows something older than your last save.",
    }
    READING = "What is being read" {
        what: "The save or the files of the game are being read. The page shows the state from before until this is done.",
        why: "You can tell that it is still working, and that the figures may change in a moment.",
        when: "Wait for it to go before you trust what the page shows.",
    }
    DAMAGED = "Damaged or changed by another program" {
        what: "This save does not match the check number or the length that is written in it. Either the file was cut off or spoiled, or another program changed it without correcting them.",
        why: "What the page reads out of such a save may be wrong, and the game may refuse to load it.",
        when: "Go to the Saves page and restore a copy if the game does not load it.",
    }
    COUNTED_ALONG = "Counted along with the game" {
        what: "The game runs, and this page says how it stands at this moment: what you have just done counts, before it is saved. The number is how many things the newest save does not have yet.",
        why: "You never go back for something that you have already, and you see what you would lose if the game stopped now.",
        when: "When the number grows, save in the game. Pick a save by hand to see how that one stands.",
    }
    ORIGIN = "Why this save is shown" {
        what: "Says where the save on this page comes from, and how long ago it was written: the newest one of the game's folder, one of the profile, or one that you picked.",
        why: "An old date explains why something you did today is not marked as done.",
        when: "When the page seems to be behind what you have played.",
    }
    OTHER_STORY = "Another story of the game" {
        what: "Shows the newest save of this other story on the page. The save that is shown now is left as it is, and a click on its story brings it back.",
        why: "You get from one story to the other without looking for its save in the list.",
        when: "When you play more than one story and want to see how far the other one is.",
    }
    NEWEST = "The newest save" {
        what: "Follows the game: this page always shows the save that was written last, and moves on by itself when you save again.",
        why: "You never have to choose, and your progress is up to date a moment after saving.",
        when: "While you play. Pick a single save only when you want to look at an older one.",
    }
    IN_GAME_FOLDER = "In the game's folder" {
        what: "Below stand the saves that the game itself can load at the moment, the newest first.",
        why: "They are the ones that you know from the game's own menu.",
        when: "When you look for a save by the name or the time that the game showed.",
    }
    OF_ONE_STORY = "Saves of one story" {
        what: "Below stand the saves of this story that lie in the game's folder, the newest first. The coloured stripe at their left is the colour of the story.",
        why: "Each story counts its own progress, so their saves are listed apart.",
        when: "When you want to see the checklist or the map of a certain story.",
    }
    KEPT_FOR_PROFILE = "Saves of this profile" {
        what: "Below stand saves that the manager keeps for the open profile, also older ones that are no longer in the game's folder.",
        why: "You can look back at what the map or the checklist was like weeks ago.",
        when: "When the save you want is not among those of the game's folder.",
    }
    SHOW_SAVE = "Show this save" {
        what: "Shows this save on the Completion page and the Map page, and stays with it when the game saves again. If marks for another save wait, you are asked about them first. The tick stands at the save that is chosen.",
        why: "An older save stays in view while you compare it with what you have now.",
        when: "When you want to see what was done or missing at an earlier point.",
    }
    OTHER_FILE = "Another file\u{2026}" {
        what: "Asks for a save file anywhere on this computer and shows it here. The file is only read, not copied and not moved.",
        why: "You can look into the save of a friend, or one from an old computer, without putting it into the game.",
        when: "When the save lies in a download, on a stick or in a backup.",
    }
    OPEN_SAVE = "Open this save" {
        what: "Opens this save of the game's folder in the editor, protected against changes until you say otherwise. If changes wait for the save that is open, you are asked about them first.",
        why: "You see the name and the time that the game gave it, and need no path.",
        when: "When you want to look into or change another save than the one that is open.",
    }

    PROTECTED = "Protected" {
        what: "No click can change this save now. Click here to start changing it. A question explains first what happens, and agreeing to it writes nothing yet.",
        why: "You can look around and click everywhere without fear for your save.",
        when: "Leave it like this for looking. Click it when you want to tick something off or edit a value.",
    }
    CHANGING = "Changing" {
        what: "Ticks and edits for this save are collected in the manager until you apply them. The file itself is unchanged so far. A click protects the save again, as long as no change waits.",
        why: "You see at a glance that clicks on this page now count as changes.",
        when: "Click it when you are done, or did not mean to change anything.",
    }
    START_QUESTION = "Change this save?" {
        what: "Asks before the first change of a save, and again after changes were written to it, so that no stray click counts. The three lines below say what happens then: changes are collected, looked at together, and written with a backup.",
        why: "Nothing happens to a save that belongs to you before you have agreed.",
        when: "Read it the first time. After that a glance at the name of the save is enough.",
    }
    ASKED_SAVE = "The save that would change" {
        what: "The file that your changes are meant for, and below it the folder or the profile it belongs to.",
        why: "Two saves can have similar names, and the changes should go into the right one.",
        when: "Check it before you agree.",
    }
    NOT_AGAIN = "Do not ask again for this save until the manager is closed" {
        what: "This save can be changed without the question until you close the manager, also after something was written to it. Without the tick it is protected again after each writing. Backups are kept either way.",
        why: "It spares you the question when you write to the same save several times.",
        when: "When you fix several things in one save, one after the other.",
    }
    START_CHANGING = "Start changing this save" {
        what: "Takes the protection off this save, and does what you clicked before the question came. That change is only noted. The file is written later, when you press Apply to save.",
        why: "You can collect as many changes as you like and still drop them all.",
        when: "When the save named above is the one that you want to change.",
    }
    LEAVING = "Changes that are not written" {
        what: "You are about to leave a save while changes for it wait. None of them is in the save yet, so you decide here whether they are written, dropped or worked on.",
        why: "Nothing that you prepared gets lost without you knowing.",
        when: "It appears by itself when you close or switch something with changes waiting.",
    }
    LEAVE_APPLY = "Apply to save\u{2026}" {
        what: "Opens the last look at the changes. You press Apply to save there to write them, with the old save kept, and what you were about to do goes on after it.",
        why: "You keep your changes and still get where you wanted to go.",
        when: "When you meant these changes and only forgot to write them.",
    }
    LEAVE_DROP = "Drop them" {
        what: "Throws the waiting changes away for good and goes on with what you were about to do. The save stays as it is, because nothing was written to it.",
        why: "You leave without any trace in your save.",
        when: "When you only tried something out, or clicked by mistake.",
    }
    KEEP_LATER = "Keep them for later" {
        what: "Closes the editor and remembers the changes. They are there when you open it again, until the manager is closed. They are not written to the save.",
        why: "You can look something up on another page and come back to them.",
        when: "When you are not done yet, but need the manager itself for a moment.",
    }
    STAY = "Go on changing" {
        what: "Closes this question and stays where you are. All changes wait as before, and nothing is written or lost.",
        why: "It is the safe answer when you are not sure.",
        when: "When you closed something by mistake, or want to look at the changes once more.",
    }

    MARKS_WAITING = "Items to mark in the save" {
        what: "So many items of the checklist were ticked or unticked by you and wait here. None of it is in the save yet. A second click on an item takes its tick back.",
        why: "You can collect them on the Completion page and the Map page and write them together.",
        when: "When a tick you set does not show in the game: it may still be waiting here.",
    }
    MARKS_APPLY = "Apply to save\u{2026}" {
        what: "Shows what would change in the save and what could break, before anything is written. After you agree there, the old save is kept and the marks are written into it.",
        why: "A mark can bring other values of the save with it, and you see them all beforehand.",
        when: "When you have ticked everything that you want, and the game is closed.",
    }
    MARKS_DISCARD = "Discard" {
        what: "Drops all marks that wait here at once. You are not asked, and they cannot be brought back. The save stays as it is, because nothing was written.",
        why: "The page shows again what the save really holds.",
        when: "When you were only trying it out. For a single mark, click its item again instead.",
    }
    MARKS_WRITTEN = "Items marked in the save" {
        what: "These marks were written into the save, and the save from before them was kept. The game shows them the next time you load it.",
        why: "It confirms that the writing worked, and offers the way back right beside it.",
        when: "Load the save in the game and look before you hide this line.",
    }
    MARKS_BACK = "Put the save back" {
        what: "Makes the save what it was before these marks, with its old date. The save of now is kept too. It works while nothing else has changed the save since, and with the game closed.",
        why: "One click undoes the writing, without looking for a backup.",
        when: "When the game behaves oddly after the marks, or you marked the wrong thing.",
    }
    HIDE_LINE = "Hide this line" {
        what: "Takes this message off the page. The marks stay in the save. The way back is still offered in the save editor afterwards.",
        why: "It gives the room back to the checklist or the map.",
        when: "When you have seen that everything is right.",
    }

    REVIEW = "Apply to save" {
        what: "The last look before a save is written. It lists every change with the old and the new value, and says what could go wrong. Until you press the button below, nothing is written.",
        why: "A mistake is found here, and not hours later in the game.",
        when: "Go through the list once, above all where a line is coloured.",
    }
    REVIEW_COPY = "Save a changed copy" {
        what: "The last look before a new file is written with your changes. The save that is open stays exactly as it is.",
        why: "You can try the changes in the game and still have the untouched save beside it.",
        when: "Check the name of the new file, then go through the changes.",
    }
    TARGET = "Written" {
        what: "The file that is going to be written, or the profile whose saves get a new state.",
        why: "You can be sure that it is the save you mean before anything happens.",
        when: "Read it when you have several saves with similar names.",
    }
    BACKUP = "Backup" {
        what: "Where the save from before the change is kept. The old state is there before the new one is written, and Put the save back returns to it.",
        why: "Whatever goes wrong, the save you have now is not lost.",
        when: "Note the folder if you want to copy the old save back by hand some day.",
    }
    GAME_STATE = "The game" {
        what: "Whether the game is running. A running game writes its own save over yours, so a save can be changed only while the game is closed. This is looked at again every few seconds.",
        why: "It keeps your changes from vanishing the next time the game saves.",
        when: "When the button below is off: quit the game, and it comes on by itself.",
    }
    DROP_STOPPED = "Leave out what cannot be written" {
        what: "Takes all changes off the list that would break the save, and keeps the rest. They are taken off your waiting changes too. Nothing is written by this.",
        why: "You can go on at once, without looking for the bad ones yourself.",
        when: "When the button for writing is off because of lines marked in red.",
    }
    ALL_RISKS = "Agree to all risky changes" {
        what: "One tick for all the risky changes above. It says that you know what can break, and lets them be written. Taking the tick off again takes all of them back.",
        why: "It is quicker than ticking each line when you have read them.",
        when: "After you have read why each of them is risky, not before.",
    }
    WRITE = "Apply to save" {
        what: "Writes the changes above into the save. The old save is kept first, at the place named after Backup, and Put the save back returns to it as long as nothing else changed the save.",
        why: "All changes go in together, so the save is never half changed.",
        when: "When the list shows what you want and the game is closed.",
    }
    WRITE_COPY = "Save the copy" {
        what: "Writes a new file with the changes above. The open save is not touched, and no file that exists is replaced. The editor goes on with the copy.",
        why: "To undo it, delete the new file. Your own save was never changed.",
        when: "When you want to test the changes first, or keep both versions.",
    }
    REVIEW_STAY = "Go on changing" {
        what: "Closes this look at the changes without writing. Everything that you changed is kept and waits as before.",
        why: "You can correct a value or add another one and come back here.",
        when: "When something in the list is not what you meant.",
    }
    REVIEW_COUNT = "How much is written" {
        what: "The number of changes in the list above that go into the save when you press the button. Values that follow from them are not counted.",
        why: "A number that is higher than you expect shows that a change slipped in.",
        when: "Compare it with what you meant to do before you press the button.",
    }
    REVIEW_BLOCKED = "Why it cannot be written yet" {
        what: "Names the one thing that stands in the way right now. The button beside it comes on once that is settled.",
        why: "You need not guess why the button is off.",
        when: "Whenever the button for writing does not react.",
    }
    REVIEW_GROUP = "Changes that belong together" {
        what: "The part of the save or of the checklist that the changes below belong to.",
        why: "A long list is easier to check part by part.",
        when: "When you look for one certain change among many.",
    }
    CHANGED_VALUE = "One change" {
        what: "The value that changes. At the right stand what the save holds now, an arrow, and what it is going to hold. A coloured frame means that something speaks against it, and the reason stands below.",
        why: "Old and new side by side show a typing mistake at once.",
        when: "Read each line once before you write to a save that matters to you.",
    }
    NEW_VALUE = "The new value" {
        what: "What the save is going to hold after you write it.",
        why: "It is shown as the game will read it, so a wrong digit is easy to see.",
        when: "Compare it with the old value at the left of the arrow.",
    }
    OLD_VALUE = "The value of now" {
        what: "What the save holds at the moment. It is kept with the backup of the save.",
        why: "It is the number to type in again if you want only this one back.",
        when: "When you are not sure any more what you changed.",
    }
    LEAVE_OUT = "Leave this change out" {
        what: "Takes only this change off the list and off what waits for the save. The others stay. In the editor Undo brings it back, a mark of the checklist you tick again.",
        why: "One doubtful change need not hold up the others.",
        when: "When a line is marked as risky, or you did not mean it.",
    }
    STOPS = "Cannot be written" {
        what: "This would break the save or the game, for the reason that stands here, so the manager does not write it. There is no tick to do it all the same.",
        why: "It protects a playthrough from a mistake that only shows later.",
        when: "Leave the change out with the cross, or go back and choose another value.",
    }
    RISKY = "Risky" {
        what: "This may break something in the game, for the reason that stands here. It is written only when you tick that you want it.",
        why: "You decide with the danger in view, and the old save is kept in any case.",
        when: "Read the reason and leave the change out when you are not sure.",
    }
    NOTE = "Good to know" {
        what: "Something that the change brings with it. It is not dangerous, and you need not agree to anything.",
        why: "You are not surprised by what you find in the game afterwards.",
        when: "Read it when you make this kind of change for the first time.",
    }
    AGREE = "I know, and want it written" {
        what: "Your word that you have read the danger above and want this change all the same. Without the tick the button for writing stays off. You can take the tick away again.",
        why: "Nothing that could break a save is written by accident.",
        when: "When you understand the reason and have a cause for the change.",
    }
    FOLLOWS = "What follows from it" {
        what: "Things to know that belong to no single line above. They come from several changes together, or from the save as a whole.",
        why: "Two harmless changes can still not fit together, and here you would see it.",
        when: "Read it after the changes themselves.",
    }
    CHECKLIST_FOLLOWS = "The checklist follows" {
        what: "Items of the checklist that turn to done or not done because of your changes, although you did not tick them yourself.",
        why: "It shows how one value moves your progress in other places.",
        when: "When you want to know why the percentage is different afterwards.",
    }
    VALUES_FOLLOW = "Values that are written for it" {
        what: "The game keeps some things in more than one place of the save. These values are changed along with yours, so that all places agree. Opened, the list shows each with its old and new content.",
        why: "Without them the game could find the save contradictory.",
        when: "When you want to know exactly what is written, down to the last value.",
    }
}
