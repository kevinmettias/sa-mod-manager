//! What is said about the card of a marker, the table of its facts and the states that things have.

hints! {
    // The head of a card.
    ITEM = "The selected item" {
        what: "The item or the place that this card is about. On the map its mark is larger than the others, lies above them and has a ring.",
        why: "Below stands all that is known about it: when it can be done, what it takes, and where it starts.",
        when: "When you want to be sure which of several marks you clicked.",
    }
    SELECTED = "What the card is about now" {
        what: "The one item of this place that everything below is about. A click on another item in the list above changes it.",
        why: "The facts and the buttons under this name belong to this item and not to the whole place.",
        when: "Before you mark something as done at a place with many things.",
    }
    KIND = "Its category" {
        what: "The kind of thing that the item is counted as in the checklist and in the list of categories.",
        why: "Things of one kind work alike, so it tells you what waits for you there.",
        when: "When the name alone does not say what the thing is.",
    }
    CLOSE_CARD = "Close" {
        what: "Puts this card away and selects nothing. The map stays where it is, and nothing you wrote on the card is lost.",
        why: "It gives the part of the map under the card back to you.",
        when: "When you have read enough and want to look around.",
        keys: "Esc",
    }

    // Several items at one place.
    PLACE_SUMMARY = "How this place stands" {
        what: "How much of what can be done at this one place is done already. The bar shows the same: it is full once nothing is left here.",
        why: "It tells whether the place is finished or worth another visit.",
        when: "Before you drive on to somewhere else.",
    }
    PLACE_KIND = "A category at this place" {
        what: "The items below this line are all of this kind, up to the next line like it.",
        why: "It keeps apart what happens to start at the same spot.",
        when: "When one place has more than one kind of thing to do.",
    }
    PLACE_ITEM = "One item at this place" {
        what: "One of several things that start at the same spot. The mark before it shows how it stands. A click selects it, and the rest of the card is about it from then on.",
        why: "It lets you read about each of them, although they share one mark on the map.",
        when: "When a place has several things to do and you want to see what one of them needs.",
    }
    PLACE_DONE = "What is done here" {
        what: "The finished items of this place, folded into one line. A click unfolds them and another one folds them again.",
        why: "What is still left stands at the top without them.",
        when: "When you want to look something up that you did here before.",
    }
    MORE_HERE = "More at this place" {
        what: "Other items start at exactly this spot. A click changes the card, so that it lists all of them and how much is done.",
        why: "You see in one go what else the way there is good for.",
        when: "When you are about to go there and could do several things at once.",
    }

    // How an item stands.
    CAN_BE_DONE = "Can be done now" {
        what: "The save has reached the point where this can be started, and it is not done yet. With an hour behind it, the game opens it at that time of day.",
        why: "Nothing keeps you from it, so a trip there is not wasted.",
        when: "When you look for something to do right away.",
    }
    MISSING = "Missing" {
        what: "The save says that this is not done yet. Whether it can be started now is not known from this word alone.",
        why: "It is part of what is left until everything is finished.",
        when: "When you go through what is left, one thing after the other.",
    }
    DONE = "Done" {
        what: "The save says that this is finished, or you marked it as done yourself where the save keeps no record of it.",
        why: "You can leave it out of your plans.",
        when: "When you are not sure whether you have been here before.",
    }
    NOT_RECORDED = "Not recorded" {
        what: "The save does not tell whether this is done, so the program cannot know it. It counts neither as done nor as missing.",
        why: "It is honest about a gap, and does not send you to places in vain.",
        when: "When you remember whether you did it and want to mark it by hand on this card.",
    }
    COMES_LATER = "Comes later" {
        what: "It cannot be done yet: the story has to go on first, or something else has to be finished. The table on the card says what that is.",
        why: "It saves you a trip to a place where nothing would happen.",
        when: "When you plan ahead, or wonder why nobody is there.",
    }
    BETTER_LATER = "Better later" {
        what: "It can be done now, but a mission that is still to come takes it back again. The card names that mission.",
        why: "Time that you spend on it now would be lost.",
        when: "Leave it until after that mission, unless it is fun or brings something that you need today.",
    }
    MISSED = "Missed" {
        what: "It can no longer be done in this save, because the story went past it or something it needs is missed. An earlier save may still have it.",
        why: "It tells you to stop looking for it here.",
        when: "Before you start hunting for what is left, or when you think about loading an older save.",
    }
    GIVER = "Who gives it" {
        what: "The person in the game who gives you this to do.",
        why: "What one person gives usually follows one after the other, so you know whose story goes on here.",
        when: "When you want to follow one person, for whom the list has a filter too.",
    }

    // The table of facts.
    ENDS_WITH = "Ends with" {
        what: "What closes this for good. Once that has happened, this can no longer be done in the save. Behind it stands how far off that is.",
        why: "It is a warning in time: do this one first.",
        when: "Before you go on with the story.",
    }
    PAUSES_WITH = "Pauses with" {
        what: "What closes this for a while. It opens again later, after what stands in the next line.",
        why: "You need not fear to lose it, but you may prefer to do it now.",
        when: "When you choose between this and the next mission.",
    }
    AGAIN_AFTER = "Again after" {
        what: "What has to be finished until this can be done once more after its pause.",
        why: "It says how long the pause lasts.",
        when: "When something you could do before is closed at the moment.",
    }
    OPENS = "Opens" {
        what: "The point from which on this can be done. The save has not reached it yet.",
        why: "You know what you are waiting for.",
        when: "When a thing is marked as coming later and you want to know when that is.",
    }
    OPENS_AFTER = "Opens after" {
        what: "What has to be finished before this can be done, and how many missions and other things are in between.",
        why: "It shows the shortest way to it: do these first.",
        when: "When you want this one soon and look for what stands in its way.",
    }
    THEN_COMES = "Leads to" {
        what: "The missions that open once this one is done. A mission that waits for several others stands on the last of them.",
        why: "You see how the story goes on from here.",
        when: "When you can play several missions and choose which one to take first.",
    }
    THEN_COMES_LINK = "Go to this mission" {
        what: "A click opens the card of that mission, and moves the map to where it starts.",
        why: "You can follow the story step by step without searching for the names.",
        when: "When you want to know what the next mission needs or brings.",
    }
    ALSO_OPENS = "Also opens" {
        what: "What else can be done once this mission is over: things to collect, jobs, races and shops, by their kind, and people who give missions from then on.",
        why: "Some missions open a whole part of the map, and others nothing.",
        when: "When you look for the mission that gives you the most to do.",
    }
    TAKES_AWAY = "Takes away" {
        what: "What can no longer be done once this mission is over, for good.",
        why: "No later mission brings it back, only an earlier save.",
        when: "Before you start this mission.",
    }
    NEVER_IF = "Never if" {
        what: "If this happens first, the item never opens in the save, and is missed for good.",
        why: "It names the one thing to hold back until you have what you want.",
        when: "Before a step in the story that cannot be taken back.",
    }
    ENDED_WITH = "Ended with" {
        what: "What closed this for good. It happened in this save already.",
        why: "It explains why the item can no longer be done, and which save is too late.",
        when: "When you look for an older save in which it is still open.",
    }
    OPEN_NOW = "Open now" {
        what: "Whether this can be done at the moment. The save does not record it, so the program leaves it open and does not guess.",
        why: "You know that a trip there may be for nothing.",
        when: "Before a long way to it.",
    }
    SO_FAR = "So far" {
        what: "How far the save is with something that is done in several steps, such as levels or rounds.",
        why: "Half of it may be behind you already.",
        when: "When you want to know how much of it is still to come.",
    }
    TIME = "Time" {
        what: "The hours of the game's own day at which this can be started, or another moment it depends on.",
        why: "You come when somebody is there, and do not wait at a closed door.",
        when: "Before you go there, or when nothing happens at the place.",
    }
    CALL = "Call" {
        what: "The phone call that comes in the game before this opens.",
        why: "Without that call the place stays empty, however often you go there.",
        when: "When all before it is done and it still does not open.",
    }
    WHERE = "Where" {
        what: "The place at which it starts, in words, where the mark on the map does not say enough.",
        why: "It helps with a door, a floor or a corner that a map from above cannot show.",
        when: "When you stand at the mark and see nothing.",
    }
    NEEDS = "Needs" {
        what: "What you must have, bring or have done for this. In a missed item it is what the save can no longer get.",
        why: "You go there prepared, and only once.",
        when: "Before you set out.",
    }
    COSTS = "Costs" {
        what: "The money that this takes in the game, and how much of it you hold in this save.",
        why: "You see at once whether you can afford it or have to earn something first.",
        when: "Before you go shopping, or when you choose what to save for.",
    }
    TRAIN_FIRST = "Train first" {
        what: "The skills that are too low for this in the save, with the level you have and the level it asks for. Where it is known, it also says how long the training takes.",
        why: "You train what is asked for and no more.",
        when: "When the game turns you away, or before you try.",
    }
    REWARD = "Reward" {
        what: "What you get in the game once this is done, such as money, a place to save or a new ability.",
        why: "Some rewards make everything after them easier, so they are worth an early trip.",
        when: "When you decide what to do next.",
    }
    CAREFUL = "Careful" {
        what: "What can go wrong here: something that cannot be taken back, that closes something else, or that is dangerous.",
        why: "It keeps you from losing what you cannot get again.",
        when: "Always before you start it.",
    }
    DETAILS = "Details" {
        what: "Anything else that is good to know about this item, in a few sentences.",
        why: "It has the small hints that do not fit into the lines above.",
        when: "When you are stuck, or want to do it well at the first try.",
    }
    GO_TO_NAMED = "Show it on the map" {
        what: "A click selects the item with this name, moves the map to it and opens its card in place of this one.",
        why: "You follow what depends on what, step by step, without searching for names.",
        when: "When something opens after another thing and you want to know where that one is.",
    }
    WORTH = "Worth" {
        what: "How much this one item adds to the completion that the game itself counts. Some things only add to it together with others, and then their number stands here too.",
        why: "It tells which work moves the percentage and which is for fun.",
        when: "When you want to come closer to 100% with little effort.",
    }
    DISTRICT = "District" {
        what: "The part of the world in which the place lies, by the name that the game shows for it.",
        why: "It is a word you know from the game's own screen, and easier to find than a position.",
        when: "When you want to know roughly where to go.",
    }
    DISTRICT_LINK = "Show its boundary" {
        what: "A click draws the boundary of this district on the map, and moves the map if it is not in view. The same click again takes the boundary away.",
        why: "You see where the district begins and ends, and what else lies in it.",
        when: "When a name says nothing to you, or you want to clear one district after the other.",
    }
    POSITION = "Position" {
        what: "Where the item is, in the two numbers with which the game itself counts places. For some items the game's files give no place.",
        why: "Tools and other maps use the same numbers.",
        when: "When a place has no district, or you want to compare it with another map.",
    }
    HOW_HIGH = "Height" {
        what: "Whether it lies on the ground, up on something, with a roof or a bridge over it, or below the water. It is told while the 3D view is there: the height comes from the game's files, and what stands around it from its world.",
        why: "You look up or down at once, and do not search the street below a ledge.",
        when: "When you stand at a place and see nothing there.",
    }
    OTHER_STARTS = "Or at" {
        what: "Other places at which the same thing can be begun just as well. The nearest ones are named, and the rest is counted.",
        why: "The map marks the one that is nearest to you, and another may lie better on your way.",
        when: "When the marked place does not suit you.",
    }
    BEGIN_THERE = "Begin there instead" {
        what: "A click lets this place stand for the item: its mark moves there, and the map goes with it. The place it had before is listed here in its stead, so another click brings it back.",
        why: "Routes and distances then count with the place that suits you.",
        when: "When this start lies on your way.",
    }
    ENDS = "Ends" {
        what: "Where it is over, and how far that is from the start in a straight line.",
        why: "You know where you will come out, and can plan the next thing from there.",
        when: "When you line up several things after each other.",
    }
    USEFUL_PLACES_LINK = "Show them all" {
        what: "A click moves the map until every one of the small dots is in view, together with the item.",
        why: "They can lie in another city, where you would have to look for them.",
        when: "When you want to see where they are before you decide which one to go to.",
    }
    USEFUL_PLACES = "Places that belong to it" {
        what: "How many places of this kind belong to the item. While the item is selected, the map shows them as small dots.",
        why: "You find a fitting place close to you without looking it up.",
        when: "When the item needs something that is found in many places, or puts something on the map.",
    }
    PLAYABLE_BY = "Playable by" {
        what: "The characters that can do this. With anybody else it does not start.",
        why: "You change to the right person before the trip and not after it.",
        when: "When a game has several people to play as.",
    }
    NEARBY = "Nearby" {
        what: "What else can be done now close to this place: the nearest one of each kind, seven at most. A number on a tile counts how many of the kind are close.",
        why: "You do several things on one trip.",
        when: "When you are going there anyway.",
    }

    NEAR_TILE = "Something close by" {
        what: "The nearest thing of its kind that you can do now around here. The pointer on it rings its mark on the map, and a click opens its card in place of this one.",
        why: "You see whether it is worth the few steps before you leave.",
        when: "When you have finished here and are not ready to drive away.",
    }

    // What can be done with it.
    TAKE_ME_THERE = "Take me there" {
        what: "Draws the way to this item along the roads of the map. A route that you already have is kept: the way leads here first and goes on with the route from here.",
        why: "You need not find the way yourself, and see how long it is.",
        when: "When you have made up your mind that this is next.",
    }
    NOTE = "Add a note" {
        what: "Opens a field for a note of your own on this item, or goes on with the one there is. The note is kept with the game, for every save, and never changes a save.",
        why: "You find it again on this card and under the pointer on the map.",
        when: "When you found out something that you want to remember for the next visit.",
    }
    NOTE_FIELD = "Your note" {
        what: "Your own words about this item. They are kept by themselves shortly after you stop typing. Empty the field to delete the note.",
        why: "The search over the list finds an item by its note too.",
        when: "When you want to write down a trick, a warning or what is still missing.",
    }
    HIDING = "How it is drawn on the map" {
        what: "Opens a small menu in which you make this one mark faded or invisible, or bring it back. It only changes the drawing: the save and what is counted as done stay as they are.",
        why: "It clears the map of what you do not care about, without hiding the whole category.",
        when: "When a mark is in the way of another one, or you never want to do the item.",
    }
    SHOWN = "Shown" {
        what: "Draws the mark like all the others. This takes back that it was faded or invisible.",
        why: "Routes lead to it again, and the list Hidden forgets it.",
        when: "When you want to see a mark again that you had hidden.",
    }
    FADED = "Faded" {
        what: "Draws the mark so pale that you can see through it. It can still be clicked. Routes leave it out.",
        why: "It is out of your way without being gone.",
        when: "When you want to come back to it later.",
        keys: "H",
    }
    INVISIBLE = "Invisible" {
        what: "Takes the mark off the map. The list Hidden keeps it, and brings it back with one click. Routes leave it out.",
        why: "The map shows only what you still care about.",
        when: "When you are sure that you do not want to do this one.",
        keys: "Shift+H",
    }
    ALL_HERE = "All items at this place" {
        what: "Switched on, the choice above is made for everything at this place at once. Switched off, it is made for the selected item alone.",
        why: "It saves you the same click for each of them.",
        when: "When a whole place is of no interest to you.",
    }
    MORE_MENU = "More" {
        what: "Opens a menu with what is needed only now and then: the item in the save editor, its position, and a command that opens the map here.",
        why: "It keeps the card small and still has everything.",
        when: "When none of the other buttons does what you are looking for.",
    }
    IN_EDITOR = "Find it in the save editor" {
        what: "Opens the save editor at the place in the save where this item is recorded. Opening it changes nothing.",
        why: "You see what the save really says about the item.",
        when: "When a mark on the map does not match what you remember.",
    }
    COPY_POSITION = "Copy its position" {
        what: "Puts the two numbers of the place on the clipboard, so that you can paste them somewhere else.",
        why: "It is exact, and quicker than reading the numbers off.",
        when: "When you tell somebody where it is, or use a tool that takes a position.",
    }
    COPY_COMMAND = "Copy the command for it" {
        what: "Puts a line for a terminal on the clipboard. Run there, it opens this map with this very item selected.",
        why: "It works like a bookmark that you can keep in a script or a note.",
        when: "When you come back to the same item often.",
    }
    CANNOT_MARK = "Why it cannot be marked" {
        what: "The reason why the program does not change this item in the save. The other things on the card work all the same.",
        why: "It is better not to write than to write something that the game does not understand.",
        when: "When you miss the button that marks an item as done.",
    }
    MORE_FACTS = "More about it" {
        what: "Unfolds the rest of this card: when, where and with what the item can be done, and what else you can do with it.",
        why: "The card opened small, so that you can see the way to your next stop.",
        when: "When you are nearly there and want to know what is waiting.",
    }

    // Marks in the save and by hand.
    COUNT_ONLY = "Only counted" {
        what: "The save keeps the number of these that are done, and not which ones. So nobody can tell for a single one how it stands, and the program does not guess.",
        why: "It explains why no mark of this kind turns green.",
        when: "When you want to know which ones you still need and the map does not say it.",
    }
    OWN_MARK = "Your own mark" {
        what: "The save says nothing about this item, so you can say it yourself. What you choose below is kept beside the game, and the save is not changed.",
        why: "The lists and the figures count with your answer from then on.",
        when: "When you remember that you did it, or know that you did not.",
    }
    NOT_KNOWN = "Not known" {
        what: "Takes your own mark away again. The item then counts neither as done nor as missing.",
        why: "A wrong mark is worse than none.",
        when: "When you are not sure, or clicked by mistake.",
    }
    OWN_DONE = "Mark it as done" {
        what: "Says that you have done it. The item is drawn as done and counted as done, at once and without a question. The save is not changed.",
        why: "Routes and lists no longer lead you there.",
        when: "Right after you did it in the game.",
    }
    OWN_MISSING = "Mark it as missing" {
        what: "Says that you have not done it yet. The item is counted as missing, at once and without a question. The save is not changed.",
        why: "It comes up in the lists of what is left, and routes can lead to it.",
        when: "When you were there and it is still waiting.",
    }
    MARK_DONE = "Mark done in the save" {
        what: "Notes that the save should say this item is done. Nothing is written yet: a bar over the map lists all such changes and writes them when you say so, with a copy of the old save.",
        why: "It repairs a save, or skips something that you do not want to do again.",
        when: "When you did it once and lost it with an older save, or want to get past it.",
    }
    MARK_NOT_DONE = "Mark not done in the save" {
        what: "Notes that the save should say this item is not done. Nothing is written yet: a bar over the map lists all such changes and writes them when you say so, with a copy of the old save.",
        why: "It corrects a save that counts something as done, without starting a new game.",
        when: "When you want to do something once more, or never did what the save says.",
    }
    WAITING_MARK = "A change that waits" {
        what: "You asked for this change, and it is not in the save yet. The bar over the map writes it, together with the others that wait.",
        why: "You can collect several changes and look at them before anything is written.",
        when: "When you wonder whether your click has changed the save already.",
    }
    TAKE_BACK = "Take it back" {
        what: "Forgets the change that you asked for. The save has not been touched, so nothing has to be repaired.",
        why: "A click by mistake costs you nothing.",
        when: "When you changed your mind before writing the save.",
    }
}
