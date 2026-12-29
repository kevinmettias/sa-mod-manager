//! What is said about the Overview page.

hints! {
    CHOOSE_GAME = "Choose a game" {
        what: "Every supported game that was found on this computer, by its cover. In the folder that is open now there is none that can be started, so the other pages have little to show. A click on a cover opens that game.",
        why: "Once a game is open, every page is about it: its mods, its saves and its map.",
        when: "The first time you start the manager, or after the folder of your game was moved.",
    }
    NO_GAME_HERE = "No supported game is here" {
        what: "This is the folder that was opened last, or that the manager was told to open. No program of a game that it knows lies in it, so nothing can be played from there.",
        why: "You can tell whether the game was moved or deleted, or whether the wrong folder was chosen.",
        when: "When you expected your game to open here. Choose it above, or its folder under Game in the bar at the top.",
    }

    STEP_PLAY = "Play" {
        what: "Starts the game with the mods of the open profile. Their files are put in place first and taken out again when the game has ended. If Steam opened this window, the start is handed back to Steam.",
        why: "One click takes you from here into the game, with exactly the mods you turned on.",
        when: "When this card says that all is ready. If it shows a warning, read that first.",
    }
    STEP_LOOK = "Look at it" {
        what: "Opens the Health page, where this problem stands with its reason and what helps against it. The click itself changes nothing.",
        why: "You find out what is wrong before it costs you a crash.",
        when: "Before you play, when this card shows a warning that you do not know yet.",
    }
    STEP_INSTALL = "Install what is missing" {
        what: "Copies the missing loader files from one of your mods into the folder of the game. You are asked first and see which files. What they replace is kept, and the Health page takes all of it out again.",
        why: "Mods that wait for these files start to work, and you need not copy anything by hand.",
        when: "When this card says that something is missing and you want to play with your mods.",
    }
    STEP_SMALL_WINDOW = "Small window" {
        what: "Turns this window into a small one that can stay above the game, with the map around you and what is left to do near you. Opening another page from there brings the whole window back.",
        why: "You see where to go next and need not leave the game for it.",
        when: "While you play in a window or with a second screen and look for things.",
        keys: "Ctrl+B",
    }
    STEP_CLEAN = "Clean up" {
        what: "Takes the files of every run that has ended out of the game's folder and puts back the files that they had replaced, after asking you. A run whose game is still open is left alone.",
        why: "The next profile starts from a clean folder, and no mod of the last run gets mixed into it.",
        when: "After a crash, a power cut or a game that was closed by force.",
    }
    STEP_RUNS = "Look at the runs" {
        what: "Opens the Play page, which lists each run that left files behind and tells what is known of it. There you can clean them one by one.",
        why: "You see which run is meant before anything is taken out.",
        when: "When you do not know where the files come from, or do not want to clean all runs at once.",
    }
    STEP_CHOOSE_GAME = "Choose a game" {
        what: "Opens the Games page with every supported game that was found on this computer. A click on a cover there opens that game.",
        why: "You get back to a game that can be played, without typing its folder.",
        when: "When the game was moved, or when this folder is not the one you meant.",
    }
    OPEN_MAP = "Open the map" {
        what: "Opens the Map page with every place that counts, marked as done or missing from your save. It has a search, filters and routes.",
        why: "There is room to plan where you go, and each mark tells what it stands for.",
        when: "When you look for one certain thing, or want to plan a tour while the game runs.",
    }
    IMPORT_MOD = "Import a mod" {
        what: "Opens the Import page, where you choose a downloaded package or drop it on the window. It is read first, and you see where its files go before anything is changed.",
        why: "What was imported once is in the library and can be turned on in any profile.",
        when: "When you have downloaded a mod, as an archive or as a folder.",
    }
    STEP_MODS = "Choose mods" {
        what: "Opens the Library, which lists every mod that you imported for this game. The mods of the open profile stand beside it, each with a switch that turns it on.",
        why: "A mod only takes part in the game once it is on in the profile.",
        when: "When this card says that no mod is on and you want to play with some.",
    }
    STEP_OPTIONS = "Launch options" {
        what: "Opens the Play page: how the mods get into the game, which saves it uses, a check before the start, and single files that you want to leave out.",
        why: "You can settle how the game starts without touching the mods themselves.",
        when: "Before the first start of a new profile, or when the game does not start as it should.",
    }

    IS_BROKEN = "Something needs a look" {
        what: "The last check found an error, and the first one is named below this line. As it is, the game or a mod that is on will probably not work. The Health page lists all that was found.",
        why: "You learn of it here and not in the middle of a game.",
        when: "Look at it before you press Play. You can still play if you know what it is about.",
    }
    LACKS_SOMETHING = "Something is missing" {
        what: "The game can be started, but the last check named a file that is missing for one of your mods. The mod brings that file, so it can be put into the game's folder from here.",
        why: "It tells why a mod would do nothing, before you search for the reason in the game.",
        when: "Before you play with a mod that you added lately.",
    }
    IS_RUNNING = "The game is running" {
        what: "The manager sees that the game is open, however it was started. The map and the checklist take in each new save by themselves. Until the game has ended, no second start is offered here.",
        why: "You can leave this window open beside the game and look up what you need.",
        when: "While you play, on a second screen or with the small window.",
    }
    IS_UNCLEAN = "The last run is not cleaned up" {
        what: "A game has ended, and files of its mods still lie in the game's folder. Usually they go by themselves. After a crash, a power cut or a forced end they can stay, and then they are in the way of the next start.",
        why: "Left alone, the mods of two profiles would get mixed up.",
        when: "Take care of it first, before you play again or change your mods.",
    }
    IS_NOT_FOUND = "The game was not found" {
        what: "The folder below holds no program of a game that the manager knows. The game was moved or deleted, or another folder was opened by mistake.",
        why: "It explains why nothing can be started from here.",
        when: "Compare the folder with the place where your game really is, and choose the right one.",
    }
    IS_READY = "Ready to play" {
        what: "Nothing that the last check found stands in the way. The line below says how many mods are on, when you played last, and for how long or how that run ended.",
        why: "You know at one glance what Play is going to start.",
        when: "When you sit down to play: look whether this is the profile you mean.",
    }
    OPEN_GAME = "The game that is open" {
        what: "The name of the game as it is drawn on its own pictures. Everything on this page, and on the pages at the side, is about this game.",
        why: "You see at once which of your games you are working on.",
        when: "When you have several games and have just switched. Game in the bar at the top opens another one.",
    }

    PLAY_FIGURES = "How much you played" {
        what: "The last 14 days as bars, and your hours below them. The manager and Steam both write down when the game ran, and both records are used. A click opens the Telemetry page with the single runs.",
        why: "You have your own time in view without looking it up at Steam.",
        when: "When you wonder how much you have played lately, or how regularly.",
    }
    PLAYED_DAY = "One of the last 14 days" {
        what: "Each bar is one day, with today at the right end. The taller a bar is, the longer you played on that day. A thin grey line is a day on which you did not play. A click opens the Telemetry page.",
        why: "You see on which days you played, and whether it was a short visit or a long evening.",
        when: "When you look for the evening of a certain save, or compare this week with the last one.",
    }
    PLAYED_LATELY = "In the last 14 days" {
        what: "The time you played on the days of the bars above, added up. A run whose length nobody wrote down counts as no time here.",
        why: "It shows how much you play at present, whatever the sum of all years says.",
        when: "When you want to know whether the game has taken more of your week than you thought.",
    }
    PLAYED_IN_ALL = "In all" {
        what: "The length of every run that the manager or Steam has on record, added up. Steam itself can show more hours, because single runs are only known as far back as these records go.",
        why: "It puts your progress into proportion: so much time for so much of the game.",
        when: "When you want to know how much of your time the game has had.",
    }
    TIMES_PLAYED = "Times played" {
        what: "How many runs of this game the manager and Steam have on record, the short and the failed ones included. It stands here as long as nobody can say how much time is left to 100%.",
        why: "Many short runs tell something else than a few long evenings.",
        when: "When you have just begun with a game. The time to 100% takes this place once enough of your saves are known.",
    }

    YOUR_PROGRESS = "Your progress" {
        what: "How far one save is: all of it in the ring, then what you can play next and which kinds of things are nearly done. It is your newest save, unless you chose another one on the Completion page or the Map page.",
        why: "You see what is worth doing next without going through the whole checklist.",
        when: "When you sit down to play, and again after you have saved.",
    }
    NO_SAVE_YET = "No save to read yet" {
        what: "Your progress is read from the saves of the game, and none was found so far. Nothing has to be set up for it.",
        why: "You know that nothing is broken, and that this card only waits for your first save.",
        when: "Look here again after you have saved in the game for the first time.",
    }
    UNREAD_CHECKLIST = "The checklist could not be read" {
        what: "Something went wrong while a save, or the list of what there is to do, was read. Reading only looks at the save, so nothing in it was changed.",
        why: "The other cards of this page still work, and the reason is one click away.",
        when: "It can happen after an update of the game or the manager, or when a save is damaged.",
    }
    SEE_WHY = "See why" {
        what: "Opens the Completion page, which shows the whole message and offers what can be done, such as reading another save.",
        why: "The message names what went wrong, so you need not guess.",
        when: "When this card stays without progress although you have saved before.",
    }
    SHOWN_SAVE = "The save that is shown" {
        what: "The save that the figures on this card are read from, by the name the game gives it, and how long ago it was written. Another one is chosen under Save at the top of the Completion page.",
        why: "Progress that looks wrong often belongs to another save than the one you think of.",
        when: "When you have several playthroughs, or when a figure here is lower than you expect.",
    }
    CAN_PLAY = "You can play next" {
        what: "The missions that are open at this point of the story, at most four of them by name. Each one leads to its place on the map, or to its list where the map has no mark for it.",
        why: "You need not drive around to find out who has work for you.",
        when: "When you want to go on with the story and do not know where.",
    }
    MISSION_ON_MAP = "A mission you can play now" {
        what: "This mission is open at your point of the story. A click opens the Map page at the place where it begins. While the pointer rests on it, the small map of this page points it out as well.",
        why: "You know where to go before the game has finished loading.",
        when: "When you have decided to play this one next.",
    }
    MISSION_IN_LIST = "A mission without a mark on the map" {
        what: "This mission is open at your point of the story, but the map does not know where it begins. A click opens the Completion page with what is left of its kind.",
        why: "The list shows what else belongs to it, and what is known about it there.",
        when: "When you want to know more about it than its name.",
    }
    OTHER_MISSIONS = "More missions" {
        what: "So many other missions are open as well. A click opens the Completion page with everything that can be done now, sorted by the parts of the story.",
        why: "The card stays short, and still nothing is kept from you.",
        when: "When none of the missions beside it is the one you want to play.",
    }
    GOALS = "Your goals" {
        what: "The kinds of things that you marked as a goal on the Completion page and have not finished yet. They stand before all others, also when nothing of them is done so far.",
        why: "What you decided to complete is in sight each time you open the manager.",
        when: "When you sit down to play and want to get on with what you set out to do.",
    }
    NEAREST_TO_DONE = "Nearest to done" {
        what: "Kinds of things that you have begun, with the one that is closest to complete at the top. What counts is the share that is done. Kinds that wait for the story, or that it takes back again, are left out.",
        why: "The ones at the top often take just one more evening.",
        when: "When you want to get something finished and do not mind what it is.",
    }
    NOT_BEGUN = "Not begun yet" {
        what: "Kinds of things of which this save has nothing yet, in the order of the checklist. They only stand here when the card has room for them.",
        why: "You come across parts of the game that you may have passed by.",
        when: "When you are tired of what you have been doing and look for something new.",
    }
    CATEGORY_LEFT = "One kind of thing" {
        what: "The bar and the figures tell how many of these are done in the save that is shown. A click opens the Completion page with this kind alone and lists what is left of it.",
        why: "You go straight from the figure to the things that are missing.",
        when: "When a bar is nearly full and you want to know what is still open.",
    }
    LAST_SESSIONS = "Your last sessions" {
        what: "The last times that you played, the latest first, with what each of them brought. The manager puts your saves to the times at which the game ran. The Completion page has all of them.",
        why: "You pick up the thread where you left it.",
        when: "When you come back after some days and do not remember what you did last.",
    }
    OPEN_CHECKLIST = "Open the checklist" {
        what: "Opens the Completion page with everything there is to do in the game, marked as done or missing from this save, with a search and filters.",
        why: "This card names only the first few things, and that page has all of them.",
        when: "When you look for something certain, or want to mark a thing as done yourself.",
    }

    NEEDS_YOU = "What needs you" {
        what: "What the last check, your runs and your imports left for you to look at. A red sign is an error, an amber one a warning, and any other is only good to know. When there is nothing to tell, this card is not shown.",
        why: "Problems come to you, and you need not go through every page to find them.",
        when: "Before you play, and after you added or updated mods.",
    }
    MORE_NOTICES = "More notices" {
        what: "So many other notices are not listed yet. A click shows them here as well, below the ones above.",
        why: "The page keeps its room until you want to read everything.",
        when: "When you want to put everything in order in one go.",
    }
    NOTICE_ERROR = "An error" {
        what: "Something will probably not work until this is mended. A click opens it on the Health page, with its reason and, where one is known, the way to mend it.",
        why: "An error that is mended now does not spoil your evening later.",
        when: "First of all, before you start the game.",
    }
    NOTICE_WARNING = "A warning" {
        what: "The game can be played, but something went wrong or waits for a decision of yours. A click opens the page where it is dealt with.",
        why: "Each line leads to the right page, so you need not know which one that is.",
        when: "When a mod does not do what it should, or when you have a minute before you play.",
    }
    NOTICE_HINT = "Good to know" {
        what: "Nothing is wrong. Mods need something in the game's folder that is not there yet, and so far no mod is on. A click opens the Health page, which names each of these things.",
        why: "With them in place, your first mod works at the first try.",
        when: "Before you turn on the first mod. As long as you play without mods you can leave it as it is.",
    }
    MODS_CARD = "Your mods" {
        what: "How many mods of the open profile are turned on, out of all that are in its list. The line below names the profile and says how many mods the library holds for this game.",
        why: "A figure you did not expect is the quickest sign that another profile is open than you thought.",
        when: "Before you play, and when something is missing in the game.",
    }
    ORDER_MODS = "Order the mods" {
        what: "Opens the Content page with the mods of the profile beside it. There you drag them into their order and turn them on or off. Of two mods with the same file, the one further down wins.",
        why: "The order decides what you see in the game when two mods change the same thing.",
        when: "After you added a mod, or when one mod hides what another one does.",
    }
    GAME_CARD = "The game" {
        what: "The install that is open. Below its name stand the version and the episodes that were found, or its folder where there is nothing else to tell.",
        why: "With the same game on the computer twice, you see which of the two you are changing.",
        when: "When a mod asks for a certain version of the game, or before you change a lot.",
    }
    ABOUT_GAME = "All about the game" {
        what: "Opens the Games page: the folder of this game, the versions in it, where its mods go, what they need, and how Steam starts it.",
        why: "Everything that is fixed about the game stands in one place.",
        when: "When a guide asks for a folder of the game, or when you want Steam to ask for a profile.",
    }
}
