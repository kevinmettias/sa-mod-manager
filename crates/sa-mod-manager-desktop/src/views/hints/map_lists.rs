//! What is said about the lists beside the map: search, filters, categories, pins, stops of a route.

hints! {
    NO_MARKERS = "No markers" {
        what: "This save gives the map nothing to mark. The lines below say why.",
        why: "You know that it is no fault of yours, and where else to look.",
        when: "When the map of a game or a save opens without a single mark.",
    }

    // Search and filters.
    SEARCH = "Search the map" {
        what: "Leaves only what has your words in its name, its category, its district, the person who gives it, your own note, or what is said of it: where it is, what it needs and what it brings. If no hit is in view, the map moves to them. Enter brings all of them into view.",
        why: "It is the quickest way to one thing among hundreds.",
        when: "When you know what something is called, or who it is from.",
        keys: "Ctrl+F",
    }
    CLEAR_SEARCH = "Clear the search" {
        what: "Empties the search field, so that nothing is left out because of its words. The other filters stay as they are.",
        why: "One click brings the whole list back.",
        when: "When you have found what you looked for.",
    }
    MISSING_ONLY = "Missing" {
        what: "Switched on, the map and the lists leave out what is done. What the save has no word on goes too, unless something of its kind is known to be left.",
        why: "Only what you still have to do stays in sight.",
        when: "When you want to finish the game and the green marks are in the way.",
    }
    CAN_DO_NOW = "Can do now" {
        what: "Switched on, the map and the lists keep only what is left and can be done at this point of the story. A mark with a ring around it is one that you can lose: its time ends.",
        why: "You drive to nothing that is still closed or already missed.",
        when: "When you have an evening to play and want to know what is open to you.",
    }
    REGION = "City or region" {
        what: "Keeps only what lies in one part of the world, moves the map there and draws its boundary. The list that opens shows how much is done in each part.",
        why: "You finish one part before you go to the next, and drive less.",
        when: "When you are in a town and want to leave nothing behind.",
    }
    PERSON = "Who gives it" {
        what: "Keeps only what one person in the game gives you, and moves the map there. The list that opens shows how much is done for each of them.",
        why: "You can follow the story of one person from its begin to its end.",
        when: "When you want to know what somebody still has for you.",
    }
    CHARACTER = "Who you play as" {
        what: "Leaves out what only somebody else can do. What anybody can do stays.",
        why: "Everything you still see is something you can do without changing the character.",
        when: "When a game lets you play several people and you want to stay with one.",
    }
    ANY_NAME = "No choice" {
        what: "Takes the choice in this box back, so that nothing is left out because of it.",
        why: "It is one click, and the other filters stay as they are.",
        when: "When you want to see everything again.",
    }
    ONE_NAME = "One of the names" {
        what: "A click keeps only what belongs to this name. The figures at the right say how much of it is done, and a tick that all of it is.",
        why: "You see before you choose where something is left.",
        when: "When you look for the name with the most to do, or the one that is nearly finished.",
    }
    UNPLACED_PEOPLE = "Not on the map" {
        what: "The people you play whose place the save does not tell. No route can start from them, and no distance is counted from them.",
        why: "It explains why one of them has no sign on the map.",
        when: "When you look for somebody you play as and cannot find the sign.",
    }

    // A route.
    PLAN_ROUTE = "Plan a route" {
        what: "Draws a way through every mark that is shown, missing and can be done now, and lists its stops. What needs more money or training than you have stays out, unless nothing else is left.",
        why: "You need not think about what comes next, and drive no way twice.",
        when: "When you want to do many things on one trip, after you hid the categories that should stay out of it.",
    }
    CANCEL_ROUTE = "Cancel route" {
        what: "The map waits for a click that says where the route starts. This stops it, and no route is planned. `Esc` does the same.",
        why: "A click on the map picks marks again.",
        when: "When you clicked \u{201c}Plan a route\u{201d} by mistake.",
    }
    PLANNING = "The route is being planned" {
        what: "The shortest way through all of these places is looked for. With hundreds of them that takes a moment, and the map can be used meanwhile.",
        why: "A good order saves you many kilometres.",
        when: "Just go on. The way appears by itself, and the map goes to its first stop.",
    }
    ROUTE_FROM = "Start with this one" {
        what: "Plans the route from the place where this person of the save is.",
        why: "The way begins where you will really stand.",
        when: "When the save has more than one person to play and you know who will drive.",
    }
    REMOVE_ROUTE = "Remove route" {
        what: "Takes the route off the map and forgets its stops, and also which of them you left out. Nothing in the save changes, and you can plan a new one at any time.",
        why: "The map is free again for looking around.",
        when: "When you are done with the trip, or want to plan it anew.",
    }
    RIDE_ALONG = "Show me the way" {
        what: "Goes along the route from stop to stop, as if you drove it, and stays a moment at each. In a game with a 3D view the camera is behind you there. Nothing happens in the game, and afterwards the map is as it was.",
        why: "You know the turns and what the stops look like before you set out.",
        when: "Before a trip through streets you do not know.",
        keys: "R",
    }
    HOLD_RIDE = "Hold and go on" {
        what: "Stands still on the way, so that you can look around, and goes on with the next click.",
        why: "A turn or a hidden door can be looked at in peace.",
        when: "When something beside the way catches your eye.",
        keys: "Space",
    }
    HURRY_RIDE = "Faster" {
        what: "Goes along the way more than twice as fast, and stays at the stops for a shorter time. The same click again takes it back.",
        why: "A long route is through in a minute or two.",
        when: "When you only want to see where the way leads.",
    }
    END_RIDE = "Back to the map" {
        what: "Ends the look along the way. The map shows again what it did before, and the route stays planned. Moving the map ends it as well, and then it stays where you moved it.",
        why: "You have seen enough and want to plan or play.",
        when: "At any moment. At the last stop it happens by itself.",
        keys: "Esc",
    }
    HOW_TRAVELLED = "How the route is travelled" {
        what: "Opens and closes the lines with the length of the whole way, the choice between land and air, and the order of the stops.",
        why: "Closed, they leave the small map free for the way itself.",
        when: "When you change from a car to a plane, or want another order.",
    }
    WAY_LEFT = "The way that is left" {
        what: "The length of all that is still ahead on the route, from stop to stop, and about how long it takes to travel. The time for what you do at the stops is not in it.",
        why: "You can judge whether the whole trip fits into your evening.",
        when: "Before you set out, or when you compare two ways to travel.",
    }
    ROUTE_TIME = "So much time to play" {
        what: "Leads the route only through as many places around you as you get done in this time, and keeps the others for later. It goes by how fast you were lately, the way from stop to stop included.",
        why: "A way through hundreds of places is work for weeks. This one you finish today.",
        when: "When you sit down to play and know about how long you have.",
    }
    ROUTE_ALL = "All" {
        what: "Leads the route through every place that is left, however long that takes. The figure says how many there are.",
        why: "You see the whole of what is still ahead, in the order with the least travel.",
        when: "When time does not matter, or to see how much is left at all.",
    }
    ROUTE_GOES_ON = "Go on for as long again" {
        what: "Everything on this route is done. This plans the next stretch from here, through the nearest of the places that were kept for later.",
        why: "You go on where you are, and need not plan anew.",
        when: "When you still have time after the last stop.",
    }
    BY_LAND = "By land" {
        what: "Leads the route along the roads of the map, as with a car or a bike.",
        why: "What you see is the way you will really drive.",
        when: "For every trip on wheels.",
    }
    BY_AIR = "By air" {
        what: "Leads the route in straight lines from stop to stop, as with a plane or a helicopter.",
        why: "In the air no road is of interest, and another order of stops can be shorter.",
        when: "When you have something that flies.",
    }
    FASTEST = "Fastest" {
        what: "Looks for the way that takes the least time. It prefers highways, even when they are a detour.",
        why: "Fast roads often win over short ones.",
        when: "On most trips.",
    }
    SHORTEST = "Shortest" {
        what: "Looks for the way with the least distance. It goes through towns on small roads.",
        why: "You stay close to everything that lies between the stops.",
        when: "With a slow vehicle, or when you like the small roads.",
    }
    MIXED_ORDER = "Mixed" {
        what: "Puts the stops in the order with the least travel. What lies next to each other is done together, whatever it is. The figure is the time or the length of all of it.",
        why: "It is the quickest way to get many things done.",
        when: "When you do not mind to change from one kind of thing to another.",
    }
    KIND_BY_KIND = "One kind at a time" {
        what: "Puts all stops of one category first, then all of the next. The figure is the time or the length of all of it.",
        why: "You stay with one activity and get into it, at the price of more travel.",
        when: "When you need a certain vehicle or outfit for one kind of thing.",
    }
    NEXT_STOP = "The next stop" {
        what: "Where the route leads you now. The way there is drawn thicker than the rest. Once the save says that it is done, the route goes on with the next one by itself.",
        why: "You look at one goal and not at fifty.",
        when: "When you are on your way and need the name again.",
    }
    MORE_AT_STOP = "More at this stop" {
        what: "So many other things are left at the same place as the named one.",
        why: "You do not leave before all of it is done.",
        when: "When you arrive.",
    }
    STOP_DISTRICT = "Where the next stop is" {
        what: "The district in which the next stop lies.",
        why: "It is quicker to find on the game's own map than a mark.",
        when: "When you set your own waypoint in the game.",
    }
    WAY_TO_NEXT = "The way to the next stop" {
        what: "How far it is to the next stop, and about how long that takes with the way of travel that is chosen.",
        why: "You see whether it is around the corner or at the other end of the world.",
        when: "Before you go on, or when you think about leaving the stop out.",
    }
    STOP_BEFORE = "The stop before" {
        what: "Goes back to the stop before this one that is not done yet, and shows the way to it.",
        why: "A stop you passed is not lost.",
        when: "When you went on too early, or want to look at the way once more.",
        keys: "P",
    }
    STOP_AFTER = "The stop after" {
        what: "Goes on with the stop after this one that is not done yet, and shows the way to it. The one you pass stays on the route.",
        why: "You can look ahead, or do things in another order.",
        when: "When you do not want this stop now, but later.",
        keys: "N",
    }
    SHOW_STOP = "Show this stop" {
        what: "Moves the map so that the way to the next stop is in view, and opens the card of what is to be done there. The text on the button says which stop of how many it is.",
        why: "It brings you back to the route after you looked around.",
        when: "When you have moved the map and lost the way.",
    }
    SKIP = "Leave this stop out" {
        what: "Takes the stop off this route, and the way is planned without it. The item itself stays missing, and a new route has it again.",
        why: "One stop that you do not like does not spoil the whole trip.",
        when: "When a stop is too hard, too far or of no interest today.",
    }
    ROUTE_DONE = "The route is finished" {
        what: "Nothing that this route leads to can still be done in the save: it is done, or the story has closed it.",
        why: "You can take the route away and plan the next one.",
        when: "When the bar shows this and no next stop.",
    }
    ROUTE_CLOSED = "The rest is closed" {
        what: "What is left of the route lies in areas where the police hunts you at this point of the story, so it does not lead there.",
        why: "It keeps you out of a chase that you did not ask for.",
        when: "When the bar shows this and you want to go there all the same: the list of stops has a switch for it.",
    }

    // The list of stops.
    STOPS_COUNT = "The stops of the route" {
        what: "How many stops the route has, and how many of them are not done yet. A stop is one place, with everything that is left there.",
        why: "You see how far you have come.",
        when: "When you wonder how long the trip still is.",
    }
    CLOSED_OFF = "Closed off" {
        what: "So many stops lie where the police hunts you at this point of the story, and are left out. Switched on, the route goes there all the same.",
        why: "You decide yourself whether the risk is worth it.",
        when: "When something you really want lies in a closed area.",
    }
    INTO_CLOSED = "Into closed areas" {
        what: "The route may lead to places where the police hunts you at this point of the story. Switched off, those stops are left out.",
        why: "Without them you get through the trip in peace.",
        when: "When you get chased too often.",
    }
    ROUTE_STOP = "A stop of the route" {
        what: "A place on the route that this map does not have. A click goes on with it all the same.",
        why: "It keeps its number, so that nothing of your plan is lost.",
        when: "When you change to the map that the stop is on.",
    }

    // Which list is shown.
    LIST_STOPS = "Stops" {
        what: "Lists where the planned route leads, one stop after the other. The number counts all its stops, also those that are done.",
        why: "You can go on with any stop you like, or leave one out.",
        when: "While you follow a route.",
    }
    LIST_CATEGORIES = "Categories" {
        what: "Lists the kinds of things to do, each with how much of it is done. The number counts the kinds. With two numbers, the first says how many of them are drawn on the map.",
        why: "It is the overview: where you are behind, and what the map shows.",
        when: "When you start, or want less or more on the map.",
    }
    LIST_MARKERS = "Markers" {
        what: "Lists every single thing that the filters let through, with who gives it and where it is. The number counts them. Some have no place on the map and stand only here.",
        why: "You can go through what is left one by one.",
        when: "When you look for one certain thing, or for the nearest one.",
    }
    LIST_PINS = "Pins" {
        what: "Lists the places that you marked yourself. They are kept for this game, whatever save is open.",
        why: "Your own places are one click away.",
        when: "When you want to go back to something you marked.",
    }
    LIST_HIDDEN = "Hidden" {
        what: "Lists the single marks that you made faded or invisible. That is kept for this game, whatever save is open.",
        why: "Nothing that you hide is lost: from here it comes back.",
        when: "When you miss something on the map.",
    }

    // Categories.
    SHOW_EVERY_KIND = "Show every category" {
        what: "Draws the marks of all categories on the map again. Single marks that you hid stay hidden.",
        why: "One click takes back every category you ever switched off.",
        when: "When the map looks empty, or you want to see all of it.",
    }
    HIDE_EVERY_KIND = "Hide every category" {
        what: "Takes the marks of all categories off the map. The list stays, and a click on a category brings its marks back.",
        why: "From an empty map you switch on only what you want.",
        when: "When you care about two or three kinds of things and not about twenty.",
    }
    GOALS_ALONE = "Show only your goals" {
        what: "Draws only the categories that you gave a star, and hides all others. Another click shows every category again.",
        why: "The map shows what you decided to finish, and nothing else.",
        when: "When you have set yourself goals and want to work on them.",
    }
    GOALS_END = "The end of your goals" {
        what: "Above this line are the categories that you gave a star and have not finished yet. Below it are all the others, in their usual order.",
        why: "What you want to finish stays at the top.",
        when: "When you wonder why a category is not where it was.",
    }
    IDLE_KINDS = "Nothing with these filters" {
        what: "The categories of which the search and the filters let nothing through. A click unfolds them and another one folds them again.",
        why: "They are out of your way, and still not gone.",
        when: "When you miss a category in the list above.",
    }
    CATEGORY = "A category" {
        what: "One kind of thing to do. A click on the line hides its marks on the map or shows them again. The bar and the figures say how much of it is done, and a lock that all the rest has to wait.",
        why: "You see where you are behind, and keep on the map only what you are after.",
        when: "When the map is too full, or you want to finish one kind of thing.",
    }
    ONLY = "Only" {
        what: "Shows this category alone and hides all the others. A click on another category adds it, and the eye above the list brings all of them back.",
        why: "It is one click in place of twenty.",
        when: "When you want to collect everything of one kind.",
    }

    // Markers.
    MARKER_COUNT = "How many are listed" {
        what: "How many things the search and the filters let through, with the word for what is counted.",
        why: "You see whether a filter leaves you with five things or five hundred.",
        when: "After you changed a filter.",
    }
    NEAREST_FIRST = "Nearest first" {
        what: "Switched on, the list begins with what is closest to you, in a straight line. Switched off, it keeps its usual order.",
        why: "What you can do on the way stands at the top.",
        when: "When you play and ask yourself what is close by.",
    }
    NOTHING_FITS = "Nothing to list" {
        what: "The search and the filters together let no marker through. It does not mean that everything is done.",
        why: "It tells an empty list from a finished game.",
        when: "When this stands in place of the list: clear the search, or switch a filter off.",
    }
    SHOW_EVERY_MARKER = "Show every marker" {
        what: "Clears the search, switches every filter off and shows all categories again. Single marks that you hid stay hidden.",
        why: "It takes everything back at once, without looking for what leaves things out.",
        when: "When the list is empty and you do not know why.",
    }

    // What is next.
    NEXT_UP = "Next up" {
        what: "What you can do now, the nearest first. Of each kind only the nearest is listed where there are enough kinds. Your goals come first, and last what the game does not count for 100%.",
        why: "You get a good answer without planning anything.",
        when: "When you have just loaded a save and wonder where to begin.",
    }
    NEXT_LINE = "Next" {
        what: "The nearest thing that you can do now, in one line because the window is low. A click shows it on the map and opens its card.",
        why: "It takes no room and still tells you where to go.",
        when: "When you have no plan and want one quickly.",
    }
    ALL_NOW = "All that can be done now" {
        what: "Changes to the list Markers, with the nearest first and the filter Can do now switched on. The number says how many that are.",
        why: "You can choose among all of them and not only among the first few.",
        when: "When nothing in the short list is to your liking.",
    }
    NEXT_FROM = "Where it is counted from" {
        what: "The place from which these distances are measured, in a straight line and not along the roads.",
        why: "You know what near means here.",
        when: "When something near turns out to be a long drive.",
    }
    NEXT_PART = "A part of the list" {
        what: "What follows below this line belongs together. Your goals stand first, then what needs money or training, and last what the game does not count for 100%.",
        why: "You see why something near stands further down.",
        when: "When you wonder about the order of the list.",
    }

    // The user's own pins.
    PINS_UNREAD = "Your pins could not be read" {
        what: "The file with your pins and notes is damaged. The program leaves it as it is and never writes over it, so new pins, notes and hidden marks cannot be kept either.",
        why: "What is still in the file can be saved by hand.",
        when: "Before you set new pins: repair the file or move it away.",
    }
    NO_PIN = "No pin yet" {
        what: "Here your own places will be listed. You set one with a right-click on the map.",
        why: "A pin marks what the game does not mark, such as a good hiding place or a car that you like.",
        when: "When you find a place that you want to see again.",
    }
    PIN_ROW = "One of your pins" {
        what: "A place that you marked yourself. A click moves the map to it and opens its card, where you can change its name and its note.",
        why: "You are back at the place without looking for it.",
        when: "When you want to go there again, or change what you wrote.",
    }
    PIN_CARD = "Your pin" {
        what: "A place that you marked yourself. What you change on this card is kept by itself after a moment, for this game and all its saves. No save is changed.",
        why: "It is your own mark on a map that otherwise shows only what the game knows.",
        when: "When you want to name the place, write something down or plan a way to it.",
    }
    PIN_PLACE = "Where the pin is" {
        what: "The district of the pin, where it is known, and its place in the two numbers of the game.",
        why: "You can compare it with other maps, or tell somebody.",
        when: "When you want to find the same spot in the game.",
    }
    PIN_NAME = "The name of the pin" {
        what: "What the pin is called in the list and under the pointer on the map.",
        why: "With a name you know after weeks why you set it.",
        when: "Right after you set the pin.",
    }
    PIN_NOTE = "The note of the pin" {
        what: "Anything you want to remember about the place, on as many lines as you need. The pointer on the pin shows it too.",
        why: "The map remembers for you.",
        when: "When a name is too short for what you want to say.",
    }
    PIN_DONE = "Done" {
        what: "Ticks your pin off, and draws it paler. This counts for nothing else: neither the save nor the checklist knows about it.",
        why: "You see which of your own places are dealt with, without deleting them.",
        when: "When you did what you marked the place for.",
    }
    SEE_PLACE = "See the place in 3D" {
        what: "Goes close to where this is in the world of the game and around it once. What stands in front of it is cut open. Drag to stop it and look around by yourself, and press T for the map again.",
        why: "You recognise the spot in the game: the roof, the wall or the bridge it is at.",
        when: "When you stand near something and cannot find it.",
    }
    ROUTE_HERE = "Start a route here" {
        what: "Plans a route that begins at this place and leads through every mark that is shown, missing and can be done now. A route that you already have is replaced.",
        why: "The way fits to where you will be, and not to where you saved.",
        when: "When you know that you will start from here.",
    }
    REMOVE_PIN = "Take this pin away" {
        what: "Deletes the pin with its name and its note, at once and without asking. It cannot be brought back.",
        why: "The map keeps only the pins that still mean something.",
        when: "When you no longer need the place.",
    }

    // The menus of a right-click.
    HIDING_MENU = "How this one is drawn" {
        what: "What you choose below changes how this mark is drawn on the map. Where several things share a place, it changes all of them. The save stays as it is.",
        why: "You need not hide a whole category because of one mark.",
        when: "When a single mark is in your way.",
    }
    SET_PIN = "Set a pin here" {
        what: "Puts a mark of your own on the place you clicked, and opens its card for a name and a note. Pins are kept for this game, whatever save is open.",
        why: "You find the place again, whatever it was.",
        when: "When you know something about a place that the map does not show.",
    }
    COPY_PLACE = "Copy the place" {
        what: "Puts the position of the place you clicked on the clipboard, in the two numbers of the game.",
        why: "Tools, scripts and other people can use it as it is.",
        when: "When you want to give a place to a tool, or ask somebody about it.",
    }

    // What is hidden.
    NOTHING_HIDDEN = "Nothing is hidden" {
        what: "No single mark is faded or invisible. You hide one with a right-click on it, or on its card.",
        why: "If something is missing on the map, a filter or a category is the reason.",
        when: "When you look here for a mark that you cannot find.",
    }
    HIDDEN_COUNT = "How many are hidden" {
        what: "How many single marks of this map you made faded or invisible.",
        why: "Routes leave them out, so the number also says how much no route leads to.",
        when: "When a route seems to forget something.",
    }
    SHOW_ALL_HIDDEN = "Show all" {
        what: "Draws every mark of this list like the others again, and empties the list. It asks nothing, and does not remember which ones were hidden.",
        why: "It is the quickest way back to a whole map.",
        when: "When you want to start again with everything in sight.",
    }
    ALL_INVISIBLE = "All invisible" {
        what: "Takes every mark of this list off the map. They stay in this list.",
        why: "The map gets as empty as it can be.",
        when: "When the faded marks still distract you.",
    }
    ALL_FADED = "All faded" {
        what: "Draws every mark of this list so pale that you can see through it. They can be clicked again.",
        why: "You see where they are, without being distracted by them.",
        when: "When you want to look at the hidden marks for a moment.",
    }
    HIDDEN_ROW = "A hidden mark" {
        what: "One thing that you made faded or invisible. A click shows where it is and opens its card.",
        why: "You can look at it again before you decide.",
        when: "When you do not remember why you hid it.",
    }
    MAKE_FADED = "Leave it faded instead" {
        what: "This mark is invisible. A click draws it again, so pale that you can see through it.",
        why: "It is back without standing out.",
        when: "When you want to see where it is, and still not be drawn to it.",
    }
    MAKE_INVISIBLE = "Make it invisible" {
        what: "This mark is faded. A click takes it off the map altogether, and it stays in this list.",
        why: "Even a pale mark can be in the way.",
        when: "When you are sure that you do not need it for now.",
    }
    SHOW_AGAIN = "Show it again" {
        what: "Draws the mark like the others again, and takes it out of this list.",
        why: "Routes lead to it again too.",
        when: "When you want to do it after all.",
    }
}
