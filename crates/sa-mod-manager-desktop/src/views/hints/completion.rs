//! What is said about the Completion page: the figures at the side, the filters and the lists.

hints! {
    // The line with the search.
    SEARCH = "Search items, categories and districts" {
        what: "Lists only what has your words in its name, its category, its district, the name of who gives it or what is said of it: where it is, what it needs and what it brings. Capital letters make no difference, and the filter below still holds. Escape empties the field.",
        why: "One word is enough to find a single thing among hundreds, and to see whether it is done.",
        when: "When you know what a thing is called but not where it stands in the list, or want all that has to do with one thing, such as a car or a reward.",
        keys: "Ctrl+F",
    }
    REGION = "City or region" {
        what: "Lists and counts only what lies in the city or region that you pick. Its list says how much of each is done, and \u{201c}Everywhere\u{201d} brings the whole game back.",
        why: "You can finish one part of the world before you travel to the next.",
        when: "When you are in a city and want to know what is left around you.",
    }
    CHARACTER = "Character" {
        what: "Lists and counts only what the character you pick can do, with what everyone can do. \u{201c}As anyone\u{201d} lists the things of all of them.",
        why: "Things that need another character do not stand in the way.",
        when: "When you want to stay with one character for the evening.",
    }
    GROUPING = "How the items are put together" {
        what: "Chooses what belongs on one card: things of a kind, of a district, of a part of the story, or what one person gives. It only sorts the list, and what is done stays as it is.",
        why: "The same checklist answers another question each time, such as what is left here or what comes next.",
        when: "When the cards do not show you what you are looking for.",
    }
    BY_CATEGORY = "By category" {
        what: "Makes a card for each kind of thing. The cards stand by whether the game's own 100% needs them, where that is known.",
        why: "You see which kind is nearly complete and which has hardly begun.",
        when: "When you are after everything of one kind, such as the last races.",
    }
    BY_STORY = "By part of the story" {
        what: "Puts each thing under the part of the story in which it can first be done. The parts follow each other as the game tells them.",
        why: "It shows what every new part of the story brings with it.",
        when: "When you play the story and want to finish the side things of each part before you go on.",
    }
    BY_PERSON = "By who gives it" {
        what: "Makes a card for each person who gives missions, with all that they give. What nobody gives has a group of its own at the end.",
        why: "You see whose missions are finished and who still has work for you.",
        when: "When you want to follow one person's missions to the end.",
    }
    BY_REGION = "By region" {
        what: "Shows a table with a line for each kind of thing and a column for each city or region. A click on a figure lists what it counts.",
        why: "All regions are compared at one glance.",
        when: "When you want to decide where in the world to go on.",
    }
    BY_DISTRICT = "By district" {
        what: "Makes a card for each district with all that lies in it. In a large world the districts stand under their city or region.",
        why: "Everything close together is done in one round.",
        when: "When you want to clear the map one neighbourhood after the other.",
    }
    BY_DISTANCE = "By distance" {
        what: "Makes one list of everything with the nearest first. It counts from where you are while the game runs, or else from where you saved. What has no known place stands below it.",
        why: "The next thing to do is always close to you.",
        when: "When you have just loaded a save and want the shortest way to something open.",
    }
    PLACING = "Reading where the items are" {
        what: "The manager is reading the places of the items from the game's files. The list by district, by region or by distance appears when it is finished.",
        why: "The places come from your own copy of the game, so they fit the version you play.",
        when: "Wait a moment while it turns, usually only when a game is opened.",
    }

    // The buttons beside the search.
    ORDER = "Order of the cards" {
        what: "Opens a list of orders for the cards. The sign is lit up while another order than the usual one holds. Your goals stand first in every order where the page shows them apart.",
        why: "What matters to you right now comes to the top of a long page.",
        when: "When you want the nearest, the nearly finished or the most rewarding cards first.",
    }
    ORDER_USUAL = "The usual order" {
        what: "Leaves the cards in the order that the checklist of this game has them in. Cards that wait for the story stand by how soon they open.",
        why: "Each card stays at the place where you remember it.",
        when: "When you want to go back after you tried another order.",
    }
    ORDER_MOST_NOW = "Most to do now" {
        what: "Puts the cards first that have the most you can do at this point of the story. Of the cards with nothing to do now, those that open soonest come first.",
        why: "The top of the page is full of things that you can begin at once.",
        when: "When you want to tick off a lot in one evening.",
    }
    ORDER_NEARLY_DONE = "Nearest to complete" {
        what: "Puts the cards first of which the largest share is done already.",
        why: "A few more things finish a whole card.",
        when: "When you want to see cards turn green soon.",
    }
    ORDER_NEAREST = "Nearest to you" {
        what: "Puts the cards first that have something close to you, and writes the distance on each. It counts from where you are while the game runs, or else from where you saved.",
        why: "You need not drive across the whole map for the next thing.",
        when: "When you only have a little time and want to begin near by.",
    }
    ORDER_MOST_TO_GAIN = "Adds the most to the game's percentage" {
        what: "Puts the cards first whose rest adds the most to the percentage that the game itself shows, and writes that figure on each.",
        why: "You reach the game's own 100% with the fewest cards.",
        when: "When the percentage in the game matters more to you than the extras.",
    }
    ORDER_BY_NAME = "By name" {
        what: "Puts the cards in the order of the alphabet.",
        why: "You find a card by its first letter.",
        when: "When you know the name of the card you want and the page is long.",
    }
    OPEN_GROUPS = "Open every group" {
        what: "Opens the lists of all cards at once, each below its card.",
        why: "You can read or search with your eyes through everything without a click on each card.",
        when: "When only a few cards are listed and you want to see all that is in them.",
    }
    CLOSE_GROUPS = "Close every group" {
        what: "Closes all open lists, so that only the cards are left. Nothing is lost, and a click on a card opens its list again.",
        why: "The page is short again and you see the whole of it.",
        when: "When you opened several cards and lost the overview.",
    }
    OPEN_DISTRICTS = "Open every district" {
        what: "Shows the districts of every region that is folded away. If all of them are shown already, it opens the list of each district.",
        why: "Two clicks take you from the regions down to every single thing.",
        when: "When you want to read through everything that is left in all districts.",
    }
    CLOSE_DISTRICTS = "Close every district" {
        what: "Closes the open lists of the districts. If none is open, it folds the districts away, so that only the regions are left.",
        why: "You are back at the few lines that say how each region stands.",
        when: "When the page has become long and you want to choose another region.",
    }
    EXPORT = "Export" {
        what: "Writes all that is listed now into a file of its own: a web page with boxes to tick, a text or a table. Windows asks for the place and the kind of file first. The game and the save stay as they are.",
        why: "You can take the list along on a phone, print it or give it to a friend.",
        when: "When you play on another screen than the one the manager is on.",
    }

    // The filters.
    TO_DO = "To do" {
        what: "Lists everything that is not done yet, also what has to wait for the story, what was missed and what the save does not record. The number says how many things that are.",
        why: "Nothing that is still open can slip by unseen.",
        when: "When you want to know how much is left in all.",
    }
    CAN_DO_NOW = "Can do now" {
        what: "Lists what is left and not known to have to wait. What nobody can say anything about is listed too.",
        why: "Everything that the story still keeps shut is out of the way.",
        when: "When you sit down to play and want something you can really start.",
    }
    ENDING = "Can be missed" {
        what: "Lists what you can do now and will lose for good later in the story. What only pauses for a while and comes back is not listed.",
        why: "It is a warning in time, before a mission takes something away for ever.",
        when: "Before you play the next story mission, or before you save over an old save.",
    }
    MISSED = "Missed" {
        what: "Lists what can no longer be done in this save, as the story has gone past it.",
        why: "You do not search for something that is not there any more.",
        when: "When a card cannot be completed and you wonder why, or when you think about going back to an older save.",
    }
    DONE = "Done" {
        what: "Lists what is done, by what the save says or by your own mark.",
        why: "You can check that the save really counted something.",
        when: "When you have just finished a thing and want to see whether it was recorded.",
    }
    EVERYTHING = "Everything" {
        what: "Lists all there is, whether it is done, still to do or missed.",
        why: "It is the full checklist of the game, with how each thing stands.",
        when: "When a search finds nothing under another filter, or when you want to export the whole list.",
    }
    COUNTED_ONLY = "Only what the game counts" {
        what: "Leaves out the extra content that the game's own 100% does not need. The cards, the filters and the table count only the rest while it is on.",
        why: "What is listed is just what stands between you and 100% in the game.",
        when: "When you want 100% in the game and care less about the extras.",
    }

    // The cards.
    GROUP_CARD = "Card of a group" {
        what: "A group of things that belong together, with how many of them are done. The green bar grows with that share. A click opens the list of its things below the card, and another click closes it.",
        why: "You see at a glance what is nearly complete, what can be done now and what has to wait.",
        when: "When you choose what to go for next, or want the names of what is left.",
    }
    GROUP_SIGN = "Sign of a group" {
        what: "The sign shows what kind of thing the list is about, as it is on the map. It is bright while something can be done, hollow while all of it waits, and green when it is complete.",
        why: "The colour and the picture are the same here and on the map, so you know a thing again.",
        when: "When you look over many lists and want to know which one has something for you.",
    }
    GOAL = "Goal" {
        what: "Makes this kind of thing one of your goals, or no longer. Goals stand first here, on the Overview and in the list beside the map until they are complete. The manager remembers them, and the save is not changed.",
        why: "What you decided to finish stays on top, however long the checklist is.",
        when: "When you have made up your mind to complete something, such as all races.",
    }
    CARDS_GOALS = "Your goals" {
        what: "The cards that you marked with the star and that are not complete yet. The number behind it says how many cards there are.",
        why: "They come before everything else, so you need not look for them.",
        when: "When you open the page to go on with what you set out to do.",
    }
    MAP_OF_GOALS = "Show on the map" {
        what: "Opens the Map page with only the places of your goals. What was filtered there before gives way to the filter, the region and the character that are chosen here.",
        why: "You see which goal has something close to you and which places lie together.",
        when: "When you plan a tour for several goals at once.",
    }
    CARDS_NEEDED = "Needed for 100%" {
        what: "Cards of things that the game's own 100% counts. As long as one of them is not complete, the game does not show 100%.",
        why: "It keeps what the game asks for apart from what is only there for fun.",
        when: "When 100% in the game is what you are after.",
    }
    CARDS_NEEDED_LATER = "Needed for 100%, opens later" {
        what: "Cards that the game's own 100% counts and of which nothing can be done yet. They open as the story goes on, and each says what it waits for.",
        why: "You know that they are still to come and need not look for them now.",
        when: "When you wonder why something for 100% is nowhere to be found in the game.",
    }
    CARDS_EXTRA = "Extra content, not needed for 100%" {
        what: "Cards of things that the game's own 100% does not count. The game shows 100% without them.",
        why: "You can leave them out with a good conscience, or enjoy them for what they are.",
        when: "When you have what the game asks for and want more, or look for something different to do.",
    }
    CARDS_EXTRA_LATER = "Extra content, opens later" {
        what: "Cards that the game's own 100% does not count and of which nothing can be done yet. Each says what it waits for.",
        why: "They stay out of the way until the story has come far enough.",
        when: "When you want to know which extras are still ahead of you.",
    }
    CARDS_NOW = "Something to do now" {
        what: "The cards that have at least one thing you can do at this point of the story.",
        why: "A trip there is never for nothing.",
        when: "When you choose the district to drive to, or the person to visit.",
    }
    CARDS_NOTHING_YET = "Nothing to do yet" {
        what: "The cards on which all that is left has to wait for the story. Each says what the first of its things waits for.",
        why: "You are spared a trip to a place where nothing is open.",
        when: "When you want to know which mission opens something there.",
    }
    CARDS_LEFT = "Something left" {
        what: "The cards that are not complete, where nothing says when the rest can be done or where the rest was missed.",
        why: "They stand apart from the complete ones, so that nothing is forgotten.",
        when: "When all else is done and you look for the last gaps.",
    }
    CARDS_COMPLETE = "Complete" {
        what: "The cards of which everything is done. They stand last.",
        why: "What needs you no longer does not stand in the way, and you see what you have achieved.",
        when: "When you want to look back at what is finished, or check that a card is really full.",
    }
    CARDS_AFTER = "Waiting for the same" {
        what: "All the cards below wait for what this line names. Nothing on them can be done before that, and the line says how many missions away it is.",
        why: "One mission opens all of these at once.",
        when: "When you decide which story mission is worth playing next.",
    }
    REGION_LINE = "Line of a region" {
        what: "A city or region with all of its districts together: how many still have something left, how much is done, what can be done now, and what the rest adds to the game's percentage. A click folds its districts away or shows them.",
        why: "You compare the regions before you look at single districts.",
        when: "When you want to choose where to play, or to put a region aside for later.",
    }

    // An open list.
    LIST_NAME = "Name of the list" {
        what: "The group whose things are listed here. The filter, the region, the character and the search above decide which of them you see.",
        why: "It tells you what you are looking at when several lists are open.",
        when: "When you have scrolled and are not sure which list you are in.",
    }
    LISTED = "How many are listed" {
        what: "So many things of this group pass the filter and the search. When it says two numbers, only the first so many are drawn, and a narrower filter or a search brings up the others.",
        why: "You know whether the list shows all of it or only a part.",
        when: "When you look for something and cannot see it in the list.",
    }
    NEAREST_FIRST = "Nearest first" {
        what: "Begins every open list with what lies nearest to you and writes how far it is. It counts from where you are while the game runs, or else from where you saved. The manager remembers the choice.",
        why: "The first line of a list is the shortest way.",
        when: "When you collect things and want to take the next one on your way.",
    }
    BY_NUMBER = "By number" {
        what: "Shows things that are only numbered as a board with a small tile for each, or as a line for each when it is off. It holds for every such list, and the manager remembers it.",
        why: "A hundred numbers fit into one view, and gaps are seen at once.",
        when: "When you compare the list with a guide that goes by numbers.",
    }
    CLOSE_LIST = "Close this list" {
        what: "Closes the list, so that only its card is left. A click on the card opens it again.",
        why: "The cards below come back into view.",
        when: "When you have seen what you wanted to know.",
    }
    MAP_OF_CATEGORY = "Show on the map" {
        what: "Opens the Map page with only this kind of thing on it. The filter, the region and the character that are chosen here hold there too.",
        why: "You see where these things lie, and which of them lie together.",
        when: "When you want to collect the rest of one kind.",
    }
    ROUTE_THROUGH_SHOPS = "Route through the shops" {
        what: "Plans a way through the shops that sell something of this list which you can buy now: of each name the one that lies best. It opens the Map page with the first of them.",
        why: "You buy the rest of the list in one round.",
        when: "When the line above says that your money is enough for many of them.",
    }
    MAP_OF_SHOP = "Where to get these" {
        what: "Opens the Map page with every place that has these things in view, and the card of the nearest one. The card lists what is left to get there.",
        why: "You need not know which shop is where, or search the map for it.",
        when: "When you want to buy the rest of these in one go.",
    }
    MAP_OF_DISTRICT = "Show on the map" {
        what: "Opens the Map page at this district, with its outline drawn. The filter, the region and the character that are chosen here hold there too.",
        why: "You see where the district begins and ends, and what is left in it.",
        when: "When you do not know where a district is, or want to clear it.",
    }
    MAP_OF_PERSON = "Show on the map" {
        what: "Opens the Map page with only what this person gives. The filter, the region and the character that are chosen here hold there too.",
        why: "You find the place where the next mission of this person begins.",
        when: "When you want to visit somebody and do not remember where they are.",
    }
    MAP_OF_REGION = "Show on the map" {
        what: "Opens the Map page with everything that lies in this region. The other filters of that page are taken off, and the character that is chosen here holds there too.",
        why: "You see the whole region with what is done and what is left.",
        when: "When you want to look around a city before you go there.",
    }
    ROUTE_THROUGH_LIST = "Plan a route" {
        what: "Opens the Map page with a way through the things of this list that can be done now. What is done, has no known place or lies in a closed area is left out. The save is not changed.",
        why: "It spares you driving back and forth between places that lie on one way.",
        when: "When there are many places left and you want to visit them in one go.",
    }
    MARK_ALL_DONE = "Mark all done" {
        what: "Marks everything in this list as done that can be marked in the save. You are asked once whether this save may be changed. The marks wait at first: \u{201c}Apply to save\u{2026}\u{201d} above the list writes them, and \u{201c}Discard\u{201d} drops them.",
        why: "One click does what would take a click on each line.",
        when: "When you want to skip a kind of thing that you have no wish to do again.",
    }
    MARK_ALL_NOT_DONE = "Mark all not done" {
        what: "Marks everything in this list as not done in the save, or takes back marks that still wait. You are asked once whether this save may be changed. \u{201c}Apply to save\u{2026}\u{201d} above the list writes the change, and \u{201c}Discard\u{201d} drops it.",
        why: "You can do a set of things again without a new game.",
        when: "When you marked too much, or want to play all races of a list once more.",
    }
    NOT_ONE_BY_ONE = "Not listed one by one" {
        what: "The save has no word on which of these things are done. The line says why.",
        why: "You know that a missing tick is not a mistake of yours.",
        when: "When you are sure that you did something and the list does not show it.",
    }
    NOT_COUNTED = "Not counted yet" {
        what: "The save has something of this kind that the game does not count yet. The line says how much it is and what has to happen first.",
        why: "It explains why the figure here is lower than you expect.",
        when: "When you did something and the number did not go up.",
    }
    GAIN = "Share of the game's 100%" {
        what: "How much this kind of thing adds to the game's own percentage when it is complete, how much of that you have, and what each further one adds.",
        why: "You can weigh the effort against what it brings.",
        when: "When you want to reach 100% with as little work as possible.",
    }
    SHOPPING = "What the rest costs" {
        what: "What everything of this kind that is still for sale costs together, how much money the save has, and how far that reaches when you buy the cheapest first.",
        why: "You know how much you have to earn before you go shopping.",
        when: "When you want to buy the last properties, clothes or cars of a list.",
    }
    STORY_NOTE = "This part of the story" {
        what: "How many missions of this part of the story are done, and what comes next in it.",
        why: "You see how far you are without counting missions.",
        when: "When you want to know what to play to get to the next part.",
    }
    NOTHING_LISTED = "Nothing to list" {
        what: "Nothing passes what is chosen above: the filter, the region, the character and the search. That does not mean that everything is done.",
        why: "It tells an empty list from a list that is still being read.",
        when: "When you expected something here, look at the filters above, or choose \u{201c}Everything\u{201d}.",
    }
    SHOW_FOUND = "Show what is found" {
        what: "Changes the filter to \u{201c}Everything\u{201d}, so that all that your search finds is listed. The search stays as it is.",
        why: "You see at once whether the thing is done, missed or still ahead.",
        when: "When a search says that it found something and lists nothing.",
    }
    SHARED = "What holds for all of these" {
        what: "What is true of everything listed below that is still missing: where you get it, what it takes or what it brings. It stands here once and not on each line.",
        why: "You know where to go without opening the card of each thing.",
        when: "When you want to get several of them in one go.",
    }
    ALIKE_NAMES = "What these belong to" {
        what: "The words that all names below it begin with: the shop, the garage or the place. They stand here once and not before each name. The figure is how many of them are listed.",
        why: "You see at a glance what one trip can bring.",
        when: "When you are on your way there and want everything of it at once.",
    }
    NOT_DRAWN = "Not drawn here" {
        what: "A very long list draws only its first lines, and the things under this heading come after those. They are counted all the same.",
        why: "The page stays quick, and no thing is lost.",
        when: "When you look for one of them, search for its name or choose a narrower filter.",
    }

    // The headings inside of a list.
    SECTION_NOW = "Can be done now" {
        what: "The things below can be done at this point of the story. The number behind the heading says how many they are.",
        why: "You can go there right away.",
        when: "When you look for the next thing to do in this list.",
    }
    SECTION_AFTER = "After a mission" {
        what: "The things below open when what the heading names is done. All of them wait for the same.",
        why: "You know which mission stands between you and them.",
        when: "When you want to open these things soon, play the missions that are named.",
    }
    SECTION_LATER = "Later" {
        what: "The things below cannot be done yet. They wait for different things, and each line says for what.",
        why: "They do not hide what is open among them.",
        when: "When you want to see what is still to come.",
    }
    SECTION_UNSAID = "Not known when" {
        what: "Neither the save nor the checklist of this game says when the things below can be done. Most often they are open already.",
        why: "The page does not promise more than it knows.",
        when: "When you have done what can surely be done now and want to try the rest.",
    }
    SECTION_MISSED = "Missed" {
        what: "The things below can no longer be done in this save, as the story has gone past them.",
        why: "You save yourself the search for them.",
        when: "When a list does not get full, look here for the reason.",
    }
    SECTION_DONE = "Done" {
        what: "The things below are done, by what the save says or by your own mark.",
        why: "They stand last, so that what is left comes first.",
        when: "When you want to check that something was counted.",
    }

    // One item.
    ITEM = "Thing of the checklist" {
        what: "A click on the name opens the Map page at its place. A right-click offers more: to mark it, or to open it in the save editor. The words behind the name say when it can be done, what it costs and who gives it.",
        why: "Everything that is known about one thing is in one place.",
        when: "When you want to know where it is, or what it takes to do it.",
    }
    ITEM_WITHOUT_PLACE = "Thing without a place" {
        what: "The map has no place for this kind of thing, so a click on the name does nothing. A right-click offers to mark it or to open it in the save editor.",
        why: "You still see how it stands and what is known about it.",
        when: "When you want to know what it takes, as it is no place to drive to.",
    }
    ITEM_ON_MAP = "Thing with a place" {
        what: "One thing of the checklist with all that is known about it. A click opens the Map page at its place.",
        why: "You see what it takes before you set out.",
        when: "When you are looking for something to do and want to know whether this is it.",
    }
    ITEM_ICON = "Icon of a thing" {
        what: "The picture says what kind of thing it is or who gives it. It is bright while the thing can be done, hollow while it has to wait or was missed, and green when it is done.",
        why: "You tell the lines apart before you read them.",
        when: "When you go through a list that has things of many kinds.",
    }
    DISTANCE = "Distance" {
        what: "How far it is in a straight line from where you are while the game runs, or else from where you saved. The way by road is longer.",
        why: "You see which of two things is closer.",
        when: "When you choose the next place to drive to.",
    }
    SAVE_MARK = "Mark in the save" {
        what: "Marks this thing as done or not done in the save itself. You are asked once whether this save may be changed. The mark waits at first: \u{201c}Apply to save\u{2026}\u{201d} above the list writes it, \u{201c}Discard\u{201d} drops it, and a second click here takes it back.",
        why: "You can skip a thing that you do not want to do, or do one again.",
        when: "When a thing is too tedious, or when you want to play it once more.",
    }
    OWN_MARK = "Your own mark" {
        what: "The save does not record this thing, so you keep your own mark for it. Each click goes on from no mark to done, then to not done and back to none. The save is not changed.",
        why: "Your checklist can be full even where the game does not count along.",
        when: "Right after you did a thing that the game keeps no record of.",
    }
    STATE_SIGN = "State of a thing" {
        what: "A tick says that it is done, a point that it is not done yet, and a dash that the save does not say. It is no box to click.",
        why: "You see what is left in one look down the list.",
        when: "When you want to know why there is no box, read the reason above.",
    }
    MAP_OF_ITEM = "Show on the map" {
        what: "Opens the Map page at the place of this one thing.",
        why: "You see what is around it and how to get there.",
        when: "When you want to do this thing next and do not know the way.",
    }
    VISIT_ITEM = "See the place in 3D" {
        what: "Opens the Map page in three dimensions, close to where this is, and goes around it once. What stands in front of it is cut open. The first time the world of the game is read, which takes some seconds.",
        why: "You recognise the spot in the game: the roof, the wall or the bridge it is at.",
        when: "When you stand near something and cannot find it.",
    }
    MARK_DONE = "Mark as done in the save" {
        what: "Asks for this thing to be marked as done in the save. The first time you are asked whether this save may be changed. Nothing is written before you click \u{201c}Apply to save\u{2026}\u{201d} above the list.",
        why: "The game then treats it as if you had done it.",
        when: "When one stubborn thing keeps you from finishing a list.",
    }
    MARK_NOT_DONE = "Mark as not done in the save" {
        what: "Asks for this thing to be marked as not done in the save. The first time you are asked whether this save may be changed. Nothing is written before you click \u{201c}Apply to save\u{2026}\u{201d} above the list.",
        why: "The game then offers it again.",
        when: "When you want to repeat something, or marked the wrong line.",
    }
    MARK_REFUSED = "Mark in the save" {
        what: "This thing cannot be marked in this save. The reason stands with it.",
        why: "The manager does not write what it cannot write safely.",
        when: "If another save is chosen or an older version of it is shown, go back to the newest one and try again.",
    }
    OWN_DONE = "Mark as done yourself" {
        what: "Sets your own mark that this thing is done. The manager keeps it for this game, and the save is not changed.",
        why: "It counts as done here, although the save does not record it.",
        when: "When you know that you did it.",
    }
    OWN_NOT_DONE = "Mark as not done yourself" {
        what: "Sets your own mark that this thing is still to be done. The manager keeps it for this game, and the save is not changed.",
        why: "It is listed as something to do and no longer as unknown.",
        when: "When you looked and found that it is still open.",
    }
    OWN_NONE = "Take your mark away" {
        what: "Removes your own mark, so that this thing stands as not recorded again. You can set the mark again at any time.",
        why: "The checklist says only what is certain.",
        when: "When you marked something and are no longer sure of it.",
    }
    OPEN_IN_EDITOR = "Open in the save editor" {
        what: "Opens this save in the save editor and lists only the value that holds this thing. Opening it changes nothing.",
        why: "You see exactly what the save has written down.",
        when: "When the checklist and the game do not agree, or when you want to change more than a mark.",
    }
    SPOT = "Several things at one place" {
        what: "Several things of one kind that are all at the same spot stand in one line, with how many they are. A click opens the line and lists each of them, and another click closes it.",
        why: "Ten things at one door do not fill the whole list.",
        when: "When you want to see which of them are left, or mark one of them.",
    }
    LIST_MAP = "Map of this list" {
        what: "Shows where the things of this list are. Rest on a place for its details, or click it to open the Map page there. A click beside the places opens the Map page with what this list has.",
        why: "You see which things lie together without leaving the list.",
        when: "When you pick the next one from the list and want to know the area it is in.",
    }

    // The board of numbers.
    NUMBER = "Number on the board" {
        what: "One numbered thing, in the colour of how it stands. A click marks it as done or not done, or opens the Map page at its place if it cannot be marked. A right-click offers more.",
        why: "You tick off numbers as fast as you find them.",
        when: "When you go through a guide or a video that counts the same numbers.",
    }
    NUMBER_CLICK = "A click on a number" {
        what: "What a click does on this board. Marks that go into the save only wait until you click \u{201c}Apply to save\u{2026}\u{201d} above the list, and your own marks are kept at once.",
        why: "You know what happens before you click.",
        when: "When you use such a board for the first time.",
    }
    NUMBERS_OF_REGION = "Region on the board" {
        what: "A city or region with the numbers that lie in it. The bar and the figures say how many of them are done, or how many are listed when a filter leaves some out.",
        why: "You see which region still has gaps.",
        when: "When you want to collect everything in one region before you leave it.",
    }
    NUMBERS_OF_LINE = "Line on the board" {
        what: "The district or the series that the numbers beside or below this name belong to.",
        why: "You know where to look for a number, or which set it is a part of.",
        when: "When you are in a district and want to know which numbers are left there.",
    }
    NUMBERS_NOW = "Can be done here now" {
        what: "So many numbers of this region can be done at this point of the story.",
        why: "A region with none can wait.",
        when: "When you choose the region to go to.",
    }
    NUMBERS_WAIT = "What these numbers wait for" {
        what: "All that is left here waits for the same. The words name it and say how many missions away it is.",
        why: "You need not try numbers that are still shut.",
        when: "When you wonder why the tiles are hollow.",
    }
    LOOK_NOW = "Can be done now" {
        what: "A blue tile is a number that you can do at this point of the story. A coloured edge warns that it will be lost for good later.",
        why: "Blue is where your next find is.",
        when: "When you look for numbers to go for today.",
    }
    LOOK_TO_DO = "To do" {
        what: "A plain tile with an edge is a number that is not done, and nothing says that it has to wait.",
        why: "All that is plain is still missing.",
        when: "When you count what is left on the board.",
    }
    LOOK_LATER = "Opens later" {
        what: "A hollow tile is a number that the story has not opened yet.",
        why: "You do not search in vain for something that is not there yet.",
        when: "When you cannot find a number in the game, see whether its tile is hollow.",
    }
    LOOK_MISSED = "Missed" {
        what: "A hollow tile with a red number can no longer be done in this save.",
        why: "You know that this gap stays and need not go looking.",
        when: "When a board does not get full.",
    }
    LOOK_DONE = "Done" {
        what: "A green tile is a number that is done, or that is to be marked as done with your next change of the save.",
        why: "The green grows with every find, and the gaps stand out.",
        when: "When you want to see how much of the board you have.",
    }

    // The table by region.
    REGION_TABLE = "Progress by region" {
        what: "How much is done of each kind of thing in each city or region. The first column has all of them together, and the bar below a figure is its share. The filter above does not change the figures.",
        why: "Rows and columns show at once where most is left, and of what.",
        when: "When you want to choose a region, or find the one gap that keeps a kind of thing from being complete.",
    }
    REGION_CLICK = "Click a figure" {
        what: "A click on a figure picks its region and its kind of thing and opens their list. The filter above decides what is in that list, and the search is emptied.",
        why: "You get from a number to the things behind it in one step.",
        when: "When a figure is lower than you thought and you want the names.",
    }
    REGION_BLUE = "Blue" {
        what: "The blue number beside a figure says how many of the things that are left there can be done now. A column that is too narrow for it has a blue dot.",
        why: "Your eye finds the places where a visit is worth it.",
        when: "When you want to know where to go right now.",
    }
    REGION_PLACELESS = "Without a known place" {
        what: "Things that are nowhere on the map, such as skills, or of which the game's files do not say where they are. A click lists what the filter lets through among them.",
        why: "With them the regions add up to the whole, which is what the cards count.",
        when: "When you look for something that you can do wherever you are.",
    }
    REGION_COLUMN = "Column of a region" {
        what: "One city or region with the share of everything there that is done, and in blue how much of the rest can be done now. A click lists what the filter lets through there.",
        why: "The heads of the columns alone tell you how the regions compare.",
        when: "When you want to see one region by itself.",
    }
    REGION_COLUMN_OF_ALL = "Everything" {
        what: "All regions together, with what has no place: the share that is done, and in blue how much of the rest can be done now. A click lists what the filter lets through in the whole game.",
        why: "It is the measure to compare each region with.",
        when: "When you want to leave the table and go back to the cards.",
    }
    REGION_ROW = "Row of the table" {
        what: "One kind of thing. The figures in its row say how many of it are done of all that a region has, and the icon is bright, hollow or green as on its card.",
        why: "You see in which region the last ones of a kind are.",
        when: "When you want to complete one kind of thing and look for the region that has the rest.",
    }
    REGION_CELL = "Figure of the table" {
        what: "How many of this kind are done of all that the region has. A tick and green letters say that all of it is done. A click lists the things that the filter lets through.",
        why: "It is the shortest way to the few that are left in one place.",
        when: "When you want to finish one kind of thing in one region.",
    }
    REGION_NOTHING = "Nothing of it here" {
        what: "The dash says that this region has nothing of this kind.",
        why: "You need not look for it there.",
        when: "When you wonder whether a figure is missing.",
    }
    REGION_WORTH = "Left of the game's 100%" {
        what: "How much of the game's own percentage is still to be had in each region. The most is written in green, and a dash stands for next to nothing.",
        why: "It shows where your time brings the game's percentage up the most.",
        when: "When you want 100% in the game and can choose where to go on.",
    }
    REGION_WORTH_CELL = "Still to be had here" {
        what: "What is left in this region adds so much to the percentage that the game shows. A click lists what the filter lets through there.",
        why: "A high figure is a good reason to stay in the region.",
        when: "When you compare two regions that have about the same number of things left.",
    }
    REGION_WORTH_NOTHING = "Nothing to be had here" {
        what: "What is left in this region adds nothing, or next to nothing, to the percentage that the game shows.",
        why: "You can leave the region without losing anything of the 100%.",
        when: "When only the game's own percentage counts for you.",
    }
    REGION_ALONE = "One region alone" {
        what: "Only this region is listed and counted below, in whatever way the items are put together.",
        why: "You are reminded that the figures are not those of the whole game.",
        when: "When a card has fewer things than you remember.",
    }
    REGION_SHARE = "How much of the region is done" {
        what: "How many of all things in this region are done, with their share in per cent and as a green bar.",
        why: "You see how close you are to being finished here.",
        when: "Before you decide to stay in this region or to move on.",
    }
    LEAVE_REGION = "Everywhere" {
        what: "Lists the things of all regions again, as cards by category. The search is emptied, and the filter stays as it is.",
        why: "One click takes you back to the whole game.",
        when: "When you are finished with this region.",
    }
}
