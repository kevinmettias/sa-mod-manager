'use strict';

// The shell of the phone app: it remembers the addresses of PCs it opened, reads the
// QR code that SA Mod Manager shows, and opens that page in this window. Nothing here
// talks to any server but the one of the PC that the user chose.

const RECENT_KEY = 'sa-map.recent';

const byId = (id) => document.getElementById(id);

function readRecent() {
  try {
    const value = JSON.parse(localStorage.getItem(RECENT_KEY) || '[]');
    return Array.isArray(value) ? value.filter((item) => item && typeof item.url === 'string').slice(0, 8) : [];
  } catch (error) {
    return [];
  }
}

function keepRecent(list) {
  try {
    localStorage.setItem(RECENT_KEY, JSON.stringify(list.slice(0, 8)));
  } catch (error) {
    // A private window keeps nothing.
  }
}

function say(text) {
  const notice = byId('error');
  notice.textContent = text || '';
  notice.hidden = !text;
}

/** A page of the manager on a PC: http and a host, with or without a port and a keyed path. */
function cleanAddress(text) {
  let value = (text || '').trim();
  if (!value) {
    return null;
  }
  if (!/^https?:\/\//i.test(value)) {
    value = 'http://' + value;
  }
  let url;
  try {
    url = new URL(value);
  } catch (error) {
    return null;
  }
  if (!/^https?:$/.test(url.protocol) || !url.hostname) {
    return null;
  }
  // The key in the path is the only part after the host: no files or games in between.
  const path = url.pathname.endsWith('/') ? url.pathname : url.pathname + '/';
  return { url: url.protocol + '//' + url.host + path, host: url.host };
}

function remember(entry) {
  const list = readRecent().filter((item) => item.url !== entry.url);
  list.unshift(entry);
  keepRecent(list);
}

function openEntry(entry) {
  remember(entry);
  // Leave the shell for the page of the PC; the back gesture returns to the shell.
  window.location.href = entry.url;
}

function drawRecent() {
  const list = readRecent();
  byId('recent').hidden = list.length === 0;
  const rows = list.map((entry) => {
    const row = document.createElement('div');
    row.className = 'recent';
    const text = document.createElement('div');
    text.className = 'grow';
    const host = document.createElement('b');
    host.textContent = entry.host;
    const path = document.createElement('span');
    path.textContent = new URL(entry.url).pathname;
    text.append(host, path);
    const open = document.createElement('button');
    open.type = 'button';
    open.textContent = 'Open';
    open.addEventListener('click', () => openEntry(entry));
    const remove = document.createElement('button');
    remove.type = 'button';
    remove.className = 'remove';
    remove.textContent = 'Forget';
    remove.setAttribute('aria-label', 'Forget ' + entry.host);
    remove.addEventListener('click', () => {
      keepRecent(readRecent().filter((item) => item.url !== entry.url));
      drawRecent();
    });
    row.append(text, open, remove);
    return row;
  });
  byId('list').replaceChildren(...rows);
}

byId('form').addEventListener('submit', (event) => {
  event.preventDefault();
  const entry = cleanAddress(byId('address').value);
  if (!entry) {
    say('That is not an address of a PC, such as 192.168.1.20:8080/AbCdEf/');
    return;
  }
  say('');
  openEntry(entry);
});

async function scan() {
  say('');
  let scanner;
  let platform = 'web';
  try {
    const cap = window.Capacitor;
    if (cap) {
      platform = cap.getPlatform ? cap.getPlatform() : platform;
      // The shell has no bundler: ask the bridge for the native plugin itself.
      scanner = cap.Plugins && cap.Plugins.BarcodeScanner;
      if (!scanner && typeof cap.registerPlugin === 'function') {
        scanner = cap.registerPlugin('BarcodeScanner', {});
      }
    }
  } catch (error) {
    scanner = undefined;
  }
  if (!scanner) {
    say('The camera scanner is not there. Type the address that is under the code on your PC.');
    return;
  }
  try {
    if (platform === 'ios' && scanner.requestPermissions) {
      const granted = await scanner.requestPermissions();
      if (granted.camera !== 'granted' && granted.camera !== 'limited') {
        say('The camera is not allowed for SA Map. Allow it in the settings of the phone, or type the address.');
        return;
      }
    }
    // On Android the system scanner needs Google's barcode module; it downloads once.
    if (platform === 'android' && scanner.isGoogleBarcodeScannerModuleAvailable) {
      const ready = await scanner.isGoogleBarcodeScannerModuleAvailable();
      if (!ready.available) {
        say('Getting the code scanner ready…');
        await scanner.installGoogleBarcodeScannerModule();
        for (let tries = 0; tries < 120; tries++) {
          await new Promise((resolve) => setTimeout(resolve, 500));
          const now = await scanner.isGoogleBarcodeScannerModuleAvailable();
          if (now.available) {
            break;
          }
        }
      }
    }
    const result = await scanner.scan({ formats: ['QR_CODE'] });
    say('');
    const text = result && result.barcodes && result.barcodes[0] ? result.barcodes[0].rawValue : '';
    const entry = cleanAddress(text);
    if (!entry) {
      say('That code is not an address of SA Mod Manager on a PC.');
      return;
    }
    openEntry(entry);
  } catch (error) {
    say('The camera did not read a code. Try again, or type the address that is under the code on your PC.');
  }
}

byId('scan').addEventListener('click', scan);
drawRecent();
