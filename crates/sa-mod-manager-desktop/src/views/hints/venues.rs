//! What is said about places that many things share, such as the shops: their marks, their
//! list and their card.

hints! {
    LIST_VENUES = "Places" {
        what: "Lists the places that are no item of the checklist: the shops with how much of what they have is done, things to do such as pool or an arcade machine, doors, and weapons that lie there again and again. The number says how many of them the filters let through.",
        why: "The map of the game shows few of them, and what is sold has no mark of its own.",
        when: "When you want to buy the rest of a list, look for the nearest barber, or want to do something else.",
    }
    VENUE_FOLDED = "What is folded" {
        what: "The kinds of places below this heading. Their marks stay on the map; only the list is short.",
        why: "You see where to look without going through all of it.",
        when: "When you do not know under which heading something stands. The search finds it as well.",
    }
    VENUE_HEADING = "One kind of place" {
        what: "What the places below this line have in common, and how many kinds there are. In a long list a click folds them away or brings them back.",
        why: "You find a shop among the shops, and not among everything else.",
        when: "When the list is long and you look for one kind.",
    }
    SHOPPING_ROUTE = "Plan a shopping route" {
        what: "Plans a way through the shops where something is left that you can buy now: of each name the one that lies best. Each stop opens the card of the shop, and is done once a save shows that nothing is left there.",
        why: "You buy the rest of everything in one round, without driving to two shops of the same name.",
        when: "When you have money to spend and want to be through with the shops.",
    }
    VENUE_COUNT = "How many places" {
        what: "How many names are in this list, and how many places on the map they stand for.",
        why: "The search and the filters above change it, so you see what they do.",
        when: "When you miss a place here: a filter may leave it out.",
    }
    SHOW_VENUES = "Show every place" {
        what: "Some of these places are switched off. A click brings all of them back on the map.",
        why: "It is one click for all of them.",
        when: "When you miss one of them on the map.",
    }
    HIDE_VENUES = "Hide every place" {
        what: "Takes the square marks of all these places off the map. This list keeps them, and a click on one still shows where it is.",
        why: "The marks of missions and collectibles have more room.",
        when: "When you do not want to buy anything for now.",
    }
    SHOW_HEADING = "Show all of these" {
        what: "Some of the places below this heading are off the map. A click brings all of them on it.",
        why: "It is one click for all of them, and leaves the other headings as they are.",
        when: "When you want to see every pickup or every door around you.",
    }
    HIDE_HEADING = "Hide all of these" {
        what: "Takes the places below this heading off the map. This list keeps them.",
        why: "The other marks have more room.",
        when: "When you are done with these for now.",
    }
    VENUE_ROW = "A place to go to" {
        what: "One name, with how much of what is to be had there is done. A click shows all places of this name on the map and opens the card of the nearest one. The eye at the end hides its marks or shows them again.",
        why: "You see what is left to buy there, and where to go for it.",
        when: "When you know what you want and not where it is sold.",
    }
    VENUE_ONLY = "This one alone" {
        what: "Leaves the marks of this name on the map and hides everything else. The eyes above this list and above the categories bring the rest back.",
        why: "Its places stand out, wherever they are.",
        when: "When you drive from one to the next of them.",
    }
    NO_VENUE = "No place fits" {
        what: "Nothing that is to be had at these places fits the search and the filters.",
        why: "It may all be bought already, or not be for sale at this point of the story.",
        when: "When you expected a place here, switch the filters above off.",
    }
    VENUE_FOUND = "A place that fits" {
        what: "It has something that your search finds, or has that name itself. A click shows where it is and opens its card.",
        why: "What is sold has no mark of its own, so the shop stands for it.",
        when: "When you search for a piece of clothing or a car part.",
    }

    // The card.
    VENUE_CARD = "This place" {
        what: "What this card is about. Every shop of one name has the same, so it does not matter which one you go to.",
        why: "You see in one place what is there, what is left to buy and which one is the nearest.",
        when: "When you stand in front of it, or plan what to buy next.",
    }
    VENUE_PLACE = "Where this one is" {
        what: "The district of the place that is selected on the map.",
        why: "You find it by name, in the game as well.",
        when: "When several places have the same name.",
    }
    VENUE_BESIDE = "What else is here" {
        what: "The others of this kind that lie a few steps away.",
        why: "On the map they share one mark, with a figure for how many they are.",
        when: "When you pick a place to arm yourself.",
    }
    VENUE_LEFT = "Still to get here" {
        what: "What is to be had here and your save does not have yet. A lock marks what is not sold at this point of the story.",
        why: "You buy the rest in one visit and forget nothing.",
        when: "While you stand in the shop, with this window beside the game.",
    }
    VENUE_COSTS = "What the rest costs" {
        what: "The prices of all that is left here added up, and what you have in this save. It says how much of what is sold now that is enough for.",
        why: "You know before you go whether one visit is enough.",
        when: "When you save up for something, or want everything of one shop.",
    }
    VENUE_DONE = "Nothing left here" {
        what: "Your save has everything of the checklist that is to be had here.",
        why: "You need not come back for the checklist.",
        when: "When you wonder whether you are through with a shop.",
    }
    VENUE_ALL_GOODS = "Show the rest" {
        what: "Lists everything that is left here, not only the first of it. Another click shortens the list again.",
        why: "The card stays small until you want to read all of it.",
        when: "When you go through the whole list in the shop.",
    }
    VENUE_OTHERS = "Other places" {
        what: "The others of this name, the nearest first, with the way to each in a straight line. A click goes there on the map.",
        why: "One of them may lie on your way.",
        when: "When this one is too far, or closed to you for now.",
    }
    VENUE_IN_LIST = "In the checklist" {
        what: "Opens the checklist at the list that these things belong to, with everything that is done and what is left.",
        why: "There you can mark things, and search among all of them.",
        when: "When you want to see the whole list and not only what is to be had here.",
    }
    VENUE_LOOK_INSIDE = "Look inside" {
        what: "Shows the place in three dimensions from close by, with what stands in the room behind the door around it. A shop or a building to enter opens from its door into the model of the game itself.",
        why: "You see what the room holds and where it lies before you go there.",
        when: "At a building to enter or a shop, when the 3D view of the game's world is available.",
    }
    VENUE_ROUTE = "Start a route here" {
        what: "Plans a way that begins at this place and leads through what is still missing and shown on the map.",
        why: "You go on from here without driving back.",
        when: "When you have bought what you wanted and look for the next thing nearby.",
    }
}
