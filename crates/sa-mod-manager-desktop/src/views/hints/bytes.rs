//! What the things on the Bytes page are, and when somebody wants them.

hints! {
    OPEN = "Open…" {
        what: "Opens any file and shows it byte by byte. Nothing in the file changes until you press Write.",
        why: "You see what is really in a file, whatever program it belongs to.",
        when: "When a save, a mod or a game file does something you cannot explain from the outside.",
    }
    OPEN_ONE = "Look into a file" {
        what: "Shows a file byte by byte, with what the bytes mean beside them.",
        why: "You see what is really in it, whatever program it belongs to, and can change it.",
        when: "When a save, a mod or a game file does something you cannot explain from the outside.",
    }
    OPENED_BEFORE = "Opened before" {
        what: "The files that you looked into last, the newest first. Click one to open it again.",
        why: "Your notes and lists of a file are kept, so you go on where you stopped.",
        when: "When you come back to a file.",
    }
    SAVES_OF_GAME = "Saves of the game" {
        what: "The newest saves in the folder of the game. Click one to see its bytes.",
        why: "You need not know where the game keeps them or what it calls their files.",
        when: "When you want to find out where a save keeps something. Your save is not changed until you press Write, and a copy of it is kept then.",
    }
    PROGRAMS_OF_GAME = "Programs of the game" {
        what: "The programs that start this game. Click one to see its bytes, its texts and its code.",
        why: "Many limits and texts of a game stand in its program.",
        when: "When a guide tells you a place in the program, or you want to know which code speaks of a file.",
    }
    A_FILE_TO_OPEN = "A file" {
        what: "Click it to open it on this page.",
        why: "Nothing in it changes until you press Write.",
        when: "When this is the file you want to look into.",
    }
    SEARCH_ANY = "A text, a value or bytes" {
        what: "What is looked for in the files. Choose at the left whether it is a text, a number or bytes in hex.",
        why: "The same number is stored in different ways, so the kind has to be known.",
        when: "Before you choose where to look.",
    }
    SEARCH_MANY = "Search many files at once" {
        what: "Looks for a text, a value or bytes in all mods of the game, or in every file of a folder, and lists the files that have it.",
        why: "You need not open them one by one.",
        when: "When you know what you look for, but not where it is.",
    }
    CLOSE = "Close" {
        what: "Closes the open file. When there are changes that are not written, you are asked what to do with them.",
        why: "It lets the file go and frees the memory it took here.",
        when: "When you are done with this file and do not want to open another one.",
    }
    MORE = "More" {
        what: "The things that are needed less often: a copy under another name, a comparison, going back, and other hex editors that are on this computer.",
        why: "They stay out of the way and are still two clicks away.",
        when: "When you want to keep the file as it is, or go on in another program.",
    }
    WRITE_COPY = "Write to a new file…" {
        what: "Saves the bytes with your changes under a new name. The file you opened stays as it is on the disk.",
        why: "You can try a change without any risk for the first file.",
        when: "Before a change you are not sure about, or to give the changed file to somebody.",
    }
    COMPARE = "Compare with another file…" {
        what: "Opens a second file beside this one and marks every byte that differs. The places are listed under Differences.",
        why: "Two saves from just before and just after one deed show where the game keeps it.",
        when: "When you look for the place of a value, or want to know what a mod changed in a file.",
    }
    CHANGE = "Change" {
        what: "For the part of the file that you marked: fill it, calculate with it, copy it as source text, save it, or put another file in its place.",
        why: "A thousand bytes are changed as quickly as one.",
        when: "After you marked something. The right mouse button on the bytes has the most used of it too.",
    }
    PART_FROM = "From" {
        what: "Where the part begins that you want to mark, in hex. Left empty it begins at the cursor.",
        why: "Long parts are hard to mark with the mouse.",
        when: "When you know the place from a guide or a table.",
    }
    PART_LENGTH = "Length" {
        what: "How many bytes are to be marked, as a plain number or in hex with 0x before it.",
        why: "A structure or a picture has a size that you often know.",
        when: "Together with the place where it begins.",
    }
    MARK_PART = "Mark it" {
        what: "Marks exactly the part that you typed.",
        why: "It is right to the byte.",
        when: "After you typed where it begins and how long it is.",
    }
    WHICH_CHANGE = "Which change" {
        what: "What is done to every marked byte. Add and Multiply work on whole numbers or real ones, the others on bytes and bits.",
        why: "Simple files hide what is in them with one of these, and the same change makes it readable.",
        when: "XOR and Add are the usual ones to try on a file that makes no sense.",
    }
    CHANGE_WITH = "With what" {
        what: "Bytes in hex, as 5A or 12 34, which are used again and again, or a value with its kind, as i32:100. For Add and Multiply it is a number, for the others how many bits or bytes.",
        why: "A key of several bytes works just as well as one byte.",
        when: "Before you press Change it.",
    }
    CHANGE_KIND = "Which numbers" {
        what: "What kind of number stands in the marked part, one behind the other.",
        why: "A thousand prices are raised at once, but only when each number is taken whole.",
        when: "With Add and Multiply. The marked part has to be as long as a whole number of them.",
    }
    CHANGE_MARKED = "Change it" {
        what: "Does the change to everything that is marked, as one step.",
        why: "Ctrl+Z takes it back as a whole, and the file on the disk stays as it is until you press Write.",
        when: "When the part and the change are right.",
    }
    COPY_AS = "Copy as" {
        what: "Copies the marked bytes in this form: as hex, as text, as a list for a program in C, Rust or Python, or as Base64.",
        why: "You can paste them right where you need them.",
        when: "When you write a program or a script, or want to send somebody a few bytes.",
    }
    SAVE_MARKED = "Save the marked part…" {
        what: "Writes only the marked bytes to a file of their own.",
        why: "A picture or a sound inside of a large file can be opened by itself then.",
        when: "When you found where something begins and ends.",
    }
    PUT_FILE = "Put a file in here…" {
        what: "Puts the content of another file over the bytes from the cursor on, or in between when that is switched on over the bytes.",
        why: "What you saved and changed elsewhere goes back to its place.",
        when: "Over the bytes only when it is as long as what stood there, or the file is broken behind it.",
    }
    APPLY_PATCH = "Apply a patch…" {
        what: "Changes the open file as a patch file says. BPS, IPS and lists of changed bytes are understood.",
        why: "People share changes to games as small patches, and not as whole files.",
        when: "When you downloaded a patch for exactly this file. You see what it changed before you press Write.",
    }
    WRITE_PATCH = "Write the changes as a patch…" {
        what: "Writes what you changed since you opened the file as a patch. The ending of its name says which kind: .bps, .vcdiff (as xdelta writes), .ips, .ips32 or .1337.",
        why: "Others can make the same change to their own file, and nothing of the game itself is in the patch.",
        when: "Before you press Write, as afterwards nothing is changed any more.",
    }
    TEXT_TABLE = "Read texts with a table…" {
        what: "Chooses a text table (.tbl) that says which bytes stand for which letters in this game. The text half, the search for text, typing and copying use it from then on.",
        why: "Many games have an alphabet of their own, and without its table their texts are only strange signs.",
        when: "When you know that a file has texts and see none. Tables for many games are on the internet, and `hex table` makes one from a text that you know.",
    }
    OTHER_LETTERS = "Look for it in other letters" {
        what: "Looks for a place where the letters are as far from each other as in your text, whatever bytes they have. When there is one, all texts of the file are read with that alphabet.",
        why: "One text that you know, such as a name that the game shows, makes all the others readable.",
        when: "When you know that a text is in the file and the search does not find it. Take one with at least five different small letters.",
    }
    NO_TEXT_TABLE = "Without the table" {
        what: "Reads the text half with the usual letters again.",
        why: "Most files have those.",
        when: "When you go on with a file from somewhere else.",
    }
    TAKE_BACK = "Take the last written edit back" {
        what: "Puts the file on the disk back to what it was before it was last written from here, and opens it again.",
        why: "A change that broke something is undone even after it was written.",
        when: "When the game does not take the changed file, or does something you did not want.",
    }
    WRITE = "Write" {
        what: "Writes your changes into the file. The file from before is kept, and a save gets the checksum that its new bytes need.",
        why: "The change counts for good, for every profile.",
        when: "When the bytes are as you want them and the game does not have the file open.",
    }
    KEEP_IN_PROFILE = "Keep in the profile" {
        what: "Leaves the file on the disk alone and keeps your changes in the active profile. They are put in when you play with that profile, and taken out again afterwards.",
        why: "The file of the game stays whole, and another profile knows nothing of the change.",
        when: "When you change a program or a data file of the game and want to be able to play without that too.",
    }
    UNDO = "Undo" {
        what: "Takes back the last change you typed here. It goes back step by step, as far as to the file as it was opened.",
        why: "You can try things without counting what you did.",
        when: "When a value turned out wrong, or you typed at the wrong place.",
        keys: "Ctrl+Z",
    }
    REDO = "Redo" {
        what: "Does again what Undo took back last.",
        why: "You can look at the bytes with and without a change.",
        when: "When you went back one step too far.",
        keys: "Ctrl+Y",
    }
    PUT_IN_BETWEEN = "Put in between" {
        what: "While this is on, typing puts new bytes in between and Delete takes bytes out, so the file gets longer or shorter. While it is off, typing writes over what is there.",
        why: "Texts and lists can grow, where the format allows it.",
        when: "Rarely: most game files count on every byte being at its place, so leave it off for saves and programs.",
        keys: "Insert",
    }
    GO_TO = "Go to a place" {
        what: "Jumps to the byte with this number, written in hex. A plus or minus sign before it counts from where you are, and 0n before it makes it a decimal number.",
        why: "Guides and other programs name places by their number, and this is how you get there.",
        when: "When somebody tells you that a value is at a certain place in the file.",
    }
    SEARCH_KIND = "What to search for" {
        what: "How the search reads what you type: as bytes, as text, as a number of a certain size, or as an expression.",
        why: "The same words or digits look different in a file for each kind.",
        when: "Before you search. Most amounts in games are whole numbers of 4 bytes, and speeds or health are real numbers.",
    }
    SEARCH = "Find in the file" {
        what: "What to look for. Bytes are written in hex with ?? for any byte, and for numbers two dots between them mean from one to the other.",
        why: "A value you can see in the game leads you to its place in the file.",
        when: "When you know a value, a name or a row of bytes and want to know where it is.",
        keys: "Ctrl+F",
    }
    FIND = "Find" {
        what: "Looks through the whole file and lists every place under Found. They are marked in the bytes too.",
        why: "You see at once whether something is there once or a hundred times.",
        when: "After you typed what to look for. F3 then goes from one place to the next.",
    }
    THE_BYTES = "The bytes of the file" {
        what: "Each line has the place, sixteen bytes in hex, and the same bytes as letters. Click one and type to change it, drag to mark several. A line under bytes shows that their meaning is known.",
        why: "It is the file as it is, with nothing left out and nothing explained away.",
        when: "Whenever the lists at the right bring you to a place and you want to see what is around it.",
    }
    VALUES = "Values" {
        what: "What the bytes at the cursor would be as numbers of every size, as a time or a colour. Type over one of them to change the bytes.",
        why: "You do not have to work out by hand what a few bytes mean.",
        when: "When you stand on a byte and wonder what it could be, or want to change a number.",
    }
    NAMED_PLACES = "Named places" {
        what: "The values of this save that the manager knows by name, with where each is and what it is now.",
        why: "You go to the money or the health without knowing its number.",
        when: "When you want to see how a known value is stored, or look for something next to it.",
    }
    FOUND = "Found" {
        what: "Every place that the last search found. Click one to go there.",
        why: "You can look at one after the other and see which is the right one.",
        when: "After a search with more than one place.",
    }
    CODE = "Code" {
        what: "The bytes from the cursor on, read as instructions for the processor, with the address each has when the program runs.",
        why: "You see what a program does at a place, and find the bytes that decide something.",
        when: "In a program or library, when a guide or a crash names an address.",
    }
    DIFFERENCES = "Differences" {
        what: "The places at which the other file has other bytes. Click one to go there.",
        why: "Of a large file only the few places are left that matter.",
        when: "After you compared this file with another one.",
    }
    TEMPLATE = "Template" {
        what: "Reads the whole file with a description of its format, and shows every field it finds as a tree. Descriptions of other hex editors work here as they are.",
        why: "A file that looks like noise becomes a list of names and values.",
        when: "When there is a template for this kind of file, or you wrote one yourself.",
    }
    NOTES = "Notes" {
        what: "Names that you give to places of this file. They are kept by the manager, not in the file, and are there again whenever you open it.",
        why: "What you found out once is not lost, and can be written out for other files like this one.",
        when: "As soon as you know what a place is, so that you do not have to find it a second time.",
    }
    TEXTS = "Texts" {
        what: "Every run of at least five readable letters in the file, with its place. Search them, and click one to go there.",
        why: "Names of files, error messages and hidden options show what a file has to do with.",
        when: "As a first look at a file you know nothing about.",
    }
    ROWS = "Table" {
        what: "Shows a list of equal records as a table: one row for each vehicle, weapon or person, and one column for each thing that is kept of it.",
        why: "Side by side it is soon clear which column is the colour, the ammunition or the place, and you can change it in the row that you want.",
        when: "When the bytes at the left repeat in rows. It works without any template, also for games that nobody has described.",
    }
    FIND_ROWS = "Find the list here" {
        what: "Looks around the cursor for records of the same length, finds out how long one is, and where the list begins and ends.",
        why: "You need not count bytes or guess lengths yourself.",
        when: "After you put the cursor into the middle of the list. The first and the last record tell less.",
    }
    RECORD_LENGTH = "Bytes in a record" {
        what: "How long one record is. The most likely length is chosen, and the others that fit stand beside it.",
        why: "A list can have a shorter list inside of each record, and then either length is right.",
        when: "When the rows of the table look as if they were cut at the wrong place, or a column changes its meaning from row to row.",
    }
    MOVE_ROWS = "Where the list begins" {
        what: "Lets the first record begin one or four bytes earlier or later. All rows move with it.",
        why: "Where a record begins cannot always be told, and the columns only make sense when it is right.",
        when: "When numbers look much too large, or a name begins in the middle.",
    }
    STRETCH_ROWS = "How many rows" {
        what: "Shows one or ten rows more, or one fewer.",
        why: "An empty record in the middle can end the list too early.",
        when: "When something is missing at the end, or the last rows are something else.",
    }
    ALL_COLUMNS = "All columns" {
        what: "Shows the columns too that are the same in every row.",
        why: "They tell nothing about the difference between two records, so they are left out at first.",
        when: "When you look for something that nobody has changed yet, such as empty room for a name.",
    }
    A_COLUMN = "A column" {
        what: "How many bytes behind the beginning of a record this stands, and what kind of value it most likely is.",
        why: "The kind is guessed from all rows together, which is surer than from one.",
        when: "When you write down what you found out about the list.",
    }
    A_RECORD = "A record" {
        what: "Where it begins. Click it to mark all of its bytes at the left.",
        why: "A whole record can be copied and put over another one, such as a car over another car.",
        when: "When you want to copy one thing of the list, or see all of its bytes.",
    }
    A_CELL = "A cell" {
        what: "What stands there in this record. Click it to mark its bytes at the left, and to type another value above the table.",
        why: "You change one thing of the list without counting bytes.",
        when: "When you know which column it is that you want to change.",
    }
    KNOWN_LISTS = "Known lists" {
        what: "The lists of this save that the manager has names for, with the number of their records. Choose one to see it as a table whose columns have names.",
        why: "Nothing has to be guessed or counted there, and you get from pickups to vehicles in one click.",
        when: "When the save is of a game whose saves are described here.",
    }
    COLUMN_NAME = "What stands in the column" {
        what: "A name for this column, such as model or health. Type it and press Enter. An empty one takes the name away.",
        why: "It stands above the column, and in every template that is written of the list.",
        when: "As soon as you know what the column holds. Change a value, load the save in the game, and see what happened.",
    }
    LIST_NAME = "What the list is of" {
        what: "A name for the whole list, such as cars or weapons.",
        why: "Under this name it is kept and found again.",
        when: "Before you keep the list.",
    }
    KEEP_LIST = "Keep the list" {
        what: "Keeps where the list is, how long its records are, and what you called its columns. It is then under Known lists whenever you open this file, and under Notes it can be written out as a template for other saves. The file itself is not changed.",
        why: "You describe a save bit by bit, and nothing you found out is lost. With the template two saves are compared by your names.",
        when: "When the table looks right, and again after you named another column.",
    }
    A_NOTED_LIST = "A list that you described" {
        what: "Click it to see it as a table.",
        why: "It is the quickest way back to what you found out.",
        when: "When you want to go on with it, or change a value in it.",
    }
    READ_COLUMN_AS = "Read the column as" {
        what: "Which kind of value stands in this column. A shorter kind makes several columns of it, and a longer one takes in the next. No byte is changed.",
        why: "The kind is a guess when nobody has described the list, and a wrong one shows numbers without sense.",
        when: "When a column shows bytes or strange numbers: try short numbers and real numbers.",
    }
    SAME_IN_ALL = "Same in all records" {
        what: "Puts the value that you clicked into this column of every record. Records that hold nothing but zeros are empty places in the list and stay empty. Undo takes all of it back at once.",
        why: "All cars whole or all weapons full is one click, and not one change for each.",
        when: "After you gave one record the value that all of them should have.",
    }
    TO_SPREADSHEET = "To a spreadsheet" {
        what: "Writes the table into a .csv file, which Excel, LibreOffice and Google Sheets open. Each line says where its record is.",
        why: "Many values are sorted, computed and filled in much faster there.",
        when: "When you want to change a long list, or to look through it in peace.",
    }
    FROM_SPREADSHEET = "From a spreadsheet" {
        what: "Reads such a .csv file again and takes over the values that are different now. Lines may be sorted or missing, but the first line and the column named at have to stay.",
        why: "Only what you changed is written, and Undo takes all of it back at once.",
        when: "After you changed the table there and saved it as .csv.",
    }
    FOLLOWING = "By value" {
        what: "Finds where a save keeps something, from what it was in two saves or more. Every usual kind of number is tried, also money that is kept in cents.",
        why: "You can change the money, the time or the ammunition in a save of a game that nobody has described yet.",
        when: "Make two saves between which only a few things change, and write down the value you see in the game each time.",
    }
    FOLLOW_HERE = "The value in this save" {
        what: "What the game showed when this save was made: 48594, 12.5, or a stretch such as 10..20. Write unknown when you do not know it.",
        why: "It is the first thing that a place has to have.",
        when: "Before you look, once for each file.",
    }
    FOLLOW_THERE = "The value in that save" {
        what: "What it was there, or how it went since the file above: up, down, same, changed, up:5, down:5.",
        why: "A value that the game only shows as a bar can still be found by whether it rose or fell.",
        when: "Before you look, once for each file.",
    }
    ADD_SAVE = "Another save" {
        what: "Chooses one or more saves of the same game, to be looked at together with the open one. They are only read.",
        why: "Each save with another value leaves fewer places.",
        when: "At least once, and again when many places are left.",
    }
    LEAVE_SAVE_OUT = "Leave this save out" {
        what: "Takes the file out of the list. The file itself stays as it is.",
        why: "One save in which the value was noted wrong leaves nothing at all.",
        when: "When nothing is found and you are not sure of one of them.",
    }
    FIND_PLACE = "Find its place" {
        what: "Goes through all files at once and lists the places that have in each what you wrote.",
        why: "Two saves with different values are often enough for just one place.",
        when: "When a value stands beside each file.",
    }
    A_FOLLOWED = "A place that fits" {
        what: "Where it is, what stands there in each file, and what kind of number it is. Click it to mark it at the left.",
        why: "Under Values you can type another number there, and Checksums keeps the save valid.",
        when: "When only one place or a few are left. Change one and see in the game whether it was the right one.",
    }
    INSIDE = "Files in it" {
        what: "Looks for whole files inside of this one: pictures, textures, sounds, films, fonts, programs, archives, and parts that are packed as in zlib or gzip.",
        why: "Many games put hundreds of files into one of their own. Here you see what is in it and take it out, also without a tool for that game.",
        when: "When you want a texture or a sound out of a file that no other program opens.",
    }
    SEARCH_INSIDE = "Search the files" {
        what: "Shows only the files with these words: dds, wav, 1024, DXT5, stereo.",
        why: "Take all out only takes what is in the list, so you get just the textures or just the sounds.",
        when: "When there are many files and you want one kind.",
    }
    AN_INNER_FILE = "A file in this file" {
        what: "Where it begins, what it is, and how large. Click it to mark its bytes at the left.",
        why: "Once it is marked, it can be taken out, or another file of the same length put in its place under Change.",
        when: "When you look for one certain picture or sound.",
    }
    INNER_PICTURE = "The chosen picture" {
        what: "The picture or texture that is marked, read out of the file without writing anything.",
        why: "You see which one it is before you take it out or put another in its place.",
        when: "Click the pictures of the list one after the other until you see the right one.",
    }
    TAKE_ONE_OUT = "Take this one out" {
        what: "Writes the marked file into a folder that you choose. Its name says where it came from. No file there is replaced.",
        why: "Other programs can open it then.",
        when: "After a click in the list marked the file that you want.",
    }
    OPEN_PACKED = "Open what is in it" {
        what: "Unpacks this part and opens it here like a file of its own. Write packs it again, puts it back in its place, corrects the lengths that the file keeps of it, and sets the checksum when you ticked one.",
        why: "Many saves are packed, and a value in them can only be found and changed in what is unpacked.",
        when: "When a save shows as one packed part. Find its checksum first, then open what is in it.",
    }
    BACK_TO_WHOLE = "Back to the whole file" {
        what: "Opens the file again that this part was unpacked from.",
        why: "You see the part in its place, and can go on with what stands around it.",
        when: "After Write, or when you only wanted to look inside.",
    }
    TAKE_ALL_OUT = "Take all out" {
        what: "Writes every file of the list into a folder that you choose, each with its place in its name. No file there is replaced.",
        why: "You can look through them as pictures or listen to them, and find the one that you want.",
        when: "When you do not know yet which of them it is. Search first for fewer.",
    }
    STAYS_PACKED = "Leave them packed" {
        what: "Writes packed parts just as they stand in the file. Without the tick, what is in them is written.",
        why: "Only the packed part fits back into its place.",
        when: "When you want the bytes to put them into another file, and not to read them.",
    }
    OVERVIEW = "Overview" {
        what: "How much each part of the file says, as a graph, and which bytes it has most of.",
        why: "Packed or encrypted parts, tables and empty room are told apart at one glance.",
        when: "Before you search in a file: in a packed part nothing can be found or changed directly.",
    }
    WITHOUT_KEY = "Open without the key" {
        what: "Takes the key off and opens the file as it is below, like a file of its own. Write lays the key over it again, puts it back, and sets the checksum when you ticked one.",
        why: "Many games hide their saves this way. Below the key, texts and values can be found and changed as in any other save.",
        when: "When this page found a key. It was worked out from the file alone: where a save is empty, the key itself stands.",
    }
    CHECKSUMS = "Checksums" {
        what: "Short numbers that are computed from what is marked, or from the whole file. The same bytes always give the same number.",
        why: "Two files with the same checksum are the same, wherever they came from.",
        when: "When you want to check a download, or find out which checksum a save has at its end.",
    }
    HIGHEST_FIRST = "Highest byte first" {
        what: "Reads numbers with their highest byte in front, as older consoles store them. Computers have the lowest one first.",
        why: "Files that came from a console show the right numbers.",
        when: "When every number looks far too large, or a file was made for a console.",
    }
    NOTE_NAME = "A name for this place" {
        what: "How the note will be called. Another note with the same name in this file is replaced.",
        why: "The name also becomes the name of the field when you write the notes out.",
        when: "When the place you want to note is marked in the bytes.",
    }
    NOTE_KIND = "What it is" {
        what: "How the bytes are read: as a number of a certain size, as text, or as they are. Numbers have a length of their own, a text is as long as what you marked.",
        why: "The list then shows the value and not the bytes.",
        when: "Before you press Note. When you are not sure, look at Values first.",
    }
    NOTE_WORDS = "How you know" {
        what: "Any words you want to remember with the note. They are shown when you point at it, and go along when the notes are written out.",
        why: "In a month you will not know any more why you were so sure.",
        when: "When you tried something and saw what it does.",
    }
    NOTE_DOWN = "Note" {
        what: "Keeps the note for the place that is marked now. The file itself is not changed.",
        why: "The place is in the list from now on, with its value.",
        when: "When place, name and kind are right.",
    }
    WRITE_NOTES_OUT = "Write out" {
        what: "Writes all notes of this file to a new file: as a template for this and other hex editors, or as fields for the package of a game.",
        why: "What you found out in one save works for every other save of that game.",
        when: "When you have a few notes that would be of use for more than this one file.",
    }
    FORGET_NOTE = "Forget this note" {
        what: "Takes the note out of the list at once. The bytes stay as they are.",
        why: "The list keeps to what is true.",
        when: "When a place turned out to be something else.",
    }
    READ_AGAIN = "Read again" {
        what: "Goes through the file once more, with the changes you made since.",
        why: "The list and the graph show the file as it is now.",
        when: "After you changed something in the bytes.",
    }
    HOW_FULL = "How full it is" {
        what: "From left to right the whole file, and upwards how many of its 8 bits each byte really uses. Click the graph to go to that part.",
        why: "Near 8 a part is packed or encrypted, around 5 or 6 it is code or data, and near 0 it is empty.",
        when: "When you want to know where in the file the interesting parts are.",
    }
    MOST_BYTES = "The bytes it has most of" {
        what: "The eight most common bytes, with the share of the file that each takes. The longest bar is the most common one.",
        why: "Many zeros mean empty room or small numbers, and equal bars mean packed data.",
        when: "When you compare the formats of files, or wonder whether a file is encrypted.",
    }
    COMPUTE = "Compute" {
        what: "Computes all checksums of what is marked, or of the whole file while nothing is marked.",
        why: "You get every usual kind at once and need not know which one you were given.",
        when: "After you marked the part you want to check.",
    }
    OPEN_ELSEWHERE = "Open in another editor" {
        what: "Hands the file to another hex editor on this computer, at the place where you are when that editor can be told one. Changes that are not written stay here and do not go along.",
        why: "You can use what the other editor does best and come back afterwards.",
        when: "When you know your way around in that editor, or need something that is missing here.",
    }
    WRITE_THEM = "Write them" {
        what: "Writes your changes into the file first, as Write does, and then goes on with what you asked for.",
        why: "Nothing you typed is lost.",
        when: "When the changes are right and you only forgot to write them.",
    }
    LET_THEM_GO = "Let them go" {
        what: "Forgets the changes that are not written, and goes on. The file on the disk stays as it was. This cannot be undone.",
        why: "You are back at a file that is whole.",
        when: "When you only tried something and do not want to keep it.",
    }
    STAY = "Stay here" {
        what: "Keeps the file open with its changes, and nothing else happens.",
        why: "You can look at your changes once more.",
        when: "When you are not sure whether you want to keep them.",
    }
    WHERE_YOU_ARE = "Where you are" {
        what: "The place of the cursor in hex, and as a decimal number beside it, or how many bytes are marked.",
        why: "It is the number by which you, a guide or a script find this place again.",
        when: "When you want to tell somebody about a place, or write it down.",
    }
    READ_AS = "One way to read the bytes" {
        what: "What the bytes at the cursor would be, read in this way.",
        why: "The same bytes mean something else in each line, and mostly only one of them makes sense.",
        when: "When you look for the line whose value fits what you know from the game.",
    }
    VALUE_HERE = "A value at the cursor" {
        what: "The bytes here, read as this kind of value. Type another one and press Enter, and the bytes are changed to match. Write then puts them into the file.",
        why: "You change a number as a number, and the bytes follow.",
        when: "When the value in this line is the one that makes sense at this place.",
    }
    SEARCH_FIELDS = "Search the fields" {
        what: "Shows only the fields whose name or value has these letters in it, each with what it is in. Large and small letters are the same.",
        why: "A template can find a hundred thousand fields, such as every text of a game.",
        when: "When you know a text, a number or a name and want to find or change it.",
    }
    SEARCH_NAMED = "Search the named places" {
        what: "Shows only the places whose name or description has these letters in it.",
        why: "A save has thousands of named places, and this leaves a handful.",
        when: "When you know what a value is about, such as money or time.",
    }
    A_NAMED_PLACE = "A named place" {
        what: "The place, the name and the value now. Click it to mark its bytes at the left.",
        why: "You see how the value is stored and what stands next to it.",
        when: "When you want to change this value byte by byte, or look around it.",
    }
    FIND_IN_MODS = "Find in all mods" {
        what: "Looks for what you typed in every file of every mod of this game, switched on or not. Nothing is changed.",
        why: "It tells which mod has a text, a value or a piece of code in it.",
        when: "When you see something in the game and want to know which mod it is from.",
    }
    FIND_IN_FOLDER = "In a folder…" {
        what: "Looks for what you typed in every file of a folder that you choose, and in the folders in it.",
        why: "You need not open one file after the other.",
        when: "When it is not in a mod, but in the game itself or in something you downloaded.",
    }
    STOP_FINDING = "Stop" {
        what: "Ends the search now, and shows what was found up to here.",
        why: "A large game has many gigabytes to look through.",
        when: "When you have seen enough or chose the wrong folder.",
    }
    A_FOUND_FILE = "A file that has it" {
        what: "The mod and the file, with the places below it. Click it to open the file at the first place.",
        why: "Up to 20 places of each file are listed.",
        when: "When you want to see what stands around it. The list stays while you go through the files.",
    }
    A_FOUND_PLACE = "A place that was found" {
        what: "The place and the bytes from there on. Click it to go there.",
        why: "The bytes behind a match often show at once whether it is the right one.",
        when: "When a search found several places.",
    }
    WHICH_CODE = "Which code uses this place" {
        what: "Looks through all code of this program for instructions that go to the byte at the cursor, read or write it, or have its address in them.",
        why: "A text or a number leads you to the part of the program that does something with it.",
        when: "Find a text of the game, put the cursor on its first letter, and press this. The line you click is where to go on.",
    }
    A_CODE_USE = "A use of the place" {
        what: "Where the instruction stands and what it does. Click it to go there and see the code around it.",
        why: "Most places are used only once or twice, so you are soon at the right one.",
        when: "After you asked which code uses a place.",
    }
    AN_INSTRUCTION = "An instruction" {
        what: "Its address and what it does. Click it to go to its bytes. A coloured one leads somewhere else, and a click follows it there.",
        why: "You can follow the program from one part to the next.",
        when: "When you want to know what happens at this place, or where it goes on.",
    }
    COPY_PATTERN = "Copy a pattern" {
        what: "Puts the bytes of the first instructions into the clipboard, with ?? for the parts that change from one version of the program to the next.",
        why: "The pattern finds the same place in another version, where the address is a different one.",
        when: "When you write a script or a patch that should not break with the next update.",
    }
    OTHER_FILE = "The other file" {
        what: "The name of the file that this one is compared with, and how many places differ.",
        why: "You always know what the marks in the bytes are measured against.",
        when: "When you compared more than one file and are not sure which one it is now.",
    }
    FOLLOW_SAVES = "Follow the game's saves" {
        what: "Waits for the next save that the game writes beside this one, or over it, opens it by itself, and shows what is different from the one before.",
        why: "Do one thing in the game and save, and you see at once where the save keeps it.",
        when: "While the game runs beside the manager. Open one of its saves first.",
    }
    FOLLOWED_FOLDER = "The saves are followed" {
        what: "The folder in which the next save is awaited. The manager only reads there, and keeps a copy of each save to compare the next one with.",
        why: "The game can write the same file again or a new one, and both are noticed.",
        when: "As long as this is shown. Changes that you have not written yet hold it up.",
    }
    CHANGE_ANYWAY = "These change anyway" {
        what: "Leaves the places out from now on that differ between the last two saves.",
        why: "Clocks and counters change in every save, often at hundreds of places. Without them only what you did is left.",
        when: "After a save before which you did nothing in the game. Once or twice is enough.",
    }
    SHOW_AGAIN = "Show them again" {
        what: "Shows all places again, also those that were left out.",
        why: "The place you look for may be among them, when something did happen before that save.",
        when: "When nothing is left although you did something.",
    }
    STOP_FOLLOWING = "Stop following" {
        what: "Waits for no more saves. The open one and the comparison stay as they are.",
        why: "The page does not change by itself any more.",
        when: "When you found what you looked for.",
    }
    TAKE_THIS = "Take this over" {
        what: "Puts what the other file has into this one, for the marked part only. Undo takes it back, and nothing is written before Write.",
        why: "You get one thing out of another save, such as the money or a garage, and keep everything else.",
        when: "After a click on a difference in the list, or after you marked a part yourself.",
    }
    TAKE_ALL = "Take all over" {
        what: "Puts everything that differs from the other file into this one, as one step that Undo takes back.",
        why: "Afterwards you can take single places back by hand, which is quicker when you want nearly all of it.",
        when: "When the other file is the right one but this is the place where it has to be.",
    }
    FIND_MOVES = "Find moved bytes" {
        what: "Looks for bytes that were put in or taken out, and not only for others at the same place.",
        why: "One byte that was put in moves all behind it, and without this everything after it would look different.",
        when: "When a file is longer or shorter than the other, as texts and lists are. It needs the whole of both in memory.",
    }
    FIND_CHECKSUM = "Find the checksum of the file" {
        what: "Tries 25 ways to compute a checksum with all usual places, and tells which one the file really has, where it stands and what it is computed of.",
        why: "Many games refuse a save whose checksum does not fit any more after a change.",
        when: "Before you change a save of a game that the manager does not know. For the known ones it is kept right anyway.",
    }
    KEEP_CHECKSUM = "Keep this checksum right" {
        what: "Computes this checksum anew each time the file is written, and puts it in its place as one more change that Undo takes back.",
        why: "The game loads the changed save as if it had written it itself.",
        when: "When a rule was found. Two that fit are rare; then compare with a second save, and only the right one stays.",
    }
    BY_NAMES = "By the names of a template" {
        what: "Reads both files with a template and lists the values that differ by their names, and not the bytes. The template is the one that you used last, one that fits, or one that you choose now.",
        why: "When a list in a save has grown, everything behind it stands elsewhere, and all of those bytes would count as different. By name only what really changed is told.",
        when: "With a save of which you have a template, your own or one of ImHex or 010 Editor.",
    }
    SEARCH_DIFFERENCES = "Search the values that differ" {
        what: "Lists only the values whose name has this in it, such as money or cars.",
        why: "Two saves that lie far apart differ in thousands of values.",
        when: "When you want to know what became of one thing.",
    }
    A_NAMED_DIFFERENCE = "A value that differs" {
        what: "The name that the template gives it, and what it is in both files. Click it to go there.",
        why: "You read what happened between two saves, and need not look up places.",
        when: "When you look for the one change that matters among many.",
    }
    A_DIFFERENCE = "A difference" {
        what: "Where the two files differ, the name of that place when it is known, and what stands there in both. The line above says which of the two comes first. Click it to go there.",
        why: "Named differences tell you what happened between two saves.",
        when: "When you look for the one change that matters among many.",
    }
    KNOWN_TEMPLATE = "A template that fits" {
        what: "This template says that it is for files that begin like this one. Click it to read the file with it. The file is not changed.",
        why: "You need not know which template belongs to which format.",
        when: "As the first thing to try with a file of an unknown kind.",
    }
    CHOOSE_TEMPLATE = "Template…" {
        what: "Chooses a template from a file. Those that end in .hexpat, .pat and .bt can be read.",
        why: "There are hundreds of them on the internet for all kinds of formats.",
        when: "When you downloaded a template or wrote one yourself.",
    }
    PICTURE = "Picture" {
        what: "Draws the bytes as dots, line below line. Every byte, or every few of them, is one dot.",
        why: "A texture, a height map or a table without a header is seen at once, and you can tell where one part of a file ends and the next begins.",
        when: "When you do not know what a part of a file is, or look for pictures in it.",
    }
    PICTURE_KIND = "What a dot is" {
        what: "How many bytes make one dot, and which colours they are.",
        why: "With the wrong kind a picture has stripes or strange colours, and with the right one it looks as it does in the game.",
        when: "Begin with one byte, find the width, and then try the kinds with colours.",
    }
    PICTURE_WIDTH = "Width" {
        what: "How many dots stand in one line. Pull it to the side or type a number.",
        why: "Only with the right width do the lines fit together. One dot too many makes the picture lean.",
        when: "When what you see leans or repeats itself. Textures are mostly 64, 128, 256 or 512 wide.",
    }
    PICTURE_FIND_WIDTH = "Find the width" {
        what: "Tries every width up to 2048 and takes the one at which each line is most like the one above it. When the bytes come in groups of two, three or four, it also takes a kind with so many.",
        why: "It spares you trying them by hand.",
        when: "When a part of the file looks like a picture that leans. Mark that part first, when there is more in the file.",
    }
    PICTURE_FROM = "Where it begins" {
        what: "The place in the file of the first dot, in hex. Pull it to the side to go byte by byte.",
        why: "Most pictures stand behind a head of some bytes. Begun one byte too early, all colours are wrong.",
        when: "When the shapes are right and the colours are not, or the picture is cut in two.",
    }
    PICTURE_SIZE = "Size of a dot" {
        what: "How large each dot is drawn, from one point to sixteen.",
        why: "Small pictures can be looked at closely.",
        when: "When the picture is small, or you want to hit one dot.",
    }
    PICTURE_PART = "Which part is drawn" {
        what: "Draws only the bytes that you marked, or the whole file again when nothing is marked.",
        why: "A picture that begins in the middle of a file has its lines right only when it is drawn from its first byte.",
        when: "After you marked the part, or typed where it begins.",
    }
    A_DOT = "A dot of the picture" {
        what: "The column, the row and the byte it is made of. Click it to go to that byte.",
        why: "You find the place in the file that belongs to what you see.",
        when: "When you see where something begins or ends.",
    }
    SCRIPT = "Script" {
        what: "Changes the file with a script written for 010 Editor: it computes over many bytes, repairs a header, or takes a part out into a file of its own.",
        why: "What takes hundreds of clicks by hand is done in one, the same way every time.",
        when: "When the same change is needed in many places, or somebody shared a script for it.",
    }
    KNOWN_SCRIPT = "A script on this computer" {
        what: "Runs this script over what you marked, or over the whole file when nothing is marked. The file on the disk stays as it is until you press Write.",
        why: "You see what it did before anything is written, and Ctrl+Z takes it back.",
        when: "When you know what the script is for.",
    }
    CHOOSE_SCRIPT = "Script…" {
        what: "Chooses a script from a file. Those that end in .1sc can be run, and templates that end in .bt.",
        why: "Many are shared on the internet. One gets only a copy of this file, and reaches nothing else on your computer.",
        when: "When you downloaded a script or wrote one yourself.",
    }
    SCRIPT_ANSWER = "Your answer" {
        what: "What the script asked. At first this is the answer that the script suggests itself.",
        why: "A key, a size or a text can be changed without changing the script.",
        when: "Type another answer, and run the script again.",
    }
    SCRIPT_AGAIN = "Run it again" {
        what: "Takes back what the script changed last, and runs it once more over the file as it was before.",
        why: "You can try answers until the result is right.",
        when: "After you typed another answer or marked another part.",
    }
    KEEP_MADE = "Write them to a folder…" {
        what: "Writes the files that the script made into a folder that you choose. A file that is there already is never replaced.",
        why: "A script cannot write anywhere on your computer by itself.",
        when: "When the script is one that takes something out of the file.",
    }
    TEMPLATE_AGAIN = "Read the file with it again" {
        what: "Reads the template and the bytes once more and shows the fields anew.",
        why: "You see what a change to the bytes or to the template does.",
        when: "While you write a template of your own, after each change to it.",
    }
    FOLD = "Fold or unfold" {
        what: "Shows or hides the fields that lie within this one.",
        why: "A long file stays easy to read when only the part you need is open.",
        when: "When you want to look into a group of fields, or are done with it.",
    }
    A_FIELD = "A field of the file" {
        what: "The name and the value that the template gives to these bytes. Click it to mark them at the left.",
        why: "You see which bytes belong to which value.",
        when: "When you want to change the value above the tree, or check whether the template is right.",
    }
    FIELD_CHOICE = "The names of the value" {
        what: "The template gives names to the values that this field can have. Choose one, and the bytes are changed to match.",
        why: "You need not know which number stands for what.",
        when: "When you want another of the known values here.",
    }
    SEARCH_TEXTS = "Search the texts" {
        what: "Shows only the texts that have these letters in them. Large and small letters are the same.",
        why: "Of thousands of texts the few remain that you care about.",
        when: "When you look for the name of a file, a mission or a message.",
    }
    A_TEXT = "A text in the file" {
        what: "Where it begins and what it says. Click it to mark its bytes at the left.",
        why: "What stands around a text often belongs to the same thing.",
        when: "When a text tells you that you are close to what you look for.",
    }
    A_NOTE = "A note" {
        what: "The place, the name you gave it, and the value there now. Click it to go there.",
        why: "You are back at a place you know with one click.",
        when: "When you opened a file again that you worked on before.",
    }
    A_CHECKSUM = "A checksum" {
        what: "The result of this way to compute a checksum. The name says which way it is, and the longer ones are safer against chance.",
        why: "A download is whole when this number and the one on its page are the same.",
        when: "When somebody gives you a checksum. Compare it with the line that has the same name.",
    }
    A_COMMON_BYTE = "One of the most common bytes" {
        what: "How often this byte is in the file, against the most common one, and its share of the whole file.",
        why: "The byte 00 at the top means empty room, FF often means nothing chosen, and 20 is the space in texts.",
        when: "When you want to tell a table of numbers from a text or from packed data.",
    }
    AS_PATTERN = "Notes as a pattern" {
        what: "Writes a new file in the pattern language, with a field for each note. The side Template can read other files with it at once.",
        why: "It reads every file of the same kind, and can grow into a full description.",
        when: "When you want to go on with the format here or in an editor that takes patterns.",
    }
    AS_TEMPLATE = "Notes as a binary template" {
        what: "Writes a new file in the template language with the ending .bt, with a field for each note.",
        why: "Editors that take such templates can use what you found.",
        when: "When you, or somebody you share it with, works with such an editor.",
    }
    AS_FIELDS = "Notes as fields of a save" {
        what: "Writes the notes as fields of a save layout, the file in which a package describes the saves of its game.",
        why: "Added to the package, the values have names in every save, here and in the save editor.",
        when: "When you found something in a save that the manager does not know yet.",
    }
}
