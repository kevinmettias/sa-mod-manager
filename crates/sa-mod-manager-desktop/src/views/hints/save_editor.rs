//! What is said about the save editor.

hints! {
    OPEN_ANOTHER = "Open another\u{2026}" {
        what: "Lists the saves of the game's folder, and lets you choose a file from anywhere else. Opening only reads the save. If changes wait here, you are asked about them first.",
        why: "You get from one save to the next without closing the editor.",
        when: "When this is not the save you meant, or you want to do the same in a second one.",
    }
    CHOOSE_FILE = "Choose a file\u{2026}" {
        what: "Opens the file window of Windows, where you pick a save that lies anywhere on this computer. It is read where it is, and not copied.",
        why: "Backups and saves of other people can be opened as well.",
        when: "When the save is not in the list above.",
    }
    OPEN_A_SAVE = "Open a save" {
        what: "The start of the editor. A click on a line opens that save. Every value in it can be looked at, and those that are understood can be changed.",
        why: "Opening changes nothing, so you can look around safely.",
        when: "Begin here each time no save is open.",
    }
    PATH = "The path of a save" {
        what: "Type or paste where a save lies, with its folder and its name. The Enter key or Open beside it opens it.",
        why: "It is the quickest way when you have copied the path from somewhere.",
        when: "When a message or a note gave you the whole path.",
    }
    OPEN = "Open" {
        what: "Opens the save whose path stands in the field beside it. If it cannot be read, the reason appears above.",
        why: "It does the same as the Enter key in the field.",
        when: "Once a path is typed in.",
    }
    WAITING = "Another save wants to be opened" {
        what: "You chose another save while changes for this one are not written. Nothing has happened yet. It also opens by itself once the changes are written to the save.",
        why: "Your changes are never thrown away without a word.",
        when: "Decide with one of the two buttons, or write the changes first.",
    }
    OPEN_WAITING = "Drop them and open" {
        what: "Forgets all changes that are not written, with their undo steps, and opens the other save. The save that is open now stays on the disk as it is.",
        why: "You get to the other save at once.",
        when: "When the changes were only a trial.",
    }
    KEEP_EDITING = "Keep editing" {
        what: "Stays with this save and its changes, and forgets about opening the other one.",
        why: "Nothing is lost, and the other save can be opened later in the same way.",
        when: "When you are not done here.",
    }

    TAB_MAIN = "Main" {
        what: "Shows what most people look for in a save, sorted into groups and called by plain names: money, health, weapons and the like, as far as the save has them.",
        why: "You need to know nothing about how the save is built.",
        when: "Start here. The other pages are for what you do not find on this one.",
    }
    TAB_FIELDS = "All fields" {
        what: "Lists every value that the editor knows in this save, each with the technical name it has there. The number tells how many there are.",
        why: "Many things that have no plain name yet can still be found and changed here.",
        when: "When Main does not have it, or a guide names the field you need.",
    }
    TAB_COMPARE = "Compare" {
        what: "Puts a second save beside this one and lists only what is different. Single values can be taken over from it.",
        why: "It shows what a mission, a mod or a repair changed inside the save.",
        when: "When you want one thing back from an older save without losing everything since.",
    }
    TAB_BYTES = "Bytes" {
        what: "Shows the content of the save number by number, and which field each part belongs to. A save that the game packs or encrypts is shown in the clear. Here nothing can be changed.",
        why: "It is the way to see what the editor does not understand yet.",
        when: "When you find out how a save is built, or write a package for a game.",
    }

    APPLY = "Apply to save\u{2026}" {
        what: "Opens the last look at your changes. It lists them all and says what could go wrong. The save is written only when you agree there, and the old one is kept as a backup.",
        why: "You can check everything once more before your save is touched.",
        when: "When all values are as you want them, and the game is closed.",
        keys: "Ctrl+S",
    }
    SAVE_COPY = "Save a copy\u{2026}" {
        what: "Asks for the name of a new file, shows the changes once more, and writes the changed save there. The open save stays as it is, and a file that exists is never replaced.",
        why: "You can try a change without risking the save you play with.",
        when: "When you are not sure that the game likes the change, or want both versions.",
    }
    DISCARD = "Discard all changes" {
        what: "Takes back every change that is not written yet, in one step and without a question. Undo brings them all back. The save itself is not touched.",
        why: "You are back at what the save really holds with one click.",
        when: "When you tried several things and want to begin anew.",
    }
    REDO = "Do it again" {
        what: "Repeats the step that you took back last. It only changes what waits here, and not the save.",
        why: "You can go back and forth between two states and compare them.",
        when: "When you undid one step too many.",
        keys: "Ctrl+Y",
    }
    UNDO = "Undo" {
        what: "Takes back your last step in the editor, and with further clicks the ones before it. What has been written to the save already is not undone by it.",
        why: "A slip costs nothing.",
        when: "When you changed the wrong value. For a save that is already written there is Put the save back.",
        keys: "Ctrl+Z",
    }
    OPEN_BYTES = "Open it on the Bytes page" {
        what: "Opens this save on the Bytes page, as it is on the disk, with the names of all places that are known. Changes you have not written yet are not in it.",
        why: "You see where a value is stored, and reach what the editor has no field for.",
        when: "When you want to find a value that is missing here, or to compare two saves byte by byte.",
    }
    UNFIT = "Values that do not fit" {
        what: "The save has no room for these values, or they are not the kind that belongs there, such as letters where a number stands. As long as one of them is left, nothing can be written.",
        why: "A value of the wrong kind or size would make the save unreadable.",
        when: "Look for the fields named here and correct them, or take them back.",
    }
    UNPROVEN = "Known from descriptions only" {
        what: "What these fields mean is written down somewhere, but nobody has checked in the game whether it is right. They can be changed all the same, and the old save is kept.",
        why: "You know where a surprise is most likely.",
        when: "Change one of them at a time, then look in the game whether it did what you expected.",
    }

    REPORT = "What the last writing did" {
        what: "The save was written, by you or by the game, and there is something to know about it. The lines tell what was done besides your changes, what was left out, or what the game changed meanwhile.",
        why: "Such notes explain a value that is not what you typed.",
        when: "Read it once before you load the save in the game.",
    }
    PUT_AWAY = "Put this away" {
        what: "Hides these notes. The save stays as it was written.",
        why: "The list below gets its room back.",
        when: "When you have read them.",
    }
    LAST_EDIT = "The last change made here" {
        what: "This save was last changed by the manager, at the time and in the way that stands here.",
        why: "You can tell a change of your own from what the game did.",
        when: "When a value is not what you remember from playing.",
    }
    PUT_BACK = "Put the save back" {
        what: "Makes the save what it was before the change named beside it, with its old date. The save of now is kept too. It works only while nothing else has changed the save since, and with the game closed.",
        why: "The change is undone in the file itself, also days later.",
        when: "When the game does not load the save any more, or the change was a mistake.",
    }
    LAST_STEP = "What was done last" {
        what: "The last thing that you did in the editor, or that the editor did for you.",
        why: "It confirms that a click had an effect.",
        when: "After an undo, or when you are not sure whether something was written.",
    }
    ABOUT_SAVE = "About this save" {
        what: "How the save was read: by which reader, how many values it found, and, where the save has a check number, whether that fits its content.",
        why: "A check number that does not fit means a damaged save, or one that another program changed.",
        when: "Look here first when the values make no sense.",
    }

    SEARCH_FIELDS = "Search fields" {
        what: "Lists only the fields that have these letters in their technical name or in their meaning. Capital letters make no difference.",
        why: "A save has hundreds or thousands of fields, and a word finds the few you need.",
        when: "Type what it is about, such as money or health.",
        keys: "Ctrl+F",
    }
    GROUP = "Which part of the save" {
        what: "The fields of a save lie in groups, such as the player or the garages. The one chosen here is listed, and all others are hidden.",
        why: "You can read through one part from top to bottom.",
        when: "When you do not know the name of a field, but what it belongs to.",
    }
    GROUP_ALL = "All fields" {
        what: "Lists the fields of every part of the save again.",
        why: "Nothing is left out by a part that you chose earlier.",
        when: "When a search finds nothing although the field should be there.",
    }
    GROUP_ONE = "One part of the save" {
        what: "Lists only the fields that lie in this part of the save. What you have changed in other parts still counts.",
        why: "It makes a long list short enough to read.",
        when: "When what you want to change belongs to this part.",
    }
    ONLY_EDITABLE = "Only what can be changed" {
        what: "Hides the fields that can only be looked at, because too little is known of them or a change would break the save.",
        why: "Every line that is left has something you can set.",
        when: "When you want to change something and are not just curious.",
    }
    ONLY_CHANGED = "Only my changes" {
        what: "Lists only the fields that you changed and did not write yet, each with a button that goes back to what the save has. The number counts your changes.",
        why: "You see on one page what is about to go into the save.",
        when: "Before you press Apply to save, or to find a change that you want to take back.",
    }
    FIELD_COUNT = "How many fields are listed" {
        what: "The number of fields that fit the search, the group and the switches above, and how many the save has altogether.",
        why: "It reminds you that something is hidden at the moment.",
        when: "When a field is missing from the list: empty the search or choose All fields.",
    }
    SHOW_ADDRESS = "Change an address that is not in the list" {
        what: "Shows or hides two fields in which you name a place in the save yourself, and what it is to hold. Showing them changes nothing.",
        why: "It reaches values that nobody has given a name yet.",
        when: "When a guide or a forum tells you an exact address.",
    }
    ADDRESS = "The address of a value" {
        what: "The technical name of a field, or its block, its kind and its place in that block. The grey text in the empty field shows one of each.",
        why: "It says exactly which bytes of the save are meant.",
        when: "Copy it from a trustworthy source. A wrong address changes something else.",
    }
    ADDRESS_VALUE = "The value it is to hold" {
        what: "What the place named beside it is going to hold, as a number or as text, whatever belongs there.",
        why: "You decide it yourself, without a list to choose from.",
        when: "After the address is typed in.",
    }
    ADDRESS_STAGE = "Change it" {
        what: "Adds this change to those that wait, and the field to the list below. Nothing is written to the save by it, and Undo takes it back.",
        why: "It goes through the same last look as every other change.",
        when: "When the address and its value are filled in.",
    }

    PRESETS = "Change several fields at once\u{2026}" {
        what: "Ready made sets of changes that fit this save. Choosing one only shows what it does. The button beside it makes the changes.",
        why: "Things that belong together are set together, without looking for each field.",
        when: "When you want something common done, for example full supplies.",
    }
    PRESET = "A ready made set of changes" {
        what: "One set to choose. It changes nothing until you press the button beside the list. A pale name means that the save already has all of it.",
        why: "You need not know which fields are behind it.",
        when: "When its name says what you want to reach.",
    }
    PRESET_MAKE = "Make the changes" {
        what: "Adds all changes of the chosen set to those that wait, as one step that a single Undo takes back. The save is written only with Apply to save.",
        why: "Many fields are filled in without a typing mistake.",
        when: "After you have read what the set does.",
    }

    SEARCH_PAGE = "Search this page" {
        what: "Shows only the values with these words in their name or in the title of their group. Other common names of a thing are found too.",
        why: "You find a weapon or a figure without scrolling through all groups.",
        when: "When you know what the thing is called in the game.",
        keys: "Ctrl+F",
    }
    SEARCH_ALL = "Search all fields for it" {
        what: "Takes your words to the page All fields and looks for them there, among everything the save holds.",
        why: "Much of a save has only a technical name, and is found there alone.",
        when: "When this page has nothing by that name.",
    }
    ON_CHECKLIST = "Find it on the checklist" {
        what: "Opens the checklist of this save with what is called like your words. The number says how many things that are.",
        why: "Missions, stores, upgrades and finds are marked as done or not done there, and this page has only values such as money and weapons.",
        when: "When you want to change what you have done or own.",
    }
    NAMED_GROUP = "Values that belong together" {
        what: "A group of values about the same thing, such as one character or one kind of weapon.",
        why: "What you want to change together stands together.",
        when: "Go through the titles first, then through the lines.",
    }
    COLUMN = "A column of values" {
        what: "Says what the fields below it stand for. In one line all fields are about the same thing, and each column is another side of it.",
        why: "You do not take the count of something for its kind.",
        when: "Read it before you type into one of several fields in a line.",
    }
    NAMED_VALUE = "A value of the save" {
        what: "What this line sets. A coloured name means that you changed it and that it is not written yet. A click with the right mouse button leads to it on the page All fields.",
        why: "The name says what it is in the game, and this card what is known about it.",
        when: "Read it when you are not sure what a value does.",
    }
    SHOW_AMONG_ALL = "Show it among all fields" {
        what: "Opens the page All fields with exactly this value. Nothing is changed by it, and Main brings you back here.",
        why: "There you see its technical name, its limits and where that is known from.",
        when: "When you want to know more about it, or compare it with a guide.",
    }

    FIELD = "One field of the save" {
        what: "The technical name of a value, the part before the last dot being where it lies. A coloured name means that you changed it. A right click offers to copy it or to show its bytes.",
        why: "Guides and other tools use the same kind of names, so you can look it up.",
        when: "When you want to be sure which value you are about to change.",
    }
    SHOW_BYTES = "Show its bytes" {
        what: "Opens the page Bytes at the place where this value lies in the save.",
        why: "You see what stands before and after it, also what has no name.",
        when: "When you check the description of a save, or look for an unknown value near a known one.",
    }
    COPY_ADDRESS = "Copy the address" {
        what: "Puts the technical name of this field into the clipboard.",
        why: "No long name has to be typed, and no letter gets lost.",
        when: "When you want to ask somebody about the field, or write it down.",
    }
    COPY_VALUE = "Copy the value in the save" {
        what: "Puts what the save holds here into the clipboard. A change of yours that is not written is not what is copied.",
        why: "You can keep the old value, or paste it into another field.",
        when: "Before you change a value and want to note what it was.",
    }
    LOOK_ONLY = "This can only be looked at" {
        what: "The value is shown and cannot be set. Its meaning is not certain, it follows from other parts of the save, or nobody has described yet which values it may have.",
        why: "It keeps the save in order, and you can still read the value.",
        when: "When you wonder why a line has no field to type into.",
    }
    MEANING = "What the field means" {
        what: "A short description of the value, as far as somebody has found it out. Below stand its kind, its place in the save, how certain the meaning is and where it is known from.",
        why: "Technical names say little. This tells what the game does with the value.",
        when: "Before you change something that you do not know yet.",
    }
    NUMBER = "A number to change" {
        what: "Drag it to the left or right, or click it and type. It takes no number that the save has no room for. The change only waits here until you apply it to the save.",
        why: "Small steps are quick to drag, exact ones quick to type.",
        when: "When you know which number the game should find there.",
    }
    TEXT = "A value to type" {
        what: "Click into it and type the new value. If it does not fit, it turns red and says why. The change only waits here until you apply it to the save.",
        why: "It takes names and numbers of every kind.",
        when: "When you want to set exactly what you have in mind.",
    }
    SWITCH = "Yes or no" {
        what: "On means yes and off means no. A click turns it over. The change only waits here until you apply it to the save.",
        why: "There is nothing to type wrongly.",
        when: "When something should be there or not, be allowed or not, be done or not.",
    }
    SLIDER = "A number within its limits" {
        what: "Goes from the least to the most that makes sense in the game. The number at its end can be typed as well. If the save has more than that, it stays until you move the slider.",
        why: "You cannot set anything by it that the game was not made for.",
        when: "When about right is good enough. For an exact number use the field at the end.",
    }
    CHOICE = "A choice by name" {
        what: "Opens the list of everything that can stand here, by the names of the game. Number with a figure means that the save has something nobody has named.",
        why: "You choose a thing and need not know its number.",
        when: "When you want another weapon, vehicle or place than the one in the save.",
    }
    NAME_SEARCH = "Search these names" {
        what: "Type a part of the name, and only the names that have it stay in the menu.",
        why: "You find one vehicle among more than a hundred without scrolling.",
        when: "When you know what you are looking for.",
    }
    CHOICE_ENTRY = "One of the choices" {
        what: "A click sets the value to this and closes the list. The change waits here, and Undo takes it back.",
        why: "It is certain to be something that the game knows.",
        when: "When this is what the save should have.",
    }
    VALUE_UNFIT = "This value does not fit" {
        what: "The save cannot take what was typed, for the reason below. Nothing can be written until it is corrected or taken back.",
        why: "You learn here what is wrong, and not from a broken save.",
        when: "Type another value, or press the button that goes back to what the save has.",
    }
    BACK = "Back to what the save has" {
        what: "Takes back your change of this one value. The others stay. Undo brings the change back if you did not mean it.",
        why: "One wrong value does not cost you the rest of your work.",
        when: "When this value should stay as it was.",
    }

    COMPARE_WITH = "Compare with" {
        what: "Chooses the second save. The list has the saves that the manager knows of this profile and those beside the open one, each with its date. The second save is only read and never changed from here.",
        why: "With one from before and one from after something, you see what it did.",
        when: "Take the save from right before the thing that you want to understand or undo.",
    }
    COMPARE_SAVE = "A save to compare with" {
        what: "Reads this save and lists where it differs from the open one. Edited here means that the manager wrote that version, and not the game.",
        why: "Date and note tell you which state it is.",
        when: "Choose the last one in which everything was still right.",
    }
    COMPARE_FILE = "Choose a file\u{2026}" {
        what: "Picks the second save from anywhere on this computer. It is read where it lies and stays as it is.",
        why: "You can compare with a backup, or with the save of somebody else.",
        when: "When the save you want is not in the list beside it.",
    }
    COMPARE_READING = "Something is being read" {
        what: "First the saves to choose from are looked up. The one that you choose is then read in full before its differences are listed.",
        why: "You can tell that something is happening, and that the list is not empty for good.",
        when: "Wait a moment until the sign is gone. A large save takes longer than a small one.",
    }
    COMPARE_FAILED = "It could not be compared" {
        what: "The words say what went wrong: the other save cannot be read, it is of another kind than the open one, or the saves to choose from cannot be listed. Neither save was changed.",
        why: "Only saves that the same reader understands name their values alike, so others are not compared at all.",
        when: "Choose another save above, or look whether the file is still where it was.",
    }
    SEARCH_VALUES = "Search values" {
        what: "Lists only the differences that have these letters in their name, in their group or in one of the two values. Capital letters make no difference.",
        why: "Two saves can differ in many things, and you usually want one.",
        when: "When you want to see whether a certain thing is different.",
        keys: "Ctrl+F",
    }
    SEARCH_DIFFERENT = "Search fields" {
        what: "Lists only the differing fields that have these letters in their technical name or their meaning.",
        why: "Thousands of fields can differ, and most of them are counters and places.",
        when: "When you know a part of the name, or what the field is about.",
        keys: "Ctrl+F",
    }
    ONLY_TAKEN = "Only what can be taken" {
        what: "Hides the differences that cannot be taken over into the open save.",
        why: "Every line that is left can be brought over, or is on its way already.",
        when: "When you compare in order to bring something back.",
    }
    EVERY_FIELD = "Every field" {
        what: "Lists all fields that differ, by their technical names. Without it only the values with a plain name are listed.",
        why: "Nothing that is different stays hidden.",
        when: "When the short list does not have what you look for.",
    }
    DIFFERENCES = "How much is different" {
        what: "How many values or fields are not the same in both saves, and how many of them the search, the group and the switches leave.",
        why: "Few differences mean that little happened between the two saves.",
        when: "Look here first after choosing the second save.",
    }
    TAKE_ALL = "Take all that are listed" {
        what: "Takes the other save's value for every line below that allows it, as one step that a single Undo takes back. What does not fit is left out and named. Nothing is written until you apply it to the save.",
        why: "A whole set of values comes back with one click.",
        when: "After a search or a group has narrowed the list to what you want.",
    }
    ALL_DIFFERENCES = "What is compared" {
        what: "How many fields differ altogether, counted by their technical names, or which fields are looked at. Counters and places change with every minute of play.",
        why: "A high number is normal and no sign of damage.",
        when: "When the number of differences surprises you.",
    }
    HEAD_VALUE = "Value" {
        what: "What is different, by its plain name. The group it belongs to stands at the end of the line.",
        why: "You recognize a thing by the name it has in the game.",
        when: "Read down this column to find what you look for.",
    }
    HEAD_FIELD = "Field" {
        what: "Where the difference lies, by its technical name in the save.",
        why: "It is exact, and it is the name you can search for.",
        when: "When you need to know the very place of a difference.",
    }
    OPENED = "The opened save" {
        what: "What the save that is open in the editor holds on the disk. Changes that wait here are not counted in. This is the save that would change.",
        why: "Beside the other save it shows what you would give up.",
        when: "Compare it with the column to its right before you take a value.",
    }
    OTHER = "The other save" {
        what: "What the second save holds at the same place. That save is only read.",
        why: "It is what you would get by pressing Take.",
        when: "When you look for the state that you want back.",
    }
    DIFFERENT = "One difference" {
        what: "A value that is not the same in both saves. Both stand beside it, and Take at the end of the line brings the other one over.",
        why: "You can bring back single things and leave everything else.",
        when: "Read what is known about it on this card before you take it.",
    }
    DIFFERENT_GROUP = "Where it belongs" {
        what: "The group of the page Main in which this value stands.",
        why: "Two values can have the same name in different groups.",
        when: "When a name alone does not say whose value it is.",
    }
    TAKE = "Take" {
        what: "Changes this value to that of the other save, together with what the game keeps the same as it. A protected save asks you first. It waits with your other changes, Undo takes it back, and only Apply to save writes it.",
        why: "You need not copy the value by hand.",
        when: "When the other save has it right.",
    }
    TAKEN = "taken" {
        what: "The open save is going to get the value of the other one. It is among your changes and not written yet.",
        why: "You see which lines you have dealt with.",
        when: "To take it back, use Undo, or look for it with Only my changes on the page All fields.",
    }
    CANNOT = "cannot" {
        what: "This value cannot be taken over into the open save. The reason stands below.",
        why: "A value in a place where it means something else could break the save.",
        when: "When you wonder why the button is missing in this line.",
    }

    SEARCH_BYTES = "Search the bytes" {
        what: "Looks for the name of a field, for a value, or for bytes written as pairs such as 0a ff. What fits is listed below, and a click goes there.",
        why: "A number that you know from the game leads you to where it is kept.",
        when: "When you want to find out where the save has something.",
        keys: "Ctrl+F",
    }
    REGIONS = "Regions" {
        what: "Opens the list of the larger parts that the save is made of. Each line has the name of the part, where it begins and ends in the counting by sixteen, and what it holds.",
        why: "It gives you a rough map of the save.",
        when: "When you look at the bytes of a save for the first time.",
    }
    READER_SAYS = "What the reader says" {
        what: "Opens the notes that were made while the save was read, for example about parts that are not known.",
        why: "They tell you how far the list of fields can be trusted.",
        when: "When fields are missing, or look wrong.",
    }
    HITS = "How many places fit" {
        what: "The number of places in the save that fit your search. Only the first ones are listed.",
        why: "Many hits mean that the search is too short to be sure.",
        when: "Type more of the name or of the value until few are left.",
    }
    HIT = "A place that fits" {
        what: "A click goes to this place, in the list of fields and in the bytes.",
        why: "You can look at one hit after the other without scrolling.",
        when: "When the search has found more than one place.",
    }
    CHOSEN_FIELD = "The chosen place" {
        what: "The field that the chosen byte belongs to, with its value. No known field means that this part of the save is not described.",
        why: "It connects the bare numbers with what they mean.",
        when: "After a click on a byte or on a field.",
    }
    BYTE_AT = "The chosen byte" {
        what: "How far this byte is from the start of the save, counted from 0 and written in the counting by sixteen that such tools use. Beside it stands the byte itself as a number.",
        why: "It is the exact place to name in a description.",
        when: "When you write down where something is kept.",
    }
    LOW_FIRST = "Low byte first" {
        what: "The numbers that begin at the chosen byte when the smallest part is stored first. Saves of games for the PC mostly do it like this.",
        why: "You need not work the number out from the bytes yourself.",
        when: "Look here first when you search for a number that you know from the game.",
    }
    HIGH_FIRST = "High byte first" {
        what: "The same bytes read the other way round, with the largest part first. Some games store their numbers so, above all those that come from a console.",
        why: "A senseless number often makes sense in the other order.",
        when: "When the line above shows nothing likely.",
    }
    NUMBER_KIND = "A way to read the bytes" {
        what: "The same bytes can stand for different numbers. The letter says which kind, and the figure how many bits it takes, 8 being one byte. A dash means that the save ends too early for it.",
        why: "The one that shows a number you know from the game is most likely the right one.",
        when: "When you try to find out what an unknown place holds.",
    }
    FIELD_TREE = "Fields" {
        what: "All fields that are known in this save, those that belong together under one title. A click shows the bytes of a field, and a click on a byte shows its field here.",
        why: "It is a table of contents for the numbers at the right.",
        when: "When you know what you look for and not where it is.",
    }
    BYTE_LIST = "Bytes" {
        what: "The whole save, 16 bytes in each line. A coloured ground means that a known field has these bytes, and bytes without a colour belong to none that is known. A click on a byte chooses it.",
        why: "Known and unknown parts can be told apart at a glance.",
        when: "When you want to look at what no field describes.",
    }
    TREE_FIELD = "A field in the save" {
        what: "A click goes to the bytes of this field. The small mark has the colour that its bytes have at the right.",
        why: "You see how much room it takes and what lies beside it.",
        when: "When you want to know where in the save a value is kept.",
    }
    TREE_GROUP = "Fields that belong together" {
        what: "The title over the fields that stand further in below it. It is a name for all of them and has no bytes of its own.",
        why: "Long lists of the same kind stay easy to read.",
        when: "When you want to find your way in a large save.",
    }
    BYTE = "One byte of the save" {
        what: "One byte, written with two signs from 00 to ff. A click chooses it and the field it belongs to, and the lines above then show which numbers begin here.",
        why: "This card says which field has the byte and what is known of that.",
        when: "When you want to know what lies at a certain place of the save.",
    }
    OFFSET = "Where the line begins" {
        what: "How far the first byte of this line is from the start of the save, in the counting by sixteen. In a save that the game packs, this counts the unpacked content and not the file on the disk.",
        why: "Other tools and descriptions name places in the same way.",
        when: "When you look for a place that somebody has told you.",
    }
    LETTERS = "The same bytes as letters" {
        what: "What the bytes of this line are when each is read as a letter. A dot stands for a byte that is no letter, figure or sign.",
        why: "Names and other texts in a save catch the eye here.",
        when: "When you look for a word in the save.",
    }
}
