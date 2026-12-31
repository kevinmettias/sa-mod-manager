'use strict';

// The map on a phone. It asks the manager on the PC what there is and draws it. Nothing is
// sent but the question.

const INK = 'rgb(16, 20, 26)';
const GROUND = 'rgb(28, 34, 43)';
const DONE = 'rgb(66, 196, 133)';
const ACCENT = 'rgb(90, 169, 255)';

/** How soon it asks again while the player moves, while nobody does, and after no answer. */
const SOON = 250;
const SELDOM = 1500;
const AFTER_FAILURE = 2000;
const ANSWER_WITHIN = 5000;

/** From this many units on nobody walked or drove there. */
const JUMP = 150;

/** The longer side of a city, in the units that its places are counted in here. */
const SIDE = 4096;

/** A finger is this wide. */
const FINGER = 34;

const byId = (id) => document.getElementById(id);
const canvas = byId('map');
const pen = canvas.getContext('2d');

const city = { image: null, width: 0, height: 0 };
let places = null;
let way = null;
let now = null;
let icons = [];
const read = { picture: 0, places: 0, way: 0, icons: 0 };

/** Where the player is drawn. It goes to where they are without a jump. */
let mark = null;

/** The middle of the screen on the picture, in points of it, and how large one is. */
const view = { x: 0, y: 0, scale: 0, turned: 0 };
let isFollowed = true;
let isTurned = false;
let chosen = null;

// ---- What the user wants to see. It is kept on the phone.

const kept = {
  get(name, usual) {
    try {
      const value = localStorage.getItem(name);
      return value === null ? usual : JSON.parse(value);
    } catch (error) {
      return usual;
    }
  },
  set(name, value) {
    try {
      localStorage.setItem(name, JSON.stringify(value));
    } catch (error) {
      // A private window keeps nothing.
    }
  },
};

let wishes = { done: true, later: true, kinds: {} };

function isKindShown(kind) {
  const wish = wishes.kinds[kind.name];
  return wish === undefined ? kind.is_shown : wish;
}

function isShown(thing) {
  if (!isKindShown(places.kinds[thing.kind])) {
    return false;
  }
  return thing.state === 'open' || (thing.state === 'done' ? wishes.done || thing.is_unsaved : wishes.later);
}

function keepWishes() {
  kept.set('wishes ' + places.title, wishes);
  draw();
}

// ---- Asking the PC.

async function ask(name, kind) {
  const giveUp = new AbortController();
  const timer = setTimeout(() => giveUp.abort(), ANSWER_WITHIN);
  try {
    const answer = await fetch(name, { signal: giveUp.signal });
    if (!answer.ok) {
      throw new Error(String(answer.status));
    }
    return await answer[kind]();
  } finally {
    clearTimeout(timer);
  }
}

function picture(address) {
  return new Promise((resolve, reject) => {
    const image = new Image();
    image.onload = () => resolve(image);
    image.onerror = () => reject(new Error(address));
    image.src = address;
  });
}

async function takeNews(told) {
  if (told.icons !== read.icons || told.places !== read.places) {
    const fresh = await ask('places.json?' + told.places, 'json');
    const isOther = !places || places.title !== fresh.title;
    places = fresh;
    if (isOther) {
      wishes = Object.assign({ done: true, later: true, kinds: {} }, kept.get('wishes ' + places.title, {}));
      chosen = null;
      view.scale = 0;
    }
    document.title = places.title;
    prepareSigns(told.icons, told.icons !== read.icons);
    read.places = told.places;
    read.icons = told.icons;
    if (chosen) {
      chosen = places.marks.find((thing) => thing.name === chosen.name && thing.kind === chosen.kind && thing.at[0] === chosen.at[0]) || null;
    }
    showSheet();
  }
  if (told.picture !== read.picture) {
    const image = await picture('picture?' + told.picture);
    // The same city can come again with more points. What is in sight stays the same then.
    const share = SIDE / Math.max(image.naturalWidth, image.naturalHeight);
    const [width, height] = [image.naturalWidth * share, image.naturalHeight * share];
    const isOther = Math.hypot(city.width - width, city.height - height) > SIDE / 100 || !view.scale;
    city.image = image;
    city.width = width;
    city.height = height;
    read.picture = told.picture;
    if (isOther) {
      showWhole();
    }
  }
  if (told.way !== read.way) {
    way = await ask('way.json?' + told.way, 'json');
    read.way = told.way;
  }
}

