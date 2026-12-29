//! What is said about profiles, their arguments and what one differs in from another.

hints! {
    // What can be done with the open profile as a whole.

    SET_ACTIVE = "Let Steam start this one" {
        what: "Makes the open profile the one that counts when none is named: for a start from Steam, for commands, and when the manager opens this game again. Its mods stay as they are.",
        why: "Steam starts the set of mods you want, without a question.",
        when: "When you are done with setting up a profile and want to play with it from now on.",
    }
    IS_ACTIVE = "Steam starts this profile" {
        what: "The open profile is the one that counts when none is named: for a start from Steam, for commands, and when the manager opens this game again.",
        why: "You know what you get when you press Play in Steam.",
        when: "Open another profile and press the button that stands here, when Steam should start that one.",
    }
    NAME_CARD = "Name and purpose" {
        what: "What the open profile is called where the manager shows it, and what it is for. Each field has a button to save it as soon as you change it. Enter does the same.",
        why: "A good name saves you from opening a profile to see what is in it.",
        when: "Right after you made a profile, and when its purpose changes.",
    }
    ALL_MODS_CARD = "All mods at once" {
        what: "How many mods of the open profile are on, with buttons to switch all of them. What was on before is remembered until you close the manager, and one click brings it back.",
        why: "Playing once without mods takes two clicks and not one for each mod.",
        when: "When you want to find out whether a mod is to blame for a problem.",
    }
    ALL_OFF = "All off" {
        what: "Switches off every mod of this profile at once. Nothing is deleted, and a button appears here that switches on again what was on.",
        why: "The next start shows the game as it was installed.",
        when: "When you want to know whether a problem comes from the mods.",
    }
    MODS_BACK = "Back to what was on" {
        what: "Switches on the mods that were on before you pressed All off or All on, and all others off. Mods that you added since then are off as well. It is remembered until you close the manager.",
        why: "A test with or without all mods leaves no trace.",
        when: "After the test, before you play on.",
    }
    ALL_ON = "All on" {
        what: "Switches on every mod of this profile at once, also those that you had left out on purpose. A button appears here that brings back what was on.",
        why: "It is quicker than a click for each mod.",
        when: "After you added many mods, or in a profile whose mods are all meant to be used.",
    }
    DELETE_PROFILE = "Delete" {
        what: "Deletes the open profile after asking you: its list of mods, their order and its settings. The mods stay in the library. The profile called default cannot be deleted.",
        why: "The list of profiles keeps only what you play with. A copy goes into the trash of the manager.",
        when: "When a profile was only a test, or you have a better one.",
    }
    COPIES_CARD = "Copy, pass on, delete" {
        what: "Makes a copy of the open profile under another name, renames it, writes it into a file for somebody else, reads such a file, or deletes it. The files of the mods stay where they are.",
        why: "A copy lets you try things while the profile that works stays as it is.",
        when: "Before larger changes, and to clear up when you are done.",
    }
    COPY_TO = "Copy to" {
        what: "The name for the copy of this profile. It is written in small letters and with underscores in place of blanks. A name that is taken is refused.",
        why: "A copy can be changed without risk for the profile it comes from.",
        when: "Before you try out new mods or another order.",
    }
    COPY_PROFILE = "Copy" {
        what: "Makes a new profile under the name typed beside it, with the same mods, order, dividers and start options. The files of the mods are not copied, both profiles use the same ones.",
        why: "You keep a version that works while you change the other one.",
        when: "When the profile runs well and you want to go on experimenting.",
    }
    RENAME_TO = "Rename to" {
        what: "The new name of this profile. It is what commands use, and it is written in small letters and with underscores in place of blanks.",
        why: "A short name is easier to type in a command.",
        when: "When the name was only meant for the time being.",
    }
    RENAME_PROFILE = "Rename" {
        what: "Gives the profile the name typed beside it. What belongs to it goes with it, and a name that is taken is refused. The profile called default keeps its name.",
        why: "Lists and commands then name the profile by what it is for.",
        when: "When you want another name everywhere. To change only what you see, write a title instead.",
    }
    PROFILE_TITLE = "Title" {
        what: "What is shown in place of the name of the profile, with blanks and capital letters as you like. The name itself stays.",
        why: "You can read at a glance what a profile is for.",
        when: "When the plain name says too little.",
    }
    SAVE_TITLE = "Save" {
        what: "Keeps the title, and the description with it. It is shown in the list of profiles and in headings. The name, the saves and the settings of the profile do not change.",
        why: "You can change the title as often as you like and nothing else has to follow.",
        when: "After you typed another title. It is here only while the field holds something else than what is kept.",
    }
    PROFILE_DESCRIPTION = "Description" {
        what: "What this profile is for, in your own words. It stands below the name in the list of profiles.",
        why: "After a break you still know what you had planned with it.",
        when: "When you have several profiles for the same game.",
    }
    SAVE_DESCRIPTION = "Save" {
        what: "Keeps the description, and the title with it.",
        why: "What you wrote is there the next time you open the profile.",
        when: "After you typed another description.",
    }
    EXPORT_BUNDLE = "Export\u{2026}" {
        what: "Asks for a place and writes this profile into one file: which mods, their order, their settings and the start options. The files of the mods are not in it.",
        why: "The same set can be built up again on another computer, or by somebody else.",
        when: "Before you change to a new computer, or to show others your setup.",
    }
    IMPORT_BUNDLE = "Import\u{2026}" {
        what: "Reads a file that was written with Export and opens the profile in it. A profile with the same name is not replaced. Mods that you do not have are named and must be imported.",
        why: "Order and settings come along and do not have to be made again.",
        when: "When you got such a file from somebody, or set the game up again.",
    }

    // Two profiles beside each other.

    COMPARE_PROFILES = "Compare profiles" {
        what: "Opens a part of this page where you choose two profiles and see in what they differ. Neither of them is changed.",
        why: "You see what one has that the other lacks without going through both lists.",
        when: "When the game works with one profile and not with the other.",
    }
    FIRST_PROFILE = "The first profile" {
        what: "The profile that is compared. It is the open one until you choose another.",
        why: "Any two profiles can be compared, whichever is open.",
        when: "When you want to begin with a profile other than the open one.",
    }
    SECOND_PROFILE = "The second profile" {
        what: "The profile that the first one is held against. It has to be another one than the first.",
        why: "Differences are told from the side of the first towards this one.",
        when: "When you know a profile that works, and want to hold the other one against it.",
    }
    COMPARED_PROFILE = "A profile to compare" {
        what: "Chooses this profile for the comparison. The profile that is open and the active one stay as they are.",
        why: "Comparing never changes what Play starts.",
        when: "When this is one of the two that you wonder about.",
    }
    COMPARE_TWO = "Compare" {
        what: "Lists the mods that only one of the two profiles has, those that are on in one and off in the other, and where their order differs.",
        why: "A short list names every difference that could matter.",
        when: "After you chose both profiles, and again when you changed one of them.",
    }
    CLEAR_REPORT = "Clear" {
        what: "Puts the result of the comparison away. The two profiles stay chosen, and you can compare them again.",
        why: "The page gets shorter again.",
        when: "When you have read the result, or it is out of date.",
    }
    REPORT = "What the two differ in" {
        what: "The result of the last comparison: mods that only one of them has, mods that are on in one and off in the other, and differences in the order. It does not follow later changes.",
        why: "The text can be marked and copied, for example to ask somebody for advice.",
        when: "When you look for the one difference that makes the game fail.",
    }

    // How the profile starts the game.

    START_CARD = "How it starts" {
        what: "What the open profile hands to the game when it starts: options, another program, a certain variant, and whether it is meant for playing alone. Each field shows what is kept and has a button to save a change.",
        why: "Two profiles of the same game can start in different ways.",
        when: "When a mod asks for an option or a program of its own.",
    }
    LAUNCH_ARGS = "Options" {
        what: "Words that are handed to the game when it starts with this profile, such as an option for a window. Blanks part them, and quotation marks hold words together. An empty field means none.",
        why: "Each profile can start the game in its own way.",
        when: "When a guide or a mod tells you to start the game with a certain option.",
    }
    SAVE_ARGS = "Save" {
        what: "Keeps the words typed beside it in this profile, for every start from now on. With an empty field it removes those that were saved before.",
        why: "You type them once and never have to think of them again.",
        when: "After you changed the field. Without it the game starts as before.",
    }
    LAUNCHER = "Program" {
        what: "The program that is started for this profile, as a path inside the folder of the game. An empty field takes the usual program of the chosen variant.",
        why: "Some mods come with a program of their own that has to start the game.",
        when: "When the instructions of a mod say that the game is started through another program.",
    }
    SAVE_LAUNCHER = "Save" {
        what: "Keeps the typed program for this profile. With an empty field the usual program of the game is used again.",
        why: "Play and Steam both use it, so it is set in one place.",
        when: "After you typed or emptied the path beside it.",
    }
    VARIANT = "Variant" {
        what: "The id of the way in which this profile starts the game, where the install has several. An empty field takes the one that is chosen for the install. The menu of the game at the top lists them.",
        why: "Profiles for different editions can stand side by side.",
        when: "When this profile needs another edition than your other ones.",
    }
    SAVE_VARIANT = "Save" {
        what: "Ties this profile to the variant with the typed id. With an empty field it is free again. A variant that you name yourself at a start still comes first.",
        why: "The profile cannot be started with the wrong edition by mistake.",
        when: "When the mods of this profile work with one variant only.",
    }
    ONLINE_POLICY = "Meant for" {
        what: "What this profile is meant for, playing alone or online. The lit one is set now. “Not said” means that you made no statement and nothing is checked.",
        why: "Playing online with mods can cost you your account, and this guards against it.",
        when: "With every game that also has an online mode.",
    }
    SINGLE_PLAYER = "Alone" {
        what: "Says that this profile is only for playing alone. The game is then started in its offline mode. If it has an online mode and no safe way to turn that off is known, the start is refused.",
        why: "You cannot get online with mods by accident.",
        when: "For each profile with mods, if the game has an online mode.",
    }
    ONLINE = "Online" {
        what: "Says that you want to go online with this profile. A start is then refused unless the game is found to be free of mods, or you take the risk with the switch that appears below.",
        why: "A forgotten mod is found before the servers of the game see it.",
        when: "For a profile without mods that you use to play with others.",
    }
    NO_POLICY = "Not said" {
        what: "Takes the statement back. The profile then says neither single player nor online, and a start is not checked for it.",
        why: "Games without an online mode do not need such a rule.",
        when: "When a start is refused because of a statement that you do not need.",
    }
    ONLINE_RISK = "Start it online with mods as well" {
        what: "Says that you know the risk and lets this profile start although it has mods. Online play with mods can break the rules of the game, and its protection against cheating may lock you out.",
        why: "The manager cannot tell whether a mod is allowed online, so the decision stays with you.",
        when: "Only when you are sure that the server you play on allows these mods.",
    }
}
