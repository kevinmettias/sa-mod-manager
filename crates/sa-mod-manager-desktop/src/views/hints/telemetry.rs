//! What is said about the Telemetry page: runs, crashes and what each mod brought.

hints! {
    TELEMETRY = "Telemetry" {
        what: "What the manager wrote down while you used it: each time the game ran, how it ended, crashes by their place, and what each mod did. It stays on this computer and is sent nowhere.",
        why: "You can look up what happened and need not rely on your memory.",
        when: "When the game began to crash at some point, or you want to know how much you play.",
    }
    EXPORT_FIGURES = "Save figures" {
        what: "Writes what the manager itself counted, the table of the mods and the last events into a file, as JSON, a format for other programs. It goes into the folder of the manager inside the game folder. The line at the bottom says where.",
        why: "You can keep it, or work with it in a program of your own.",
        when: "When you want to make your own charts, or compare the figures of today with later ones. Runs that only Steam noted are not in it.",
    }
    STATE_REPORT = "Save report…" {
        what: "Asks where to save, and writes how things stand into one file: the profile, its mods, what the checks found, conflicts, requirements and the trash. Choose Markdown to read it, JSON for other programs.",
        why: "Somebody who helps you gets everything in one go.",
        when: "Before you ask for help in a forum. Look through it first, as it holds the names of your folders.",
    }
    TIMES_PLAYED = "Times played" {
        what: "How often the game ran, as far as the manager or Steam wrote it down. A start by the manager that crashed at once counts as well.",
        why: "Beside the time played it shows whether you play long or often.",
        when: "When you are curious, or compare it with “Ended badly”.",
    }
    TIME_PLAYED = "Time played" {
        what: "How long all these runs lasted together. Runs whose length nobody wrote down are not in it, so the true time can be longer.",
        why: "It counts what was really played, also without Steam.",
        when: "When you want to know how much time went into the game since you use the manager.",
    }
    IMPORTED = "Imports" {
        what: "How many mods in the library were brought in by the manager and have a record of it.",
        why: "It tells how large your collection is.",
        when: "When you compare it with what you think you have.",
    }
    ENDED_BADLY = "Ended badly" {
        what: "How many runs ended with a crash or an error. It is only shown when there was one.",
        why: "Compared with the times played it tells how stable your game is.",
        when: "Look here after a change of the mods: if it grows faster than before, the change was not good.",
    }
    FILES_COPIED = "Files copied" {
        what: "How many files of mods all runs and installs together put into the game. The same file counts again at every run.",
        why: "It shows how much work each start is.",
        when: "When starting takes long. An isolated copy or virtual files need less copying.",
    }
    FILES_OVERWRITTEN = "Files overwritten" {
        what: "How often a file of a mod took the place of one that was in the game folder already, over all runs and installs. The old file is kept aside and comes back when the run is over.",
        why: "It tells whether your mods add things or replace things.",
        when: "Many of them mean that the game folder matters: clean up after a crash.",
    }
    FILES_HELD_BACK = "Files held back" {
        what: "Files of mods that were not copied, as they belong to the loader, which brings mods into the game while it starts, or to another program that is installed once and not with each run.",
        why: "A mod cannot replace your loader with an old one without your knowing.",
        when: "When a mod needs a newer loader: install that by itself.",
    }
    DID_NOT_START = "Did not start" {
        what: "Launches in which the program of the game could not be started at all. What had been copied for them was taken out of the game folder again.",
        why: "You can tell a game that never began from one that crashed.",
        when: "When it grows, press “Check for problems” on the Play page, and see whether an antivirus program blocks the game.",
    }
    INSTALLED_FOR_GOOD = "Installs" {
        what: "How often mods were put into the game to stay there, and not only for one run.",
        why: "Such mods act also when the game is started without the manager.",
        when: "When a mod shows up in the game although no profile has it on.",
    }
    RUNS_TO_CLEAN = "Runs to clean up" {
        what: "How many runs still have files in the folder of the game, mostly because the game or the computer stopped in the middle. The run that goes on right now counts as well.",
        why: "Leftovers mix with the mods of the next run.",
        when: "Go to the Play page and press “Clean all that ended” once the game is closed.",
    }
    FILES_MISSING = "Files missing" {
        what: "How often a run looked for a part of a mod that was no longer in the library. The run went on without it.",
        why: "A mod with holes in it can crash the game.",
        when: "The table “By mod” names the mod. Import it again.",
    }
    TELEMETRY_SEARCH = "Search the telemetry" {
        what: "Shows only the events and the mods with these words in them. It works on both lists below, not on the figures and charts above.",
        why: "The history of one mod or one profile is found at once.",
        when: "When you want to know when a mod came in, or how a certain profile ran.",
    }
    EVERYTHING_HAPPENED = "Everything that happened" {
        what: "Lists all events under “Recent activity”: runs, imports, installs, and launches that failed.",
        why: "You see things in the order in which they happened.",
        when: "When you look for what came just before a problem.",
    }
    ONLY_RUNS = "Only the runs" {
        what: "Lists only the times the game ran under “Recent activity”. The table of the mods stays as it is.",
        why: "How the game ended each time stands in one row.",
        when: "When you want to know since when the game crashes.",
    }
    ONLY_IMPORTS = "Only the imports" {
        what: "Lists only the mods that were brought into the library, with the day.",
        why: "You find what you added last.",
        when: "When the game broke after you added something and you no longer know what.",
    }
    ONLY_INSTALLS = "Only the installs" {
        what: "Lists only what was put into the game to stay there.",
        why: "It shows changes that no run takes back.",
        when: "When you want to know what was changed in the game folder for good.",
    }
    RECENT = "Recent activity" {
        what: "What happened, the last first, day by day: runs of the game with how they ended, imports, and installs. The two hundred newest are kept in view, with the runs that only Steam noted.",
        why: "What was changed just before a problem is mostly its cause.",
        when: "When something worked yesterday and does not today.",
    }
    ONE_DAY = "One day" {
        what: "The day of all the lines below, down to the next heading.",
        why: "What belongs together in time stands together.",
        when: "When you remember the day on which it still worked.",
    }
    EVENT = "Something that happened" {
        what: "One run, import or install, with how it went, the profile or the mod, and how many files were copied. A red sign means that the game crashed, ended with an error or did not start. A green arrow is the run that goes on now.",
        why: "You can put what you changed beside how the game ran after it.",
        when: "When you look for the change that a problem began with.",
    }
    EVENT_AGE = "How long ago it was" {
        what: "The time since this began, from now. For a run it is the start that counts, not the end.",
        why: "Two runs of the same length are told apart by it.",
        when: "When you remember about what time it was. The exact time stands in this card.",
    }
    RUN_BROUGHT = "What the run brought" {
        what: "So many things of the checklist were done in this run. The manager finds them when it compares your saves from before and after it.",
        why: "It turns a time of play into what you got out of it.",
        when: "When you want to know in which evening you did a certain thing. A run without a new save has no figure.",
    }

    CRASH_PLACES = "Crashes by their place" {
        what: "Every crash of the game that Windows still remembers, put together by the place in the program where it happened, with the last crash first. Windows drops the old ones in time.",
        why: "Ten crashes at one place have one cause. Ten at different places point to something deeper.",
        when: "When the game crashes more than once and you want to know whether it is always the same.",
    }
    CRASH_PLACE = "A place where it crashed" {
        what: "The file in which the game crashed and, below it, the exact place and the kind of error. A red sign means that it happened here more than once, a yellow one only once.",
        why: "The file mostly names the mod to look at.",
        when: "Begin with a red one that is of these days.",
    }
    CRASH_DOT = "One crash" {
        what: "The dot stands at its day, and crashes of the same hours stand side by side. The thick line runs from the first to the last crash at this place.",
        why: "A line that ended long ago is a problem that you have solved.",
        when: "When you want to know whether a crash began on the day you added a mod.",
    }
    CRASH_COUNT = "How often, and when last" {
        what: "How many times the game crashed at this place, and how long ago the last of them was.",
        why: "It tells an old trouble from one of today.",
        when: "Look first at what is recent and happened often.",
    }
    CRASH_DAYS = "Days of the crashes" {
        what: "The days that the dots stand at, with today at the right. The first crash that is known stands near the left end.",
        why: "You can compare the dots with the days on which you changed something.",
        when: "Together with “Recent activity” below, which says what you did on a day.",
    }
    CRASH_FILES = "Files of the crash" {
        what: "What the last crash here that left anything wrote on the disk. A click opens the report, or shows the file in its folder when there is no report. A right click lists all of the files.",
        why: "The report holds what somebody who helps you asks for.",
        when: "When you want to look into the crash, or send it to the author of the mod.",
    }

    MODS_TABLE = "By mod" {
        what: "Each mod that took part in something, with what it did over all runs. A click on the head of a column sorts by it, a second click turns the order round. A click on a line opens the mod. Columns without a figure are left out.",
        why: "Mods that you never use, or that overwrite a lot, stand out.",
        when: "When you want to tidy your library or look for the mod behind a problem.",
    }
    COLUMN_MOD = "Mod" {
        what: "The name of the mod. A dim picture means that it is no longer in the library. A click here sorts by name, and a second one turns the order round.",
        why: "A mod whose name you know is found fastest this way.",
        when: "When you look for a certain mod in a long list.",
    }
    COLUMN_RUNS = "Runs" {
        what: "In how many runs of the game the mod took part. A click sorts by it, the most first, and a second one turns the order round.",
        why: "It shows what you really play with.",
        when: "When you want to throw out mods that you never use.",
    }
    COLUMN_COPIED = "Copied" {
        what: "How many files of the mod were put into the game, added up over all runs and installs. A click sorts by it, and a second one turns the order round.",
        why: "It shows which mods make the start slow.",
        when: "When starting the game takes longer than it used to.",
    }
    COLUMN_OVERWRITTEN = "Overwritten" {
        what: "How often a file of the mod took the place of one that was in the game folder already. A click sorts by it, and a second one turns the order round.",
        why: "Mods with a high figure change the game most deeply.",
        when: "When something of the game itself looks or acts wrong.",
    }
    COLUMN_HELD_BACK = "Held back" {
        what: "How many files of the mod were not copied, as they belong to the loader or to another program that is installed only once. A click sorts by it, and a second one turns the order round.",
        why: "Your loader is not replaced by the copy that a mod brings along.",
        when: "When a mod does nothing: it may need a program that has to be installed by itself.",
    }
    COLUMN_MISSING = "Missing" {
        what: "How many parts of the mod were not in the library when a run wanted to copy them. A click sorts by it.",
        why: "It names the mod that is damaged.",
        when: "Any figure here is worth a look. Import the mod again.",
    }
    COLUMN_IMPORTS = "Imports" {
        what: "How many imports of this mod are in the library. A click sorts by it, and a second one turns the order round.",
        why: "More than one means that the mod was brought in twice, for instance as an old and a new version.",
        when: "When you tidy the library, or an update of a mod does not seem to have come in.",
    }
    COLUMN_INSTALLS = "Installs" {
        what: "How often the mod was put into the game to stay there, and not only for a run. A click sorts by it.",
        why: "Such a mod acts in every profile until it is taken out.",
        when: "When a mod is in the game although it is off in your profile.",
    }
    COLUMN_SEEN = "Last seen" {
        what: "When the mod last took part in a run, was imported or was installed. The table begins with the newest. A click sorts by it, and a second one puts the oldest first.",
        why: "What you have not used for a year can mostly go.",
        when: "When you tidy up, or look for what was used last before a problem.",
    }
    MOD_ROW = "What a mod did" {
        what: "The figures of one mod, added up since the manager keeps a record of this game. A click opens the mod with its files and settings. One that is no longer in the library is dim and cannot be opened.",
        why: "You see whether a mod does anything at all, and how much of the game it touches.",
        when: "When you decide whether to keep it, or suspect it of a crash.",
    }

    RUN_CHART = "How long you played" {
        what: "A bar for each run of the game, the last one at the right. Its height is how long the run lasted, its colour how it ended. A green number over a bar is what you got done in that run, such as +3.",
        why: "A row of short red bars tells of trouble at a glance.",
        when: "When you changed your mods and want to see whether the game runs better since.",
    }
    RUN_BAR = "One run" {
        what: "One time that the game ran: how it ended, the profile, when it began, and what it brought on the checklist if a save tells that.",
        why: "The exact figures stand here, which the height of a bar only hints at.",
        when: "When one bar stands out, such as a red one or a very long one.",
    }
    USUAL_LENGTH = "How long a run usually is" {
        what: "“Usually” is the run in the middle when all are put in order by their length. One night in which the game was left running does not change it.",
        why: "It is a better measure than the average, which a single long run spoils.",
        when: "When you want to know how much time to plan for an evening.",
    }
    LEGEND_PLAYED = "Played" {
        what: "Bars of this colour are runs without a known error. For runs that only Steam noted, how they ended is not known.",
        why: "You can tell them from the runs that went wrong.",
        when: "When there is more than one colour in the chart.",
    }
    LEGEND_FAILED = "Ended badly" {
        what: "Bars of this colour are runs that ended with a crash or an error. The lower the bar, the sooner it happened.",
        why: "Several beside each other mean that something was changed for the worse before the first of them.",
        when: "Point at the first red bar for its day, and look up what you changed then.",
    }
    LEGEND_UNKNOWN = "Length not known" {
        what: "Bars of this colour are runs of which nobody wrote down when they ended. They are as low as a bar can be, whatever their true length.",
        why: "You do not take them for crashes at the start.",
        when: "For instance after the computer was turned off while the game was open.",
    }
    LEGEND_GAINED = "Done on the checklist" {
        what: "A green figure over a bar says how many things of the checklist were done in that time, as the saves before and after it tell.",
        why: "Hours alone do not say whether an evening brought you further.",
        when: "When you look for the evening on which you got a lot done. The hint of a bar names what it was.",
    }
    LEGEND_NOW = "Playing now" {
        what: "The bar of this colour is the run that goes on at this moment. It grows while you play.",
        why: "You see how long you have been playing without leaving the game for a clock.",
        when: "On a second screen, or when you want to stop in time.",
    }
    CHART_LENGTHS = "Lengths of the runs" {
        what: "How long a run is that reaches up to the line. A single run that is far longer than all others is cut off, with a gap in its bar and its length over it.",
        why: "You can read a bar without pointing at it.",
        when: "When you compare runs of different days.",
    }
    CHART_PAUSE = "Days without a run" {
        what: "Between the bars at the left and at the right of this mark the game was not started for several days. Bars of one day stand close together.",
        why: "Without it, two bars side by side look as if they were from one evening.",
        when: "When you want to know what changed while you did not play.",
    }
    CHART_DAYS = "Days of the runs" {
        what: "The day of the bar above and of those that follow, up to the next day that is named. Where there is no room, a name is left out.",
        why: "You find the run of a certain evening.",
        when: "When you look for the time before and after a change.",
    }
}