function pause(length) {
  return new Promise((resolve) => setTimeout(resolve, length));
}

let wake = null;

function untilSeen() {
  if (!document.hidden) {
    return Promise.resolve();
  }
  return new Promise((resolve) => {
    wake = resolve;
  });
}

document.addEventListener('visibilitychange', () => {
  if (!document.hidden && wake) {
    wake();
    wake = null;
  }
});

async function listen() {
  let failures = 0;
  for (;;) {
    await untilSeen();
    try {
      const told = await ask('now.json', 'json');
      await takeNews(told);
      takePlace(told);
      failures = 0;
      showWords();
      draw();
      await pause(told.player && told.player.is_live ? SOON : SELDOM);
    } catch (error) {
      failures += 1;
      if (failures > 1) {
        say('The manager on the PC does not answer. Is its map still switched on for the phone? It has a new address each time.');
      }
      await pause(AFTER_FAILURE);
    }
  }
}

function takePlace(told) {
  const isFirst = !now || !now.player;
  now = told;
  if (!told.player) {
    mark = null;
    return;
  }
  const player = told.player;
  const isFar = mark && Math.hypot(mark.world[0] - player.world[0], mark.world[1] - player.world[1]) > JUMP;
  if (!mark || isFar) {
    mark = { at: player.at.slice(), world: player.world, turned: player.turned || 0 };
  }
  mark.world = player.world;
  if (isFirst && isFollowed && city.width) {
    view.scale = Math.max(view.scale, closeUp());
  }
}

// ---- The view.

/** Points of the screen for one of the picture, so that some streets around are in sight. */
function closeUp() {
  return (Math.min(innerWidth, innerHeight) / Math.max(city.width, city.height)) * 5;
}

function least() {
  return Math.min(innerWidth / city.width, innerHeight / city.height) * 0.9;
}

function showWhole() {
  view.x = city.width / 2;
  view.y = city.height / 2;
  view.scale = least();
  if (mark && isFollowed) {
    view.scale = closeUp();
  }
}

function keepInside() {
  view.scale = Math.min(Math.max(view.scale, least()), 12 * least() + 4);
  view.x = Math.min(Math.max(view.x, 0), city.width);
  view.y = Math.min(Math.max(view.y, 0), city.height);
}

function onScreen(at) {
  const x = (at[0] * city.width - view.x) * view.scale;
  const y = (at[1] * city.height - view.y) * view.scale;
  const cos = Math.cos(view.turned);
  const sin = Math.sin(view.turned);
  return [innerWidth / 2 + x * cos - y * sin, middle() + x * sin + y * cos];
}

/** The player stands lower when the map turns with them: what lies ahead is what counts. */
function middle() {
  return isTurned && isFollowed && mark ? innerHeight * 0.64 : innerHeight / 2;
}

/** How far a way on the screen goes on the picture. */
function onPicture(x, y) {
  const cos = Math.cos(-view.turned);
  const sin = Math.sin(-view.turned);
  return [(x * cos - y * sin) / view.scale, (x * sin + y * cos) / view.scale];
}

// ---- Signs.

let signs = [];

