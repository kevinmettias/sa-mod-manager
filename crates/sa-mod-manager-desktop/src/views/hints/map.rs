//! What is said about the map: what it shows, how it is moved, its lists and its routes.

hints! {
    // The buttons over the map.
    LIST_BESIDE = "List beside the map" {
        what: "Folds the list on the left away, so that the map has the whole width of the window, and brings it back. Ctrl+F brings it back too, ready for you to type what you search for.",
        why: "You see more of the map at once, above all in a small window.",
        when: "When you follow a route or look at the map as a whole and need no list.",
        keys: "L",
    }
    SESSIONS = "Your sessions" {
        what: "Opens a card about the last time you played: how long it was, what you did in it, and where on the map. Its arrows and bars lead to earlier times. A second click closes it.",
        why: "You see what an evening brought and where you stopped.",
        when: "When you come back after some days and want to know where you left off.",
        keys: "S",
    }
    SHARES = "Done in each district" {
        what: "Shades each district by how much of it is done, the brighter the more, with the numbers under its name. It counts what the list on the left shows. Turn it off to have only the markers again.",
        why: "One look tells which part of the map still has the most to find.",
        when: "When you collect things and want to choose the next district. Leave one category in the list to see only that.",
        keys: "D",
    }
    LAND_AREA = "Land area" {
        what: "Measures how much land the map has, and each of its cities and counties, in the place of the list. Pick some to add them up: they are compared with the rest. Water does not count, and neither do bridges and piers.",
        why: "You see how large the world is, and which part of it is city and which is countryside.",
        when: "When you wonder whether the three cities together are larger than all that lies between them.",
        keys: "A",
    }
    CLOSE_LAND = "Close the land area" {
        what: "Closes this card and takes the places you picked off the map. The markers are bright again.",
        why: "The map is about your markers again.",
        when: "When you have compared what you wanted to.",
        keys: "Esc",
    }
    LAND_SUM = "Size of the land" {
        what: "The land of everything that is picked, or of the whole map when nothing is. It is counted on the picture of the map, a few metres at a time, so it is right to about two parts in a hundred.",
        why: "One number for a whole city, or for several of them together.",
        when: "When you want to compare two games, or two parts of one.",
    }
    LAND_REST = "The rest of the land" {
        what: "All land that is not picked, and how large it is beside what is.",
        why: "Pick the cities and this is the countryside, without picking every county.",
        when: "When you compare one part of the map with everything else.",
    }
    LAND_ROW = "One of the places" {
        what: "A click adds this place to the sum or takes it out again. The bar shows its size beside the largest one. On the map a click on the ground does the same, and with Shift held it picks a single district.",
        why: "You put together exactly what you want to measure.",
        when: "When you want to know how large several places are together.",
    }
    LAND_PLACES = "This map" {
        what: "The cities and counties of the open map, the largest first, to pick and to add up.",
        why: "You see at once what the land of this game is made of.",
        when: "To measure a few places together, or to come back from your other games.",
    }
    LAND_OTHER_GAMES = "Your other games" {
        what: "How much land the other games on this computer have, beside this map or what you picked on it. Their maps are read one after the other the first time you look, which takes some seconds each.",
        why: "You see how large a world is beside one that you know well.",
        when: "Whenever you wonder which of your cities is the largest.",
    }
    LAND_SIDE_BY_SIDE = "Side by side" {
        what: "Places of this map or of another game stand next to each other at the same scale, each with its name and its size. Pick any island, district or city from the lists to add it, and click it again to take it away.",
        why: "A number in square kilometres says little about a shape. Side by side, an island of one game beside a district of another shows at once how far each reaches.",
        when: "When you want to compare one place of a game with a place of another.",
    }
    LAND_LAY = "Lay it over this map" {
        what: "Draws the outline of this land over the open map, both at the same scale. Behind its size stands how large it is beside what is named at the top: 24% of it, or 1.7 times as large. A click on the same line takes it away.",
        why: "A size in square kilometres says little. Beside streets that you know it says a lot.",
        when: "Click a game first: its cities then stand below it, and each can be laid over the map alone.",
    }
    LAID_LAND = "The land over this map" {
        what: "The land of another game at the scale of this map. It stays in the middle while you move and zoom the map beneath it.",
        why: "You can bring its coast to any place and see how far it reaches from there.",
        when: "Drag the map to compare it with one city after the other. Another click on its line in the list takes it away.",
    }
    FLIGHT = "3D view" {
        what: "The buildings, bridges and hills of the game itself in the place of the map, with your markers in it. Drag to go somewhere, hold the right button or Shift and drag to turn and lean, and use the wheel to come closer. T turns it on and off. The keys [ and ] move the time of day by an hour, and with Shift by three hours at once; W goes from clear to overcast and fog. Home turns north up again, and Page Up and Page Down lean the view toward the horizon and back up. G looks at the chosen place or the middle of the map from the street, low near the ground and toward the horizon.",
        why: "You see how high something lies, what stands around it, and how to get up there.",
        when: "When a marker is on a roof or below a bridge, or just to look at the city.",
    }
    COMPASS = "Turn north up" {
        what: "The red end of the needle points to the north. A click turns the view so that north is up again, as it is on the map. While the view goes along with you, another click lets it turn with you again.",
        why: "After some turns it is easy to lose the direction.",
        when: "Before you compare what you see with the map of the game. Q and E turn the view as well.",
    }
    LAND_ELSEWHERE = "Outside of these" {
        what: "Land that the game gives to none of the places in this list.",
        why: "The list adds up to all land with it.",
        when: "When you wonder why the places together are smaller than the map.",
    }
    LAND_OTHERS = "Take the others" {
        what: "Picks every place of the list that is not picked now, and lets go of those that are.",
        why: "From the cities you are at the countryside with one click, and back.",
        when: "When you have measured one half of the map and want the other half.",
    }
    LAND_CLEAR = "Clear" {
        what: "Lets go of every place, so that the size of the whole map is shown.",
        why: "You begin a new sum without unpicking one after the other.",
        when: "When you want to compare something else.",
    }
    ZOOM_IN = "Zoom in" {
        what: "Brings the middle of the map closer. The mouse wheel does the same where the pointer is, and so does a double click.",
        why: "Markers that share one bubble come apart, and streets and names can be read.",
        when: "When you want to see exactly where something lies.",
        keys: "+",
    }
    ZOOM_OUT = "Zoom out" {
        what: "Moves the map away, so that more of it is in view. The mouse wheel does the same where the pointer is.",
        why: "You see what lies around a place and how far it is to the next one.",
        when: "When you have looked at one place and want to go on to another.",
        keys: "-",
    }
    FOLLOW = "Go along with you" {
        what: "Keeps your place in the running game on the map while you walk and drive. In the 3D view the camera goes behind you and turns with you. It only reads where you are and changes nothing in the game. It stops as soon as you move the map yourself.",
        why: "The map shows what is around you without a hand on the mouse.",
        when: "While you play with the map on a second screen or beside the game.",
        keys: "F",
    }
    GO_TO_PLAYER = "Go to your place" {
        what: "Moves the map to your own mark, the blue dot in a ring. It stands where the open save has you.",
        why: "The distances in the lists count from there, so it is a good place to begin.",
        when: "When you have looked around on the map and want to see what is near you.",
    }
    GO_TO_PEOPLE = "Go to one of the people you play" {
        what: "Opens a short list of the people you can play in this game, with the area where each of them is. A click on one of them moves the map there.",
        why: "Some things can be done by only one of them, and each sets out from another place.",
        when: "When you plan what to do next, and with whom.",
    }
    GO_TO_PERSON = "Go to this person" {
        what: "Moves the map to this person and closes the list. The mark stands where your save has this person, or at home when the save does not tell.",
        why: "You see what is left near each of them before you switch in the game.",
        when: "When you want to know who is closest to what you are after.",
    }
    SATELLITE = "Satellite view" {
        what: "Shows the world of the game itself from above, with its houses, roads and trees, instead of the drawn map. Your markers, routes and areas stay where they are. The first time it is painted from the files of your game, which takes a little while.",
        why: "You recognise a place by what stands there: the roof with the ramp, the alley behind the shop.",
        when: "When you look for the way to something, or want to see how a part of the city is built.",
        keys: "V",
    }
    WHOLE_MAP = "Show the whole map" {
        what: "Moves the map back until all of the land is in view. To move it yourself, drag it with the mouse or use the arrow keys. A right click on the map sets a pin there or starts a route.",
        why: "It is the quickest way out of a place you zoomed into.",
        when: "When you have lost where you are on the map.",
        keys: "0",
    }
    DRAWN = "What is drawn on the map" {
        what: "Opens a list of what can be laid over the map, such as names, boundaries and closed areas, and of what the marks mean. From there the map can be saved as a picture too.",
        why: "You leave on the map only what helps you at the moment.",
        when: "When the map looks crowded, or you wonder what a colour or a mark means.",
    }

    // What is drawn on the map: the headings of that list, and its switches.
    OVER_THE_MAP = "Over the map" {
        what: "Layers that tell something about the ground itself, from your save or from the package of this game. Each has a switch of its own, and only those that this game has are listed.",
        why: "The ground tells you where it is safe, who holds it and where you have not been.",
        when: "When you want to know more about a part of the map than what lies in it.",
    }
    THE_MAP = "The map" {
        what: "How the map itself looks: its markers, its names and its colours. These switches change only this window, never the game or a save.",
        why: "Small changes make a crowded map much easier to read.",
        when: "When names, marks and streets get in the way of each other.",
    }
    MARKERS = "Markers" {
        what: "One of each kind of mark on this map, drawn as it is there. The sign tells the category of a thing, and the look of the mark tells how the thing stands in your save.",
        why: "You read the whole map at a glance once you know these few looks.",
        when: "When you open the map for the first time, or meet a mark you do not know.",
    }
    SAVE_PICTURE = "Save the map as a picture" {
        what: "Writes what you see now into a picture file, without markers and colours: the map as the game draws it, the satellite view, or the 3D view from where the camera stands. The buttons beside it are the sizes that it is sharp enough for.",
        why: "A picture can be printed, sent to somebody or kept open on another device.",
        when: "When you want the map or the city as a wallpaper, on paper or on your phone.",
    }
    PICTURE_SIZE = "Size of the picture" {
        what: "Asks where the picture goes and writes it there in this size, as a PNG or a smaller JPEG file, while you go on with something else. A file that is there already is replaced only when you agree.",
        why: "A large one keeps every street sharp, and a small one is easy to send.",
        when: "Take the smallest for a screen, and the largest for print or for zooming in.",
    }
    BOUNDARIES = "Boundaries of all districts" {
        what: "Draws a thin line around every district and a stronger one around every city or county. To see only some, hold Ctrl and click each of them on the map, and hold Shift as well to pick a whole city.",
        why: "You see to which district a place belongs, also near its edge.",
        when: "When a task asks for everything in one district, or you go from district to district.",
        keys: "B",
    }
    LIVE_PLACE = "Where you are while you play" {
        what: "Reads your place out of the running game several times a second and shows it on the map. The game is not changed in any way. Turned off, the map shows where your save has you.",
        why: "You find the way to a marker without guessing where you are.",
        when: "Leave it on while you play beside the map, and turn it off when you plan from your save.",
    }
    TURF = "Gang territory" {
        what: "Colours the ground of each gang as the open save has it. The lines below say how many territories each of them holds.",
        why: "You see on whose ground you are, and where yours ends.",
        when: "When you fight for territory, or want to know who is out for you in a street.",
    }
    TURF_ALL = "Territories" {
        what: "How many territories the game has. The coloured squares behind it say which gang holds how many of them in this save.",
        why: "It tells what the numbers beside it are out of.",
        when: "When you want to know how much of the city is still to be won.",
    }
    TURF_COUNT = "Territories of this gang" {
        what: "The colour that this gang has on the map, and how many territories it holds in the open save.",
        why: "The numbers tell which gang is strong and how much is left to take.",
        when: "Before you choose where to fight, and after a fight that you have saved.",
    }
    TURF_WAITS = "Cannot be won yet" {
        what: "At this point of the story no territory can change hands. Until then the colours of the gangs are pale, and the numbers beside them only say who holds how much.",
        why: "You do not waste time on a fight that brings nothing.",
        when: "When you wonder why you cannot take a territory: play on in the story first.",
    }
    UNEXPLORED = "Unexplored parts" {
        what: "Covers with blue what you have not been to yet, as the open save tells it. The line below says how much of it is left.",
        why: "Corners you have never seen stand out at once.",
        when: "When a task asks you to explore everything, or you want to see something new.",
    }
    UNSEEN_LEFT = "Not explored yet" {
        what: "The blue on the map lies over every part where you have never been, and this line says how much that is. The game keeps count of it, and the manager reads it from your save.",
        why: "You know how much is still to be seen before nothing is covered any more.",
        when: "After a long drive, once you have saved, to see what it uncovered.",
    }
    UNSEEN_NAMES = "Parts you have not seen" {
        what: "The names of the parts of the land where you have never been. They are named here as soon as only a few of them are left.",
        why: "You know where to go to uncover the rest of the map.",
        when: "When almost everything is explored and you look for the last gaps.",
    }
    CLOSED_SHOWN = "Closed and guarded areas" {
        what: "Tints the areas where the police hunts you at this point of the story, or where roads are barred. A word on each of them says until when.",
        why: "You do not drive into trouble on the way to a marker.",
        when: "Early in the story, when much of the map is still closed.",
    }
    CLOSED_FOR_NOW = "Closed until the story opens it" {
        what: "Orange areas open later in the story. Until then the police hunts you there at once, or the roads into them are barred.",
        why: "You know that such an area is only a question of time.",
        when: "When something you want lies in orange: play on in the story and come back.",
    }
    ALWAYS_GUARDED = "Always guarded" {
        what: "Red areas stay dangerous to the end: who goes in is hunted at once, and nothing in the story changes that.",
        why: "You do not wait for something that never comes, and go in prepared.",
        when: "Before you fetch something from there: save first, and plan the way out.",
    }
    TAKE_CARE = "Take care: a wanted star or two, or somebody waits" {
        what: "Yellow areas can be entered at any time, but you get a wanted star or two there, or somebody in them is out for you.",
        why: "Nothing keeps you from going, and you are not surprised when it happens.",
        when: "When a marker or your way lies in yellow, to decide whether you go around it.",
    }
    THROUGH_CLOSED = "Routes into closed areas" {
        what: "A route leaves out what lies where the police hunts you now. With this on it leads there too. A route that is on the map takes these stops in at once, or lets them go again.",
        why: "You decide yourself whether something is worth the trouble.",
        when: "When you want to fetch something from a closed area before the story opens it.",
    }
    GROUPED = "Group crowded markers" {
        what: "Places that would cover each other become one bubble with the number of items that are left there. A click on a bubble zooms in on it. Turned off, each place keeps its own mark.",
        why: "The map stays clear from afar, and nothing is hidden behind something else.",
        when: "Turn it off when you want to see every single place at once.",
    }
    NAMES = "Names of the districts" {
        what: "Writes the names of the cities and districts on the map. Each stands where it covers little, and is left out where there is no room for it. Turned off, only the places that you picked have their name.",
        why: "You find the place that the game or a guide speaks of.",
        when: "Turn it off when you know the map well and want to see only the markers.",
    }
    GAME_ICONS = "Icons of the game" {
        what: "Puts the marks that the game has on its own map on the markers here and in the lists. Turned off, there are the plain signs of the manager in the colour of each category.",
        why: "You recognise at once what you know from playing.",
        when: "Turn it off when some of the icons look too much alike.",
    }
    SMALL_MAP_SHOWN = "Small map when zoomed in" {
        what: "Shows all of the land once more in the lower left corner as soon as the large map is close, with a frame around the part you see. Click or drag in it to go somewhere else.",
        why: "However close you look, you still know which part of the land it is.",
        when: "When you go back and forth between places that lie far apart.",
        keys: "O",
    }
    DIMMED = "Dim the picture" {
        what: "Shows the map in duller colours, so that markers and names stand out from it. Only what you see here changes, not the map in the game.",
        why: "Marks are easier to find on a quiet ground.",
        when: "When the map of a game is so colourful that you overlook markers.",
    }
    SHOW_CHANGED = "Show what changed" {
        what: "Compares the open save with the one before it and marks on the map what was done and what opened up. A card in the corner lists it, and a note says so when nothing changed.",
        why: "You see what the last stretch of play brought, also what you did by chance.",
        when: "After you saved in the game, or when you open the map again after a break.",
    }

    // The marks in the legend.
    MARK_OPEN = "Can be done now" {
        what: "A bright mark with a white edge, or the icon of the game in full colour: this is left to do, and nothing in the story keeps you from it.",
        why: "These are the places worth going to today.",
        when: "When you look for what to do next.",
    }
    MARK_MISSING = "Missing" {
        what: "A bright mark stands for something that your save does not have yet. The package of this game does not tell when it can be done, so something else may have to come first.",
        why: "You see where something is left, and which parts of the map are finished.",
        when: "When you collect things and look for the next one.",
    }
    MARK_LATER = "Comes later" {
        what: "A smaller, hollow mark in dull colours: this is left to do, but something else has to come first. Point at such a mark on the map to see what that is.",
        why: "You do not go to a place where nothing happens yet.",
        when: "When a place seems to be empty in the game although it is on the map.",
    }
    MARK_IN_VAIN = "Better later" {
        what: "The same quiet mark for something that could be done now, but that the story takes back again later on. Point at it to see with which mission.",
        why: "It does not draw you to work that would be lost.",
        when: "When you wonder why something you can do is not shown in its bright colours.",
    }
    MARK_DONE = "Done" {
        what: "A small green spot, with a tick in it once you are close enough. Your save says that this is done.",
        why: "What is finished stays on the map but steps back behind what is left.",
        when: "When you want to be sure that you have been somewhere already.",
    }
    MARK_MISSED = "Missed for good" {
        what: "A mark that is struck through. The story went on, and this can no longer be done in this playthrough.",
        why: "You do not search for something that is gone, and know what a new game could still bring.",
        when: "When your percentage stops short of the full hundred.",
    }
    MARK_UNKNOWN = "Not recorded" {
        what: "A grey ring around the mark: your save does not tell whether this is done. In most cases you can tick it yourself in the checklist.",
        why: "You know that the manager is not sure here, and that you have to look yourself.",
        when: "When something you surely did is not shown as done.",
    }
    MARK_ENDING = "Its time ends" {
        what: "A yellow ring around the mark: this can be done only until a certain point of the story. The brighter the ring, the sooner that is. Point at the mark on the map to see what ends it.",
        why: "You do it in time and do not miss it for good.",
        when: "Before you begin the next mission, take a look for these rings.",
    }
    MARK_SHARED = "Several items at one place" {
        what: "The small figure at the corner of a mark says how many items are left at this very place. A click on the mark opens a card with all of them.",
        why: "One trip can bring several things at once.",
        when: "When you choose where a trip is worth the most.",
    }
    MARK_CROWD = "Several places close together" {
        what: "The figure in a bubble is the number of items left in it. Green in its ring is what is done, the other colours are the categories with the most left, and grey is all the rest. A click zooms in on it.",
        why: "The largest numbers show where you find the most in one go.",
        when: "When you look at the map from afar to choose where to go.",
    }
    MARK_WAITING = "Several, and all come later" {
        what: "A pale bubble with only a thin line around it: things are left there, but none of them can be done yet.",
        why: "You can leave these parts of the map for later without missing anything.",
        when: "When you wonder why some bubbles are fainter than others.",
    }

    // What is painted on the map itself.
    DISTRICT_NAME = "City or district" {
        what: "The name that the game has for this part of the map. A click draws its boundary, brings all of it into view and says how much is done there. A second click takes the boundary away.",
        why: "You see at once where the district ends and what is still missing in it.",
        when: "When you want to finish one part of the map. With Ctrl held you pick several of them.",
    }
    SHARES_SCALE = "Shades of the districts" {
        what: "The darkest green means that nothing is done in a district, the brightest that all of it is. The four steps between them are a quarter each. What is counted stands before the scale where there is room.",
        why: "You compare districts of every size without reading a single number.",
        when: "When you want to know how bright or dark a district really is.",
    }
    CLOSED_AREA = "Closed or guarded area" {
        what: "What is the matter with this area, and until when. Orange opens with the story, red stays guarded, and yellow means a little trouble.",
        why: "You know what waits for you before you drive in, and what ends it.",
        when: "When a marker lies in there, or your way leads through it.",
    }
    BARRED_ROAD = "Barred road" {
        what: "Here a barrier closes the road or the bridge as long as the area behind it is closed. It goes away by itself when the story opens that area.",
        why: "You do not follow a road that ends at a barrier.",
        when: "When you look for the way to another part of the land early in the story.",
    }
    NEXT_PLACE = "Next" {
        what: "The nearest place where something can be done now, among what the list on the left shows. Its mark has a blue ring. A click opens the card about it.",
        why: "You always have one good answer to the question where to go now.",
        when: "When you just want to play on and do not mind which thing comes first.",
    }
    PLAYER = "Where you are" {
        what: "The dot in a blue ring is you. While the game runs it moves along with you, and an arrow shows which way you look. Otherwise it stands where the open save has you. The people you do not play at the moment have a white dot.",
        why: "You see what is near, and the distances in the lists count from here.",
        when: "When you compare the map with what you see in the game.",
    }
    LANDING = "Where it ends" {
        what: "The small ring is the end of this one, such as the landing of a jump or the goal of a ride. The bow with the arrow leads there from its mark.",
        why: "You can look at the end before you start, and know which way to take it.",
        when: "When you line up for a jump, or plan where you will be after a ride.",
    }
    GIVER_NAME = "Name beside a mark" {
        what: "Who gives you what is left to do at this mark, or what you searched for. The name belongs to the mark next to it, and a click on that mark opens its card.",
        why: "You find a person without pointing at one mark after the other.",
        when: "When you want to go on with the missions of somebody.",
    }
    NEXT_TURN = "The next turn" {
        what: "While the game runs, this is where the planned way turns next, and how far it is until there. Below stand the next stop and how far away that is. It counts from your place in the running game.",
        why: "You can drive to a stop without looking for yourself on the map.",
        when: "While you play with the map on a second screen, or with the small window over the game.",
    }
    STOP_NUMBER = "Number of a stop" {
        what: "The place of this stop in your route, counted from its start. Bright plates are the next stops, and dark ones come later.",
        why: "You see in which order the route goes, also where its line crosses itself.",
        when: "When you want to know what comes after the next stop.",
    }
    ROUTE_LINE = "Your route" {
        what: "The way that is planned through all the stops that are left. With N you go on to the next stop, and with P back to the one before.",
        why: "You go from place to place without looking for the way yourself.",
        when: "When you collect many things in one go.",
    }
    START_ASKED = "Where the route starts" {
        what: "The saves of this game do not say where you are. Click the place on the map where you stand, and the route goes from there through all that is shown and missing.",
        why: "From another place another order would be shorter.",
        when: "Look at the map in the game first, then click the same place here.",
    }
    PICKED_PLACES = "Places you picked" {
        what: "How much is done in each place whose boundary you picked on the map, and in all of them together. It counts everything on this map there, whatever the list on the left hides.",
        why: "You know how much is left before a district is finished.",
        when: "While you work on one district. Click its name again to take the boundary away.",
    }
    NO_POSITIONS = "No positions for the markers" {
        what: "Neither the files of the game nor its package say where these things are, so the map stays empty and the list beside it has them all. The notes below the list say what is missing.",
        why: "You know that nothing went wrong while the map was read.",
        when: "When you see a map without a single mark on it.",
    }
    CHANGED_PLACE = "Changed here" {
        what: "A green tick: something was done here. A blue ring: something opened up here, or is further along, and then the ring is filled as far as that is. The marks go when you close the card in the corner.",
        why: "You see at once where on the map your last hours of play were.",
        when: "After a new save, or while you look at one of your sessions.",
    }
    OWN_PIN = "Your pin" {
        what: "A place that you marked yourself with a right click on the map. A click opens its card, where you change the name and the note, start a route here, or take the pin away.",
        why: "You find a place again that no list knows.",
        when: "When you want to come back here with a better car or more money.",
    }
    FURTHER_PLACE = "Another place for the same" {
        what: "What you selected can be begun here as well, and doing it at one of these places is enough. A click takes this place instead of the nearest one.",
        why: "You can begin where you pass by anyway.",
        when: "When another place fits your way better than the one that was chosen for you.",
    }
    USEFUL_PLACE = "Useful for what you selected" {
        what: "A small dot at a place that helps with the item you selected, such as a house to break into. The dots come with the item and go when you select something else. A click on one does nothing.",
        why: "You see where to go for it without searching the whole city.",
        when: "While you do a job that needs many places of the same kind.",
    }

    // The card about what a save brought, and the one about a session.
    NEWS = "What changed" {
        what: "How much was done, went further or opened up between the earlier save and the one that is open now. The map marks each of these places, and the rows below name them.",
        why: "You need not remember what you did: the saves tell it.",
        when: "After every save, and when you come back to the game after a while.",
    }
    PICKED_UP = "Just picked up" {
        what: "The last thing that you did in the running game, how much of its kind you have now, and how much of all of it is in no save yet. It is read from the game, which is not changed by that.",
        why: "You see at once that it counted, and need not save first to find the next one.",
        when: "While you collect things with the map beside the game. Save now and then: until then it is lost when the game ends.",
    }
    PICKUP_NEXT = "The next one of its kind" {
        what: "The nearest of the same kind that is left, in a straight line from where you are. The arrow points there as on the map, with north at the top. A click shows it.",
        why: "You go from one to the next without looking for it.",
        when: "Right after you picked one up.",
    }
    UNFOLD_NEWS = "Show all of it" {
        what: "Opens the whole list of what was done, went further and opened up since the save, with a row for each.",
        why: "The note names only the last one.",
        when: "When several things came together, or you want to go through them.",
    }
    CLOSE_NEWS = "Close" {
        what: "Puts this card away, and the ticks and rings on the map with it. Your saves and the checklist stay as they are. To see it again, open the list of the button with the layers and click Show what changed.",
        why: "The map is free again for what is left to do.",
        when: "When you have seen what the last save brought.",
    }
    ALL_CHANGES = "Show them all" {
        what: "Moves the map so that every place in this list is in view at once. Nothing else changes.",
        why: "You see how far around the map your last hours led you.",
        when: "When some of the places lie outside of what the map shows now.",
    }
    CHANGES_DONE = "Done" {
        what: "What the newer save has done and the earlier one had not. On the map each of these places has a green tick.",
        why: "You can check that the game really counted what you did.",
        when: "Right after you collected something or finished a mission, and saved.",
    }
    CHANGES_FURTHER = "Further along" {
        what: "What is not done yet but has moved on. The figures at the right say how far it was and how far it is now, and the ring on the map is filled as far.",
        why: "Long tasks show that they move, even while none of them is finished.",
        when: "When you work on something that takes many steps, such as a row of deliveries.",
    }
    CHANGES_OPENED = "Can be done now" {
        what: "What had to wait before and is open now, because something else was done. On the map each of these places has a blue ring.",
        why: "New missions and places do not escape you.",
        when: "After a mission, when you look for what it brought with it.",
    }
    CHANGES_ELSEWHERE = "Not on the map" {
        what: "Things that changed as well but lie at no single place, such as a skill or a sum of money. A tick means that it is done, and a figure says how far it went.",
        why: "Nothing that your play brought is left out.",
        when: "When you miss something in the rows above.",
    }
    CHANGE_ELSEWHERE_ROW = "A change without a place" {
        what: "The line below the name is its category in the checklist. Figures at the right say how far it was and how far it is now, and a tick in front means that it is done.",
        why: "You see that what you train or earn counts too, not only places.",
        when: "After training, shopping or earning, to see what of it counted.",
    }
    SESSION = "One time you played" {
        what: "When you played and what it brought, worked out by comparing the save before with the last one of that time. The map marks where each thing happened, and the rows below name it all.",
        why: "Your saves become a diary that you did not have to write.",
        when: "When you want to know what you did on a certain day.",
    }
    SESSION_SUM = "What it brought" {
        what: "How long you played, how many things you finished, by how much the percentage of the game rose, and how many things went further without being finished.",
        why: "You see which evenings brought the most.",
        when: "When you compare one session with another.",
    }
    CLOSE_SESSION = "Close" {
        what: "Puts the card about your sessions away and shows the markers as before. Nothing is deleted, and the button with the clock opens the card again.",
        why: "The map is about what is left to do again.",
        when: "When you have seen enough of what is behind you.",
        keys: "S",
    }
    LATER_SESSION = "The session after it" {
        what: "Goes on to the next time you played, and the marks on the map change with it. It is off at the last one.",
        why: "You follow your playthrough evening by evening.",
        when: "When you went back in time and want to come forward again.",
        keys: "Page Down",
    }
    EARLIER_SESSION = "The session before it" {
        what: "Goes back to the time you played before this one, and the marks on the map change with it. It is off at the first one that is known.",
        why: "You find the evening on which something was done.",
        when: "When what you look for did not happen the last time you played.",
        keys: "Page Up",
    }
    SESSION_BAR = "Bar of a session" {
        what: "Each bar is one time you played, the last at the right, and the higher it is, the more was done. The one in the card has a line under it. Click a bar, or drag over them, to look at another one.",
        why: "Long and short evenings can be told apart at a glance.",
        when: "When you look for the session in which much was done.",
    }

    // The small map in the corner, and the map on other pages.
    SMALL_MAP = "Small map" {
        what: "All of the land, with a frame around the part that the large map shows, the places you look for as dots, your own mark and the route. Click a place to go there, drag the frame along, or turn the wheel to zoom.",
        why: "You cross the whole land with one click and never lose your way.",
        when: "When you have come close and the next place lies far away. The key O hides it.",
    }
    LAND_AROUND = "Around you" {
        what: "The map with your own mark and the places that the list on this page names. With a route planned it shows the way to the next stops instead, and it goes along with you while the game runs.",
        why: "You see where the next things are without leaving this page.",
        when: "Before you start to play, to choose where you go first.",
    }
    OPEN_MAP = "Open the map" {
        what: "Goes to the Map page, which has everything on it, with a list of all categories, a search and routes.",
        why: "There you can move the map, zoom in and choose what is shown.",
        when: "When this small map does not show what you look for.",
    }
    END_ROUTE = "Remove route" {
        what: "Takes the planned route off the map, here and on the Map page, without asking first. What you have done stays done, and you can plan a new route at any time.",
        why: "The map shows all the places near you again.",
        when: "When you are done with it, or want to do something else first.",
    }
    LAND_PICTURE = "Map of what is near" {
        what: "A click on a mark opens its card on the Map page, and a click anywhere else opens that page as it was. The map moves by itself, so that you and the places stay in view.",
        why: "From a name in the list to its place on the map it is one click.",
        when: "When you want to see more of a place that is named on this page.",
    }
    WAY_SIGN = "Next stop of your route" {
        what: "The number and the name of the next stop, how far it is and how long that takes, and below it the stop after that. A click opens the card of the next stop on the Map page.",
        why: "One look while you drive is enough to know where the way leads.",
        when: "While you follow a route and play beside this window.",
    }

    // What the map lacks, and what the user can add to it.
    ABOUT_MAP = "About this map" {
        what: "What is missing on this map and why, how you can add a picture or places of your own, and how you move markers that stand in the wrong place. A click opens and closes it.",
        why: "You learn whether something is missing in the map or only hidden by a filter.",
        when: "When a category has no markers, or markers stand beside the streets.",
    }
    MAP_NOTES = "Notes" {
        what: "What the manager could not find for this map, such as the places of a category, each with the reason. Nothing stands here when nothing is missing.",
        why: "You know which gaps are known and need not look for a mistake of yours.",
        when: "When something from the checklist does not appear on the map.",
    }
    MISPLACED = "Markers in the wrong place?" {
        what: "Here you show the manager where two or more markers belong, and it places all the others by them. The line below the buttons says how many you have placed.",
        why: "A map from a mod, or one that nobody has measured yet, becomes useful too.",
        when: "When all markers are off by the same amount, or none can be placed.",
    }
    PLACE_MARKERS = "Place markers" {
        what: "Turns placing on. Pick a marker in the list, then click where it belongs, and do the same with a second one far away from it. This is kept for this picture and changes neither the game nor a save.",
        why: "Two clicks can put a whole map right.",
        when: "When you know two places for sure, such as your first house and a harbour.",
    }
    STOP_PLACING = "Stop placing" {
        what: "Turns placing off, and a click on the map selects things again. What you have placed is kept already.",
        why: "You do not move a marker by accident.",
        when: "As soon as the markers stand where they belong.",
    }
    UNDO_PLACING = "Undo my changes" {
        what: "Forgets every marker that you placed on this picture, at once and without asking. The markers stand again where the package puts them. To get your own places back you have to click them anew.",
        why: "A wrong click does not spoil the map for good.",
        when: "When the markers stand worse than before.",
    }
    OWN_MAP_FILE = "File for a map of your own" {
        what: "A text file that you can create at this place. It names a picture and the places of items, as in the example below. The manager only reads it, and takes it in when the save is read again.",
        why: "You can fill the gaps of a map without waiting for a new package.",
        when: "When you have a map picture from elsewhere, or a list of places.",
    }
    NO_MAP_YET = "There is no map of this game yet" {
        what: "Neither a picture nor the place of anything was found for this game, so there is nothing to draw. The lines below say why.",
        why: "You know that nothing is broken, and what still works.",
        when: "When you expected a map here: the checklist has all there is to do.",
    }
    NO_PICTURE = "There is no map picture" {
        what: "The picture of the land could not be read from the game. The reason stands below where it is known, and the list on the left has everything all the same.",
        why: "You can go on with the list while the picture is missing.",
        when: "When the map stays empty: read the reason, it often names what helps.",
    }
    SEE_CHECKLIST = "See what is left in the checklist" {
        what: "Goes to the Completion page, which lists everything that counts in this game and what of it is done in your save.",
        why: "It has all that a map would show, only without the places.",
        when: "When you want to know what is left to do although there is no map.",
    }
    OWN_MAP = "A map of your own" {
        what: "You can supply a picture and places yourself, in a small text file. Point at the path below to see how such a file looks.",
        why: "A game that nobody has made a map for yet can still have one.",
        when: "When you have found a picture of the map and know where things are.",
    }

    // The window beside a game.
    MINIMIZED = "The game is minimized" {
        what: "The game left the screen because another window came to the front, as every game does that has the whole screen for itself. It is still running, and Back to the game brings it back. The line below says what keeps it on the screen.",
        why: "You learn that nothing crashed, and how game and map stay side by side.",
        when: "When the game vanishes each time you look at the map.",
    }
    CLOSE_MINIMIZED = "Close" {
        what: "Puts this note away for this game until the manager is opened anew. The game and its settings stay as they are.",
        why: "The page has its whole height again.",
        when: "When you have read it, or do not mind that the game goes to the taskbar.",
    }
    ON_A_PHONE = "Map on your phone" {
        what: "Opens the card that shows this map on a phone or tablet in your home network, with your place in the running game, what is left and the way to it. Nothing can be changed from there.",
        why: "You see where to go next without leaving a game that fills the only screen.",
        when: "While you play in full screen and collect things.",
    }
    PHONE_SWITCH = "Show the map on a phone" {
        what: "Opens a page of this PC in your home network, or closes it. Whoever is in the same network and has its address can see the map. It has a new address each time, and it closes with the manager.",
        why: "The phone needs no app for it: its browser opens the page.",
        when: "Before you start to play. Windows may ask once whether the manager can be reached in private networks.",
    }
    PHONE_ADDRESS = "The address for your phone" {
        what: "The address of the page in your home network. The phone has to be in the same network, as a rule in the same Wi-Fi. A click copies it.",
        why: "It works where the camera cannot read the code.",
        when: "When you type it into the browser of the phone, or send it there.",
    }
    PHONE_CODE = "The address as a code" {
        what: "Holds the same address for the camera of your phone. Point the camera at it and tap on the link that it shows.",
        why: "You need not type anything.",
        when: "Each time you switch the map on, as the address is a new one.",
    }
    PHONE_LOOKS = "Whether a phone looks" {
        what: "Says whether a phone has asked for the map in the last seconds.",
        why: "You see whether the phone reached this PC.",
        when: "When nothing appears on the phone.",
    }
    CLOSE_PHONE = "Close this card" {
        what: "Closes the card. The map stays on the phone for as long as the switch is on.",
        why: "The map of this window is free again.",
        when: "When the phone shows the map.",
    }
    WHOLE_WINDOW = "Back to the whole window" {
        what: "Makes the manager as large as it was before, with all pages and the menu at the side. The page that you had open is there again.",
        why: "Everything that has no room in the small window is within reach.",
        when: "When you have finished playing, or want to change something in your mods.",
        keys: "Ctrl+B",
    }
    STAY_ABOVE = "Stay above the game" {
        what: "Keeps this small window in front of every other one, and is remembered. A game that has the whole screen for itself covers it all the same: let it run in a window or without a border.",
        why: "The map does not vanish behind the game with each click into it.",
        when: "While you play on one screen. Turn it off when the window is in your way.",
    }
    HOW_FAR = "How far this save is" {
        what: "The percentage that the game itself counts, read from the open save. For a game that keeps none it is the share of the checklist that is done.",
        why: "One figure tells how much of the game is behind you.",
        when: "After each save, to see whether what you did counted.",
    }
    SHOWN_SAVE = "The save that is shown" {
        what: "The name of the save from which this window takes its figures, the map and the list.",
        why: "You are sure that you look at your own progress and not at an older one.",
        when: "When the figures do not fit what you see in the game.",
    }
    HOW_FAR_BAR = "Progress of this save" {
        what: "The same as the percentage above it, as a bar: the coloured part is done, the rest is left.",
        why: "You need not read a number to see how far you are.",
        when: "When you only glance at this window while you play.",
    }
    NOTHING_NEAR = "Nothing to go to" {
        what: "Either all that has a known place is done, or it has to wait for the story. What has no place on the map can still be left.",
        why: "You know that the list is not broken when it stays empty.",
        when: "When this line appears: play on in the story, or open the whole checklist.",
    }
}
