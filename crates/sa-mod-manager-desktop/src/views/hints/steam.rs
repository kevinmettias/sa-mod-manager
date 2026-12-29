//! What is said about the Steam page.

hints! {
    GAME_AT_STEAM = "The game at Steam" {
        what: "The game as Steam knows it, with its number there and the build that is installed. A build is one version of the game, and its number changes with every update.",
        why: "The number of the build tells versions apart that look the same.",
        when: "When a mod asks for a certain version of the game, or somebody who helps you wants to know yours.",
    }
    READ_STEAM_FILES = "Read Steam's files again" {
        what: "Reads once more what Steam wrote on this computer about the game: hours, achievements, build and cloud. The files are only read, and Steam need not be running.",
        why: "Something that happened a moment ago shows here without a wait.",
        when: "When you unlocked an achievement or stopped playing just now and do not see it yet.",
    }
    ASK_STEAM_ONLINE = "Ask Steam online" {
        what: "Asks Steam over the internet how many play the game now, how many players have each achievement, and for the news and the entry in the store. Only the number of the game is sent, nothing about you. The answers are kept until you ask again.",
        why: "These things are not in the files on your computer.",
        when: "When you want to know which achievements are rare, or whether there was an update.",
    }
    STEAM_PROBLEM = "Something could not be read" {
        what: "A file of Steam or the record of the manager could not be read, or Steam did not answer online. What else stands on this page is right, or at least as it was at the last look.",
        why: "You know why a figure is missing and do not take it for a zero.",
        when: "Read Steam's files again after Steam has finished an update. If it stays, the words help to report it.",
    }
    NOT_AT_STEAM = "Not in a library of Steam" {
        what: "The folder of this game is in none of the libraries of Steam on this computer, so there are no hours, achievements or builds to show. The game may come from another shop or from a disc.",
        why: "Nothing is wrong: your mods, your saves and the figures under “Telemetry” work without Steam.",
        when: "If you did buy it at Steam, check that the open game folder is the one that Steam installed.",
    }

    PLAYED = "Played" {
        what: "How long you have played the game in all, as Steam counts it. The time in which only this manager was open is taken off, as Steam counts that as well.",
        why: "It is the honest figure for the hours you spent in the game.",
        when: "When you wonder where all the evenings went, or compare with others.",
    }
    TWO_WEEKS = "In two weeks" {
        what: "How long you played in the last fourteen days, without the time in which only this manager was open.",
        why: "It shows whether you are in the middle of a playthrough or have moved on.",
        when: "When you come back to the game and wonder how long the break was.",
    }
    LAST_PLAYED = "Last played" {
        what: "How long ago the game itself ran for the last time. A start of this manager through Steam does not count.",
        why: "It tells how fresh your playthrough still is.",
        when: "Before you go on, to judge whether a look at your save and the checklist is worth it.",
    }
    STEAM_COUNTS = "Why Steam counts more" {
        what: "Steam also counts the time in which it started this manager and no game ran. The figure “Played” above leaves that time out, and this line says how much it was.",
        why: "You need not wonder why your library in Steam names more hours than this page.",
        when: "When you compare your hours with those that friends see at Steam.",
    }
    ACHIEVED = "Achievements" {
        what: "How many of the achievements of the game you have unlocked at Steam, and how many there are. An achievement is an award that stays with your account.",
        why: "It is a second measure of how far you are, beside the percentage of the game.",
        when: "When you hunt achievements. The list below says what is missing for each.",
    }
    PLAYERS_NOW = "Players now" {
        what: "How many people in the whole world had the game open when Steam was last asked. It is not renewed by itself.",
        why: "It shows how alive a game is, which matters most when it is played with others.",
        when: "Press “Ask Steam online” for a fresh number.",
    }
    SCREENSHOTS = "Screenshots" {
        what: "How many pictures of this game you took with Steam, by the list that Steam keeps on this computer.",
        why: "You find out that there are pictures you had forgotten.",
        when: "To see all of them, open the game in the library of Steam. “Your screenshots” under “On the web” shows only those that you uploaded.",
    }

    AWARDS = "Achievements" {
        what: "Every achievement of the game with what it asks for, how far your save is with it, when you unlocked it and how many players have it.",
        why: "You see what is still missing, thing by thing, which Steam itself does not tell.",
        when: "When you plan what to do next in the game, or hunt the last ones.",
    }
    AWARDS_BAR = "How many are unlocked" {
        what: "The share of the achievements that you have. The whole length means all of them.",
        why: "One glance tells how far you are.",
        when: "Whenever you come back to this page. The exact numbers stand on the choices below.",
    }
    NO_AWARDS = "Why the list is empty" {
        what: "Steam fetches the list of the achievements when it starts the game for the first time, and there is none on this computer. A game that has no achievements never gets one.",
        why: "You can tell a list that is still to come from a game that has none.",
        when: "Start the game once through Steam, and press “Read Steam's files again” at the top.",
    }
    AWARD_SEARCH = "Search the achievements" {
        what: "Shows only the achievements with these words in their name or description. Hidden ones that you do not have yet are not found, as that would give them away.",
        why: "It is quicker than going through the whole list.",
        when: "When you know a word of it, such as the name of a mission or a weapon.",
    }
    AWARDS_ALL = "All achievements" {
        what: "Lists every achievement, those you have and those you do not. The number says how many there are.",
        why: "You get the whole picture.",
        when: "When you look for a certain one and do not know whether you have it.",
    }
    AWARDS_TO_GET = "Achievements to get" {
        what: "Lists only what is not unlocked yet, with what is left to do for each. The number says how many.",
        why: "What you have already is out of the way.",
        when: "When you decide what to play for next.",
    }
    AWARDS_UNLOCKED = "Unlocked achievements" {
        what: "Lists only what you have already, with the day on which you got it.",
        why: "It is a small diary of your time in the game.",
        when: "When you want to look back, or check that a new one arrived.",
    }
    AWARD_ORDER = "Order of the achievements" {
        what: "In which order the list below stands: the nearest first, the ones that most players have, the rarest, or by name. The entry that is chosen is written on it.",
        why: "Each order answers another question about the same list.",
        when: "When the one you look for stands far down.",
    }
    ORDER_NEAREST = "Nearest first" {
        what: "Puts the achievement first of which the most is done already in your save. Those that you have stand at the end, the newest first.",
        why: "The next one is the one that takes the least.",
        when: "When you want to unlock something today.",
    }
    ORDER_EASIEST = "Most players have it" {
        what: "Puts the achievement first that the largest share of all players has. It needs the percentages from Steam, which “Ask Steam online” brings up to date.",
        why: "What most people have is mostly easy, or comes with the story.",
        when: "When you begin with the game and want the easy ones first.",
    }
    ORDER_RAREST = "Rarest first" {
        what: "Puts the achievement first that the fewest players have. It needs the percentages from Steam as well.",
        why: "You see which of yours are something special.",
        when: "When you look for a challenge, or want to show off.",
    }
    ORDER_BY_NAME = "By name" {
        what: "Puts the achievements in the order of the alphabet.",
        why: "It is the order in which a known name is found fastest.",
        when: "When you follow a guide that names them.",
    }

    AWARD = "An achievement" {
        what: "One award of the game, with its picture at Steam and what it asks for. A dim picture means that you do not have it yet.",
        why: "You can tell at a glance which ones are yours.",
        when: "Look at the lines below the name to see how far your save is with it.",
    }
    AWARD_HIDDEN = "A hidden achievement" {
        what: "The makers of the game keep its name and what it asks for secret until you have it, mostly because it tells something of the story.",
        why: "Nothing of the story is given away by accident.",
        when: "Play on and it often comes by itself. “Show it” tells it all the same.",
    }
    AWARD_SHOW = "Show it" {
        what: "Shows the name of this hidden achievement and what it asks for. It may tell something of the story. It stays readable until you close the manager or open another game.",
        why: "Some hidden ones have nothing to do with the story and are easy to miss.",
        when: "When you have finished the story, or do not mind knowing.",
    }
    AWARD_PROGRESS = "How far you are with it" {
        what: "The share that is done. “in this save” is counted by the manager in the save that is open, “as the game told Steam” is what the game itself reported. “not known” are things that the save has no word on.",
        why: "You see whether it is worth going for it now.",
        when: "When you choose the next one. A save from another playthrough can be further than Steam.",
    }
    AWARD_LEFT = "What is left for it" {
        what: "The things that this save still lacks, the first of them by name. “Any 3 of” means that not all of them are needed.",
        why: "You need not write a list yourself while you collect.",
        when: "Before you go looking. “Checklist” shows all of them, with where they are.",
    }
    AWARD_UNTOLD = "Why no progress is shown" {
        what: "The save does not hold what this achievement counts, for the reason that stands here. Steam still unlocks it when the time comes.",
        why: "You know that the manager did not forget it.",
        when: "Keep count yourself, or look at the page of the achievement on the web.",
    }
    AWARD_ALSO = "What it asks for besides" {
        what: "A condition that cannot be seen in a save, such as doing something in one go. The bar above does not count it.",
        why: "You are not surprised when everything is done and the achievement does not come.",
        when: "Read it before you begin, as it can cost you a whole attempt.",
    }
    AWARD_CHECKLIST = "Checklist" {
        what: "Opens the Completion page on what is left to do, with the groups of this achievement opened and all others folded in. A search or a choice you had made there is taken back.",
        why: "Every missing thing is listed with where it is.",
        when: "When you want to work through what is left, one after the other.",
    }
    AWARD_MAP = "Map" {
        what: "Opens the Map page and shows only what is left of the group that this achievement counts. All other marks are hidden until you choose them again there.",
        why: "Nothing else on the map distracts you.",
        when: "While you play and collect, on a second screen or in the small window.",
    }
    AWARD_DATE = "When you unlocked it" {
        what: "The day and the time at which Steam noted that you got it.",
        why: "You can find the session in which it happened.",
        when: "When you look back at a playthrough.",
    }
    AWARD_HAD_BY = "How many players have it" {
        what: "The share of all players of the game at Steam who have this achievement. Fewer than 5 of 100 count as rare, and the figure is then coloured.",
        why: "It is a good hint at how hard or how hidden it is.",
        when: "When you choose the next one. “Ask Steam online” brings the figures up to date.",
    }

    PLAY_MONTHS = "Hours played in each month" {
        what: "A bar for each month from the first session that is known until the last. The higher it is, the longer you played. The longest has its hours above it. Rest on any other for its own.",
        why: "You see when you were in the game and when it lay idle.",
        when: "When you want to look back on a playthrough.",
    }
    MONTH = "One month" {
        what: "How long the game ran in this month, on how many days, and how many achievements you unlocked in it. A session past midnight counts for both of its days.",
        why: "It is the exact figure behind the height of the bar.",
        when: "When you want to know how much time a playthrough took.",
    }
    MONTHS_SUM = "All these months together" {
        what: "The time of all sessions that Steam and the manager wrote down. What was played before they began to is only in the figure “Played” above.",
        why: "It explains why the two figures are not the same.",
        when: "When you compare it with your hours at Steam.",
    }
    MONTHS_HOURS = "Hours of the bars" {
        what: "How many hours the lines across the chart stand for. The lines are closer or wider apart, so that the longest month fits.",
        why: "You can read a bar without pointing at it.",
        when: "When you compare two months.",
    }
    MONTHS_NAMES = "Months below the bars" {
        what: "The month of the bar above. The year stands at its first month. Where there is no room for all names, some are left out.",
        why: "You find your way in a chart of several years.",
        when: "When you look for a certain time.",
    }

    SESSIONS = "Sessions" {
        what: "Each time the game ran, the last one first: when, how long, what you got done and unlocked, and with which profile. Times when only the manager was open are not in it, nor those of less than a minute.",
        why: "It is a diary that you did not have to write.",
        when: "When you want to know when a certain thing happened, or with which mods you played.",
    }
    SESSION = "One session" {
        what: "One time from the start of the game to its end, and what your saves tell of it. The green figure counts the items that got done. A click unfolds the rest: each thing, the achievements and the mods.",
        why: "Good evenings and crashes are told apart at a glance.",
        when: "When the game began to crash and you look for the day, and the mods, with which it started.",
    }
    BARE_SESSION = "A session without more" {
        what: "One time from the start of the game to its end. No save was written in it that is still here, no achievement was unlocked, and nobody noted the mods.",
        why: "It still counts as time that you played.",
        when: "When you add up your hours. Start the game from here or with the prompt, and the next one says more.",
    }
    SESSION_AWARDS = "Unlocked in this session" {
        what: "The achievements that Steam gave you between the start and the end of this session, by their names.",
        why: "It ties an achievement to the evening on which you earned it.",
        when: "When you wonder how long something took you.",
    }
    SESSION_MODS = "Mods of this session" {
        what: "The mods that the profile had switched on when the game started. Of a long list the first ones are named. A mod that you have removed since stands here by its short name.",
        why: "You can compare a session that went well with one that crashed.",
        when: "When the game fails and you want to know what was different before.",
    }
    CHANGES = "What changed" {
        what: "What the manager noticed about the game at Steam from one look to the next: achievements, new builds, figures that the game reports, and screenshots.",
        why: "You see when an update came, which is often when mods stop working.",
        when: "When something broke without your doing. A new build on that day is the likely reason.",
    }
    CHANGE = "One change" {
        what: "What was different, with the time below it. “noticed” means that Steam gives no time for it: it is when the manager saw it, and it can have happened earlier.",
        why: "You can put it beside the sessions and crashes of the same day.",
        when: "Look for “Build” when mods stopped working all of a sudden.",
    }

    INSTALLED = "What is installed" {
        what: "What Steam says about the game on this computer: where it is, which build, how large, in which language, and what is in the cloud. Everything here is only read.",
        why: "It answers most of what a mod author asks when something does not work.",
        when: "When you report a problem, or look for the folder of the game.",
    }
    UPDATE_WAITING = "An update is waiting" {
        what: "Steam has another build of the game ready and puts it in at the next chance. An update replaces files of the game and can make mods stop working that were made for the old build.",
        why: "You are warned while you can still wait for new versions of your mods.",
        when: "Finish what you play, or look for updates of your mods first. When Steam updates is set in Steam itself.",
    }
    INSTALL_FOLDER = "Folder" {
        what: "The folder on your drive that Steam installed the game into.",
        why: "Guides for mods often begin with this folder.",
        when: "When you look for a file of the game, or want to see on which drive it is.",
    }
    INSTALL_BUILD = "Build" {
        what: "The number of the version that is installed. Steam gives a new one to every update.",
        why: "Two people with the same number have the same game, whatever its menu says.",
        when: "When a mod works for others and not for you: compare the numbers.",
    }
    INSTALL_NEWEST = "Newest build" {
        what: "The number of the version that everybody gets at Steam, as far as Steam on this computer knows. It is shown only when it is not the one that you have.",
        why: "It tells you that yours is an older one, or one from a special branch.",
        when: "Before you update. Mods for your build may not work with the newer one.",
    }
    INSTALL_BRANCH = "Branch" {
        what: "The makers of a game can offer other versions beside the usual one, such as a test version or an old one. This is the name of the one you chose. It is shown only when it is not the usual one.",
        why: "It explains why your game is not like that of others.",
        when: "When a guide tells you to choose a branch. That is done in Steam, in the properties of the game.",
    }
    INSTALL_SIZE = "Size" {
        what: "How much of your drive the game takes, as Steam counts it. What mods add is not in it.",
        why: "It is about what an isolated copy of the game needs as well.",
        when: "When the drive is nearly full.",
    }
    INSTALL_LANGUAGE = "Language" {
        what: "The language in which Steam installed the game.",
        why: "Some mods change texts and fit one language only.",
        when: "When texts of a mod are missing or show odd signs.",
    }
    INSTALL_UPDATES = "Updated" {
        what: "When Steam puts updates in: always, only when the game is started, or before all others. It is set in Steam, in the properties of the game.",
        why: "An update that waits until you start the game leaves your mods working for a while longer.",
        when: "When an update broke your mods and you do not want that again.",
    }
    INSTALL_OFFLINE = "Played offline" {
        what: "Time that you played without a connection to Steam and that is not in its count yet.",
        why: "It explains why your hours at Steam are fewer than you expect.",
        when: "It goes away by itself after Steam was online again.",
    }
    INSTALL_OPTIONS = "Started with" {
        what: "Extra words that Steam gives the game at its start, called launch options. You or a guide wrote them into the properties of the game in Steam.",
        why: "A forgotten one can change how the game starts, or keep the manager from being opened.",
        when: "When the game does something at the start that nobody else sees.",
    }
    INSTALL_EXTRAS = "Extra content" {
        what: "The additions to the game that Steam sells or gives away, also called DLC, and for each whether it is installed, yours but not installed, or not installed.",
        why: "Some mods need an addition, and some do not work with it.",
        when: "When a mod names one of them as a requirement.",
    }
    INSTALL_CLOUD = "Steam cloud" {
        what: "The files of the game that Steam keeps on its servers, mostly your saves: how many, how large, and when the newest was written.",
        why: "You know whether your saves would survive a broken drive.",
        when: "Before you install the game anew or change to another computer.",
    }
    INSTALL_GAP = "Not known" {
        what: "Something about the game that Steam's files on this computer do not tell, with the reason behind it. The other lines are right all the same.",
        why: "You know that it is Steam that does not say, and that the manager did not leave it out.",
        when: "When a figure or a list on this page is missing.",
    }

    ON_THE_WEB = "On the web" {
        what: "Pages about this game. A click opens one in your browser. The manager reads none of them, and the address names only the game.",
        why: "The right page is there without a search.",
        when: "When you want to read news, look up an achievement or see what an update changed.",
    }
    SITE_STEAM = "Steam" {
        what: "The pages of Steam itself: the store, the community, guides, news and what is yours there.",
        why: "They come from Steam or from its users, and most can be read without an account.",
        when: "When you look for a guide or for your own achievements and screenshots.",
    }
    SITE_STEAMDB = "SteamDB" {
        what: "A website that is not run by Steam and that writes down everything Steam makes public about a game, down to each build and file.",
        why: "It remembers what Steam itself no longer shows.",
        when: "When an update broke your mods and you want to know what it changed.",
    }
    SITE_STEAM_HUNTERS = "Steam Hunters" {
        what: "A website that is not run by Steam, made by people who collect achievements.",
        why: "It judges how hard each achievement is, which a share of players does not tell.",
        when: "When you want to get all achievements of the game.",
    }
    PAGE_ON_THE_WEB = "A page on the web" {
        what: "Opens this page about the game in your browser. The manager does not read it.",
        why: "You get there without a search.",
        when: "When you want to know more than this page tells.",
    }
    WEB_STORE = "Steam store" {
        what: "Opens the page on which the game is sold: what it is, what it costs, reviews and its extra content.",
        why: "What a computer needs for the game stands there too.",
        when: "When you want to show the game to a friend or look for an addition.",
    }
    WEB_COMMUNITY = "Steam community" {
        what: "Opens the place where players of this game talk, ask and show pictures.",
        why: "Somebody else mostly had your problem before.",
        when: "When you are stuck and want to ask or read what others did.",
    }
    WEB_GUIDES = "Steam guides" {
        what: "Opens the guides that players wrote for this game, for the story, for collecting and for achievements.",
        why: "Many of them have maps and pictures.",
        when: "When you do not get on, or want to do everything there is.",
    }
    WEB_NEWS = "Steam news" {
        what: "Opens the page with everything the makers of the game told: updates, sales and events.",
        why: "What an update changed is written there.",
        when: "After an update, before you look for a fault in your mods.",
    }
    WEB_ALL_PLAYERS = "Achievements of all players" {
        what: "Opens the list of the achievements with the share of all players who have each. Hidden ones may be told there.",
        why: "You see what is common and what is rare.",
        when: "When you want the same figures from Steam itself.",
    }
    WEB_YOUR_AWARDS = "Your achievements" {
        what: "Opens your own list of achievements at Steam. It shows yours only when you are signed in at Steam in the browser.",
        why: "It is what your friends see.",
        when: "When you want to be sure that Steam has noted a new one.",
    }
    WEB_YOUR_SCREENSHOTS = "Your screenshots" {
        what: "Opens the pictures of this game that you uploaded to Steam. It shows yours only when you are signed in at Steam in the browser.",
        why: "You can show or share them from there.",
        when: "When you look for a picture that you took and uploaded.",
    }
    WEB_DB = "SteamDB" {
        what: "Opens the page about the game at SteamDB, with its numbers, its builds and who made it.",
        why: "It is the starting point for everything that this site knows.",
        when: "When you look for something technical about the game.",
    }
    WEB_DB_PLAYERS = "SteamDB: players" {
        what: "Opens a chart of how many people played the game, day by day over many years.",
        why: "You see whether a game grows or is fading.",
        when: "When you are curious, or want to know when it was played the most.",
    }
    WEB_DB_PATCHES = "SteamDB: patches" {
        what: "Opens the list of all updates of the game with the number of each build and its day.",
        why: "It turns the number of your build into a date.",
        when: "When a mod names a date or a version and you want to know which build that is.",
    }
    WEB_DB_AWARDS = "SteamDB: achievements" {
        what: "Opens the list of the achievements with the names under which the game itself knows them. Hidden ones may be told there.",
        why: "Those names stand in logs and in tools.",
        when: "When a log names an achievement by such a name.",
    }
    WEB_DB_DEPOTS = "SteamDB: depots" {
        what: "Opens the list of the parts that Steam puts the game together from, called depots, with their sizes and versions.",
        why: "Those who go back to an older version of the game need these numbers.",
        when: "When a guide tells you to download an old depot.",
    }
    WEB_DB_EXTRAS = "SteamDB: extra content" {
        what: "Opens the list of every addition to the game, also of those that are no longer sold.",
        why: "It is more complete than the store.",
        when: "When a mod names an addition that you cannot find in the store.",
    }
    WEB_DB_HISTORY = "SteamDB: changes" {
        what: "Opens the list of every small change that was made to the entry of the game at Steam, with the time.",
        why: "It shows when something is being prepared, often before it is announced.",
        when: "When something changed at Steam and no news tells of it.",
    }
    WEB_HUNTERS_AWARDS = "Steam Hunters: achievements" {
        what: "Opens the achievements of the game with how hard each of them is held to be there.",
        why: "It says more about the effort than a share of players does.",
        when: "When you decide in which order to go for them.",
    }
    WEB_HUNTERS = "Steam Hunters" {
        what: "Opens the page about the game at Steam Hunters, with how long all its achievements take and who has them.",
        why: "You know what you let yourself in for.",
        when: "Before you set out to get every achievement.",
    }
    MAKER_NEWS = "News from its maker" {
        what: "The newest posts of the makers of the game at Steam. They come with “Ask Steam online” and are kept until you ask again. What magazines write is left out.",
        why: "An update that is announced here can break mods.",
        when: "When the game was updated, or when you have not played for a while.",
    }
    NEWS_ITEM = "A post of the makers" {
        what: "The title of one post, with its day below. A click opens the whole of it in your browser.",
        why: "You can see from its first words whether it is about an update.",
        when: "When its day is that on which your mods stopped working.",
    }
}