function prepareSigns(number, isNew) {
  if (isNew) {
    icons = [];
  }
  for (const one of [...places.kinds, ...places.marks]) {
    if (one.icon !== undefined && !icons[one.icon]) {
      const image = new Image();
      image.onload = () => {
        draw();
        showSheet();
      };
      image.src = 'icon/' + one.icon + '?' + number;
      icons[one.icon] = image;
    }
  }
  signs = places.kinds.map((kind) => ({
    icon: iconAt(kind.icon),
    letter: kind.sign.letter || '',
    shape: kind.sign.shape ? new Path2D(kind.sign.shape) : null,
    color: kind.color,
  }));
}

function iconAt(number) {
  return number === undefined ? null : icons[number];
}

function paintSign(on, sign, x, y, side, color) {
  on.fillStyle = color;
  if (sign.letter) {
    on.font = side.toFixed(1) + 'px system-ui, sans-serif';
    on.textAlign = 'center';
    on.textBaseline = 'middle';
    on.fillText(sign.letter, x, y + side * 0.06);
  } else if (sign.shape) {
    on.save();
    on.translate(x - side / 2, y - side / 2);
    on.scale(side / 24, side / 24);
    on.fill(sign.shape, 'evenodd');
    on.restore();
  }
}

function isThere(icon) {
  return Boolean(icon) && icon.complete && icon.naturalWidth > 0;
}

function paintIcon(on, icon, x, y, side) {
  const share = side / Math.max(icon.naturalWidth, icon.naturalHeight);
  const width = icon.naturalWidth * share;
  const height = icon.naturalHeight * share;
  on.drawImage(icon, x - width / 2, y - height / 2, width, height);
}

function disc(on, x, y, radius, color) {
  on.beginPath();
  on.arc(x, y, radius, 0, 2 * Math.PI);
  on.fillStyle = color;
  on.fill();
}

function paintMark(on, thing, x, y, radius) {
  const sign = signs[thing.kind];
  if (thing.state === 'done') {
    disc(on, x, y, radius * 0.62 + 1.5, INK);
    disc(on, x, y, radius * 0.62, DONE);
    return;
  }
  const isLater = thing.state === 'later';
  const icon = iconAt(thing.icon) || sign.icon;
  if (isThere(icon) && radius >= 7) {
    if (isLater) {
      disc(on, x, y, radius * 1.2, sign.color);
      disc(on, x, y, radius * 1.2 - 2, GROUND);
    }
    paintIcon(on, icon, x, y, radius * (isLater ? 1.75 : 2.5));
    return;
  }
  disc(on, x, y, radius + 1.5, INK);
  disc(on, x, y, radius, sign.color);
  if (isLater) {
    disc(on, x, y, radius - 2, GROUND);
  }
  if (radius >= 7) {
    paintSign(on, sign, x, y, radius * 1.3, isLater ? sign.color : INK);
  }
}

function radiusOfMarks() {
  return Math.min(Math.max(3 + (view.scale / least()) * 1.6, 4), 13);
}

// ---- Drawing.

let isAsked = false;
let drawnAt = 0;

function draw() {
  if (!isAsked) {
    isAsked = true;
    requestAnimationFrame(paint);
  }
}

/** Bring the mark nearer to where the player was seen. Says whether it is on its way. */
function goOn(seconds) {
  if (!mark || !now || !now.player) {
    return false;
  }
  const part = 1 - Math.exp(-7 * seconds);
  const wanted = now.player;
  const dx = wanted.at[0] - mark.at[0];
  const dy = wanted.at[1] - mark.at[1];
  mark.at[0] += dx * part;
  mark.at[1] += dy * part;
  let turn = 0;
  if (wanted.turned !== undefined) {
    turn = ((wanted.turned - mark.turned + 540) % 360) - 180;
    mark.turned = (mark.turned + turn * part + 360) % 360;
  }
  return Math.hypot(dx * city.width, dy * city.height) * view.scale > 0.3 || Math.abs(turn) > 0.5;
}

function lookAfterPlayer() {
  const isWith = isFollowed && mark;
  if (isWith) {
    view.x = mark.at[0] * city.width;
    view.y = mark.at[1] * city.height;
  }
  view.turned = isTurned && isWith ? (-mark.turned * Math.PI) / 180 : 0;
}

