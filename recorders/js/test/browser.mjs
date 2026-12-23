// Runs a page in an installed Chromium-family browser for the tests: no packages, a fresh profile in the temp folder, no
// address but this machine. Set VIDEO2PROOF_BROWSER to the program to use, or leave it to the search below.
import { spawn } from 'node:child_process';
import { createServer } from 'node:http';
import { accessSync, constants, mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { delimiter, extname, join, normalize, sep } from 'node:path';

const NAMES = ['chromium', 'chromium-browser', 'google-chrome', 'google-chrome-stable', 'microsoft-edge', 'microsoft-edge-stable', 'brave-browser'];
const FIXED = ['/Applications/Google Chrome.app/Contents/MacOS/Google Chrome', '/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge', '/Applications/Chromium.app/Contents/MacOS/Chromium',
  'C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe', 'C:\\Program Files (x86)\\Microsoft\\Edge\\Application\\msedge.exe'];

/** The browser to use, or null when there is none. */
export function findBrowser() {
  const runs = (p) => { try { accessSync(p, constants.X_OK); return true; } catch { return false; } };
  if (process.env.VIDEO2PROOF_BROWSER) return runs(process.env.VIDEO2PROOF_BROWSER) ? process.env.VIDEO2PROOF_BROWSER : null;
  const onPath = (process.env.PATH || '').split(delimiter).flatMap((d) => NAMES.map((n) => join(d, n)));
  return [...onPath, ...FIXED].find(runs) || null;
}

const TYPES = { '.mjs': 'text/javascript', '.js': 'text/javascript', '.html': 'text/html', '.webm': 'video/webm' };

/**
 * Opens an empty page and calls use(run), where run(fn, arg) runs a function of the test in the page and gives its result.
 * folders: { '/name/': folder on the disk } are served to the page.
 */
export async function withPage(browser, folders, use) {
  const server = createServer((q, a) => {
    const url = decodeURIComponent(q.url.split('?')[0]);
    if (url === '/') { a.setHeader('content-type', 'text/html'); a.end('<!doctype html><meta charset="utf-8"><title>test</title>'); return; }
    const at = Object.keys(folders).find((k) => url.startsWith(k)), rest = at && normalize(url.slice(at.length));
    try {
      if (!at || rest.split(sep).includes('..')) throw new Error('not served');
      const body = readFileSync(join(folders[at], rest));
      a.setHeader('content-type', TYPES[extname(rest)] || 'application/octet-stream'); a.end(body);
    } catch { a.statusCode = 404; a.end(); }
  });
  await new Promise((ok) => server.listen(0, '127.0.0.1', ok));
  const profile = mkdtempSync(join(tmpdir(), 'film-browser-'));
  const child = spawn(browser, ['--headless=new', '--remote-debugging-port=0', '--user-data-dir=' + profile, '--no-first-run', '--no-default-browser-check',
    '--disable-extensions', '--disable-sync', '--disable-background-networking', '--disable-component-update', '--host-resolver-rules=MAP * ~NOTFOUND, EXCLUDE 127.0.0.1',
    '--use-angle=swiftshader', '--enable-unsafe-swiftshader', '--autoplay-policy=no-user-gesture-required', '--mute-audio', 'about:blank'], { stdio: ['ignore', 'ignore', 'pipe'] });
  const gone = new Promise((ok) => child.once('exit', ok));
  let socket;
  try {
    const address = await new Promise((ok, no) => {
      let said = '';
      const late = setTimeout(() => no(new Error('the browser did not open its port in 30 s: ' + said.slice(-400))), 30000);
      child.stderr.on('data', (d) => { said += d; const m = /ws:\/\/\S+/.exec(said); if (m) { clearTimeout(late); ok(m[0]); } });
      child.once('error', no);
      child.once('exit', (c) => no(new Error('the browser ended with ' + c + ': ' + said.slice(-400))));
    });
    socket = new WebSocket(address);
    await new Promise((ok, no) => { socket.onopen = ok; socket.onerror = () => no(new Error('no connection to the browser')); });
    const waiting = new Map();
    let last = 0;
    const send = (method, params = {}, sessionId) => new Promise((ok, no) => { waiting.set(++last, { ok, no }); socket.send(JSON.stringify({ id: last, method, params, sessionId })); });
    socket.onmessage = (e) => { const m = JSON.parse(e.data), w = waiting.get(m.id); if (!w) return; waiting.delete(m.id); if (m.error) w.no(new Error(m.error.message)); else w.ok(m.result); };
    const { targetId } = await send('Target.createTarget', { url: `http://127.0.0.1:${server.address().port}/` });
    const { sessionId } = await send('Target.attachToTarget', { targetId, flatten: true });
    const run = async (fn, arg) => {
      const r = await send('Runtime.evaluate', { expression: `(${fn})(${JSON.stringify(arg ?? null)})`, awaitPromise: true, returnByValue: true }, sessionId);
      if (r.exceptionDetails) throw new Error(r.exceptionDetails.exception?.description || r.exceptionDetails.text);
      return r.result.value;
    };
    for (let i = 0; i < 100 && !(await run(() => document.readyState === 'complete' && location.port !== '')); i++) await new Promise((ok) => setTimeout(ok, 50));
    return await use(run);
  } finally {
    socket?.close(); child.kill(); await gone; server.closeAllConnections(); server.close();
    // a helper of the browser may still write there for a moment; a folder left in the temporary place is not a fault of the page
    try { rmSync(profile, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 }); } catch (e) { if (e.code !== 'ENOTEMPTY' && e.code !== 'EBUSY') throw e; }
  }
}