function paint(time) {
  isAsked = false;
  const seconds = Math.min((time - drawnAt) / 1000, 0.1);
  drawnAt = time;
  const dense = Math.min(window.devicePixelRatio || 1, 2.5);
  const width = Math.round(innerWidth * dense);
  const height = Math.round(innerHeight * dense);
  if (canvas.width !== width || canvas.height !== height) {
    canvas.width = width;
    canvas.height = height;
  }
  pen.setTransform(dense, 0, 0, dense, 0, 0);
  pen.clearRect(0, 0, innerWidth, innerHeight);
  if (!city.image) {
    return;
  }
  const isOnTheWay = goOn(seconds);
  lookAfterPlayer();
  keepInside();
  pen.save();
  pen.translate(innerWidth / 2, middle());
  pen.rotate(view.turned);
  pen.scale(view.scale, view.scale);
  pen.drawImage(city.image, -view.x, -view.y, city.width, city.height);
  pen.restore();
  paintWay();
  if (places) {
    paintMarks();
  }
  paintPlayer();
  paintArrow();
  if (isOnTheWay) {
    draw();
  }
}

function paintWay() {
  if (!way || way.line.length < 2) {
    return;
  }
  pen.lineCap = 'round';
  pen.lineJoin = 'round';
  for (const [color, width] of [[INK, 8], [ACCENT, 5]]) {
    pen.beginPath();
    way.line.forEach((point, index) => {
      const [x, y] = onScreen(point);
      if (index) {
        pen.lineTo(x, y);
      } else {
        pen.moveTo(x, y);
      }
    });
    pen.strokeStyle = color;
    pen.lineWidth = width;
    pen.stroke();
  }
}

function paintMarks() {
  const radius = radiusOfMarks();
  const order = { done: 0, later: 1, open: 2 };
  const seen = [];
  for (const thing of places.marks) {
    if (!isShown(thing)) {
      continue;
    }
    const [x, y] = onScreen(thing.at);
    if (x > -40 && y > -40 && x < innerWidth + 40 && y < innerHeight + 40) {
      seen.push([thing, x, y]);
    }
  }
  seen.sort((one, other) => order[one[0].state] - order[other[0].state]);
  for (const [thing, x, y] of seen) {
    paintMark(pen, thing, x, y, radius);
  }
  const target = chosen || nextThing();
  if (target) {
    const [x, y] = onScreen(target.at);
    pen.beginPath();
    pen.arc(x, y, Math.max(radius * 1.35, 11) + 4, 0, 2 * Math.PI);
    pen.strokeStyle = chosen ? 'white' : ACCENT;
    pen.lineWidth = 3;
    pen.stroke();
  }
}

function paintPlayer() {
  if (!mark) {
    return;
  }
  const [x, y] = onScreen(mark.at);
  const player = now.player;
  pen.save();
  pen.translate(x, y);
  if (player.turned === undefined || player.is_inside) {
    disc(pen, 0, 0, 11, INK);
    disc(pen, 0, 0, 9, 'white');
    disc(pen, 0, 0, 5.5, ACCENT);
  } else {
    pen.rotate((mark.turned * Math.PI) / 180 + view.turned);
    pen.beginPath();
    pen.moveTo(0, -17);
    pen.lineTo(12, 13);
    pen.lineTo(0, 7);
    pen.lineTo(-12, 13);
    pen.closePath();
    pen.fillStyle = 'white';
    pen.strokeStyle = INK;
    pen.lineWidth = 3;
    pen.lineJoin = 'round';
    pen.stroke();
    pen.fill();
  }
  pen.restore();
}

// ---- Where to go next.

function far(thing) {
  return now && now.player ? Math.hypot(thing.world[0] - now.player.world[0], thing.world[1] - now.player.world[1]) : null;
}

/** As the map on the PC says it. */
function inWords(length) {
  if (length === null || !places || !places.is_in_metres) {
    return '';
  }
  if (length < 9.5) {
    return length.toFixed(0) + ' m';
  }
  return length < 995 ? (Math.round(length / 10) * 10).toFixed(0) + ' m' : (length / 1000).toFixed(1) + ' km';
}

/** The stop of the route that is planned on the PC, else what is nearest of what is shown. */
function nextThing() {
  if (way) {
    return way;
  }
  if (!places || !now || !now.player) {
    return null;
  }
  let best = null;
  let shortest = Infinity;
  for (const thing of places.marks) {
    if (thing.state === 'open' && isShown(thing)) {
      const length = far(thing);
      if (length < shortest) {
        shortest = length;
        best = thing;
      }
    }
  }
  return best;
}

function paintArrow() {
  const target = chosen || nextThing();
  if (!target || !mark) {
    return;
  }
  const on = byId('arrow').getContext('2d');
  const angle = Math.atan2((target.at[1] - mark.at[1]) * city.height, (target.at[0] - mark.at[0]) * city.width) + Math.PI / 2 + view.turned;
  on.setTransform(2, 0, 0, 2, 44, 44);
  on.clearRect(-22, -22, 44, 44);
  const kind = target.kind === undefined || target.kind === null ? null : places.kinds[target.kind];
  disc(on, 0, 0, 21, GROUND);
  on.rotate(angle);
  on.beginPath();
  on.moveTo(0, -15);
  on.lineTo(10, 11);
  on.lineTo(0, 5.5);
  on.lineTo(-10, 11);
  on.closePath();
  on.fillStyle = kind ? kind.color : ACCENT;
  on.fill();
}

// ---- Words.

function set(element, text) {
  if (element.textContent !== text) {
    element.textContent = text;
  }
}

function say(text) {
  const notice = byId('notice');
  set(notice, text);
  notice.hidden = !text;
}

function showWords() {
  const target = chosen || nextThing();
  byId('next').hidden = !target || !now.player;
  if (target) {
    const kind = target.kind === undefined || target.kind === null ? null : places.kinds[target.kind];
    const stops = target === way ? (way.stops > 1 ? way.stops + ' stops of your route are left' : 'The last stop of your route') : '';
    set(byId('next-name'), target.name);
    set(byId('next-kind'), [kind && kind.name !== target.name ? kind.name : '', target.area || '', stops].filter(Boolean).join(' · '));
    const ahead = (target === way && way.distance) || inWords(far(target));
    set(byId('next-way'), ahead);
    canvas.setAttribute('aria-label', (places ? 'Map of ' + places.title : 'The map') + '. Next: ' + target.name + ', ' + ahead);
  } else if (places) {
    canvas.setAttribute('aria-label', 'Map of ' + places.title);
  }
  const card = byId('card');
  card.hidden = !chosen;
  if (chosen) {
    const kind = places.kinds[chosen.kind];
    const state = chosen.is_unsaved ? 'done, not saved yet' : { open: '', later: 'comes later', done: 'done' }[chosen.state];
    set(byId('card-name'), chosen.name);
    set(byId('card-way'), inWords(far(chosen)));
    set(byId('card-kind'), [kind.name, chosen.area || '', state].filter(Boolean).join(' · '));
    set(byId('card-hint'), chosen.hint || '');
    byId('card-hint').hidden = !chosen.hint;
  }
  const unsaved = byId('unsaved');
  unsaved.hidden = !now.unsaved;
  set(unsaved, now.unsaved === 1 ? '1 thing is not saved yet' : now.unsaved + ' things are not saved yet');
  if (!now.player) {
    say(places && places.marks.length ? 'Nobody knows where you are yet. The place comes with the running game.' : 'The map is not ready yet on the PC.');
  } else {
    say(now.player.is_live ? '' : 'The game does not run. This is where you saved last.');
  }
}

function showSheet() {
  if (!places || byId('sheet').hidden) {
    return;
  }
  set(byId('title'), places.title);
  byId('done').checked = wishes.done;
  byId('later').checked = wishes.later;
  const rows = places.kinds.map((kind, index) => {
    const row = document.createElement('label');
    row.className = 'row';
    const box = document.createElement('input');
    box.type = 'checkbox';
    box.checked = isKindShown(kind);
    box.addEventListener('change', () => {
      wishes.kinds[kind.name] = box.checked;
      keepWishes();
    });
    const tile = document.createElement('canvas');
    tile.width = 48;
    tile.height = 48;
    const on = tile.getContext('2d');
    on.scale(2, 2);
    if (isThere(signs[index].icon)) {
      paintIcon(on, signs[index].icon, 12, 12, 22);
    } else {
      disc(on, 12, 12, 11, kind.color);
      paintSign(on, signs[index], 12, 12, 14, INK);
    }
    const name = document.createElement('span');
    name.className = 'grow';
    name.textContent = kind.name;
    const count = document.createElement('span');
    count.className = 'count';
    count.textContent = kind.all ? kind.done + ' of ' + kind.all : '';
    row.append(box, tile, name, count);
    return row;
  });
  byId('list').replaceChildren(...rows);
}

// ---- Fingers.

const fingers = new Map();
let moved = 0;
let began = 0;
let lastTap = 0;

canvas.addEventListener('pointerdown', (event) => {
  // Tapping the map puts the kinds sheet away, so the map takes the whole screen.
  if (!byId('sheet').hidden) {
    if (history.state && history.state.sheet) {
      history.back();
    } else {
      openSheet(false);
    }
  }
  canvas.setPointerCapture(event.pointerId);
  if (!fingers.size) {
    moved = 0;
    began = event.timeStamp;
  }
  fingers.set(event.pointerId, [event.clientX, event.clientY]);
});

canvas.addEventListener('pointermove', (event) => {
  const before = fingers.get(event.pointerId);
  if (!before || !city.width) {
    return;
  }
  const after = [event.clientX, event.clientY];
  if (fingers.size === 1) {
    moved += Math.hypot(after[0] - before[0], after[1] - before[1]);
    if (moved > 8) {
      leavePlayer();
      const [x, y] = onPicture(after[0] - before[0], after[1] - before[1]);
      view.x -= x;
      view.y -= y;
    }
  } else {
    moved = Infinity;
    const other = [...fingers].find(([id]) => id !== event.pointerId)[1];
    const [wide, wider] = [before, after].map((point) => Math.max(Math.hypot(point[0] - other[0], point[1] - other[1]), 1));
    zoom(wider / wide, [(after[0] + other[0]) / 2, (after[1] + other[1]) / 2]);
  }
  fingers.set(event.pointerId, after);
  draw();
});

function lift(event) {
  const isTap = fingers.size === 1 && fingers.has(event.pointerId) && moved <= 8 && event.timeStamp - began < 500;
  fingers.delete(event.pointerId);
  if (isTap && event.type === 'pointerup') {
    tap(event);
  }
}

canvas.addEventListener('pointerup', lift);
canvas.addEventListener('pointercancel', lift);
canvas.addEventListener('wheel', (event) => {
  event.preventDefault();
  zoom(Math.exp(-event.deltaY / 400), [event.clientX, event.clientY]);
  draw();
}, { passive: false });

/** Closer or farther. What lies under the fingers stays there, or the player does. */
function zoom(factor, [x, y]) {
  const before = view.scale;
  view.scale *= factor;
  keepInside();
  if (isFollowed && mark) {
    return;
  }
  const [awayX, awayY] = onPicture(x - innerWidth / 2, y - innerHeight / 2);
  const part = view.scale / before - 1;
  view.x += awayX * part;
  view.y += awayY * part;
}

function leavePlayer() {
  if (isFollowed && mark) {
    // The middle of the map is another one now, and it no longer turns.
    const [x, y] = onPicture(0, innerHeight / 2 - middle());
    view.x += x;
    view.y += y;
  }
  isFollowed = false;
  byId('follow').setAttribute('aria-pressed', 'false');
}

function tap(event) {
  const isSecond = event.timeStamp - lastTap < 320;
  lastTap = event.timeStamp;
  if (!places) {
    return;
  }
  let best = null;
  let shortest = FINGER;
  for (const thing of places.marks) {
    if (!isShown(thing)) {
      continue;
    }
    const [x, y] = onScreen(thing.at);
    const length = Math.hypot(x - event.clientX, y - event.clientY);
    if (length < shortest) {
      shortest = length;
      best = thing;
    }
  }
  if (!best && isSecond) {
    zoom(2, [event.clientX, event.clientY]);
  }
  if (best !== chosen) {
    buzz(8);
  }
  chosen = best;
  if (now) {
    showWords();
  }
  draw();
}

/** A short touch of feedback where Android phones allow it. */
function buzz(millis) {
  if (navigator.vibrate) {
    navigator.vibrate(millis);
  }
}

function press(id, isOn) {
  byId(id).setAttribute('aria-pressed', String(isOn));
}

for (const [id, factor] of [['zoom-in', 1.5], ['zoom-out', 1 / 1.5]]) {
  byId(id).addEventListener('click', () => {
    zoom(factor, [innerWidth / 2, innerHeight / 2]);
    draw();
  });
}

byId('follow').addEventListener('click', () => {
  isFollowed = !isFollowed;
  press('follow', isFollowed);
  if (isFollowed && city.width) {
    view.scale = Math.max(view.scale, closeUp());
  }
  draw();
});

byId('turn').addEventListener('click', () => {
  isTurned = !isTurned;
  press('turn', isTurned);
  if (isTurned) {
    isFollowed = true;
    press('follow', true);
  }
  draw();
});

byId('next').addEventListener('click', () => {
  const target = chosen || nextThing();
  if (!target || !city.width) {
    return;
  }
  buzz(8);
  leavePlayer();
  view.x = target.at[0] * city.width;
  view.y = target.at[1] * city.height;
  view.scale = Math.max(view.scale, closeUp());
  draw();
});

function openSheet(isOpen) {
  const wasOpen = !byId('sheet').hidden;
  byId('sheet').hidden = !isOpen;
  byId('kinds').setAttribute('aria-expanded', String(isOpen));
  // The back gesture of the phone closes the sheet before it leaves the map.
  if (isOpen && !wasOpen) {
    try {
      history.pushState({ sheet: true }, '');
    } catch (error) {
      // A browser that keeps no history still opens the sheet.
    }
  }
  showSheet();
}

byId('kinds').addEventListener('click', () => openSheet(byId('sheet').hidden));
byId('close').addEventListener('click', () => {
  if (history.state && history.state.sheet) {
    history.back();
  } else {
    openSheet(false);
  }
});
addEventListener('popstate', () => openSheet(false));

for (const name of ['done', 'later']) {
  byId(name).addEventListener('change', (event) => {
    wishes[name] = event.target.checked;
    keepWishes();
  });
}

for (const [id, isOn] of [['all', true], ['none', false]]) {
  byId(id).addEventListener('click', () => {
    for (const kind of places ? places.kinds : []) {
      wishes.kinds[kind.name] = isOn;
    }
    keepWishes();
    showSheet();
  });
}

addEventListener('resize', draw);
listen();

// Keep the screen lit while the map is in front, where the browser allows it.
async function keepLit() {
  if (!('wakeLock' in navigator)) {
    return;
  }
  try {
    await navigator.wakeLock.request('screen');
    byId('screen-hint').hidden = true;
  } catch (error) {
    return;
  }
  document.addEventListener('visibilitychange', () => {
    if (document.visibilityState === 'visible') {
      keepLit();
    }
  });
}
keepLit();
