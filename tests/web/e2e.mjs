// Browser end-to-end test for the WebAssembly build.
//
// Prerequisite: `scripts/build-web.sh` has produced web/pkg, and the web/ folder
// is served (scripts/e2e-web.sh does both). Uses Playwright's Chromium.
//
//   SCADCRAFT_URL=http://127.0.0.1:8765/ node tests/web/e2e.mjs
//
import { chromium } from 'playwright';
import fs from 'fs';
import os from 'os';
import path from 'path';
import crypto from 'crypto';

const url = process.env.SCADCRAFT_URL || 'http://127.0.0.1:8765/';
const out = process.env.SCADCRAFT_E2E_OUT || fs.mkdtempSync(path.join(os.tmpdir(), 'scadcraft-web-'));
fs.mkdirSync(out, { recursive: true });

const browser = await chromium.launch({ headless: true });
const ctx = await browser.newContext({ viewport: { width: 1320, height: 840 }, acceptDownloads: true });
const page = await ctx.newPage();
const logs = [];
page.on('console', (m) => { if (m.type() === 'error') logs.push(`[error] ${m.text()}`); });
page.on('pageerror', (e) => logs.push(`[pageerror] ${e.message}`));

await page.goto(url, { waitUntil: 'networkidle' });
await page.waitForTimeout(2500);

const hash = (p) => crypto.createHash('sha1').update(fs.readFileSync(p)).digest('hex');
const shot = async (name) => { const p = path.join(out, `${name}.png`); await page.screenshot({ path: p }); return p; };
const assert = (cond, msg) => { if (!cond) throw new Error('ASSERT: ' + msg); console.log('ok -', msg); };

// 1. Initial frame painted by the shared egui app.
const s0 = await shot('01_initial');
assert(fs.statSync(s0).size > 100_000, 'initial desktop-style UI rendered by WebAssembly/WebGL2');

// 2. Orbit the 3D viewport with a pointer drag.
const beforeOrbit = await shot('02a_before_orbit');
await page.mouse.move(950, 420);
await page.mouse.down();
await page.mouse.move(1100, 480, { steps: 12 });
await page.mouse.up();
await page.waitForTimeout(300);
const afterOrbit = await shot('02b_after_orbit');
assert(hash(beforeOrbit) !== hash(afterOrbit), 'pointer drag orbits the 3D view');

// 3. Drag a customizer slider and wait for the debounced live re-render.
const beforeSlider = await shot('03a_before_slider');
await page.mouse.move(245, 559);
await page.mouse.down();
await page.mouse.move(320, 559, { steps: 10 });
await page.mouse.up();
await page.waitForTimeout(1700);
const afterSlider = await shot('03b_after_slider');
assert(hash(beforeSlider) !== hash(afterSlider), 'customizer slider changes the rendered model');

// 4. Replace the editor contents (syntax-highlighted TextEdit) and live-render.
await page.mouse.click(280, 300);
await page.keyboard.press('Control+A');
await page.keyboard.type('cube([12, 8, 5]);\necho("web-volume-test");\n', { delay: 2 });
await page.waitForTimeout(2000);
const afterEdit = await shot('04_edited_cube');
assert(hash(afterEdit) !== hash(afterSlider), 'editing the source re-renders the viewport');

// 5. Export STL through the menu and check the downloaded binary mesh.
await page.mouse.click(1212, 28);
await page.waitForTimeout(300);
const [download] = await Promise.all([
  page.waitForEvent('download', { timeout: 10_000 }),
  page.mouse.click(1090, 62),
]);
const stlPath = path.join(out, 'cube.stl');
await download.saveAs(stlPath);
const buf = fs.readFileSync(stlPath);
assert(buf.length > 200, 'STL export downloaded');
const count = buf.readUInt32LE(80);
assert(buf.length === 84 + count * 50, `STL is valid binary STL (${count} triangles)`);
let vol = 0;
for (let i = 0; i < count; i++) {
  const o = 84 + 50 * i;
  const v = [];
  for (let k = 0; k < 3; k++) {
    const p = o + 12 + 12 * k;
    v.push([buf.readFloatLE(p), buf.readFloatLE(p + 4), buf.readFloatLE(p + 8)]);
  }
  const [a, b, c] = v;
  vol += (a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0]) + a[2] * (b[0] * c[1] - b[1] * c[0])) / 6;
}
vol = Math.abs(vol);
assert(Math.abs(vol - 480) < 0.01, `exported cube has volume 480 (got ${vol})`);

// 6. Syntax error shows the error banner, then correcting the source recovers.
await page.mouse.click(280, 300);
await page.keyboard.press('Control+A');
await page.keyboard.type('difference() { cube(10);\n', { delay: 2 });
await page.keyboard.press('Control+Enter');
await page.waitForTimeout(1000);
const errorShot = await shot('05_syntax_error');
assert(hash(errorShot) !== hash(afterEdit), 'syntax error updates the viewport and console');
await page.mouse.click(280, 300);
await page.keyboard.press('Control+A');
await page.keyboard.type('sphere(r = 10, $fn = 24);\n', { delay: 2 });
await page.keyboard.press('Control+Enter');
await page.waitForTimeout(1200);
const recovered = await shot('06_recovered');
assert(hash(recovered) !== hash(errorShot), 'correcting the source recovers the render');

// 7. Export SVG from a 2D profile.
await page.mouse.click(280, 300);
await page.keyboard.press('Control+A');
await page.keyboard.type('difference() { square([20, 10], center = true); circle(r = 3, $fn = 24); }\n', { delay: 2 });
await page.keyboard.press('Control+Enter');
await page.waitForTimeout(1000);
await page.mouse.click(1212, 28);
await page.waitForTimeout(300);
const [dlSvg] = await Promise.all([
  page.waitForEvent('download', { timeout: 10_000 }),
  page.mouse.click(1090, 300), // "SVG" entry in the Export menu
]);
const svgPath = path.join(out, 'profile.svg');
await dlSvg.saveAs(svgPath);
const svg = fs.readFileSync(svgPath, 'utf8');
assert(svg.includes('<svg') && svg.includes('<path'), '2D SVG export downloaded');

assert(logs.length === 0, 'no browser console errors: ' + logs.join(' | '));
console.log(`ALL WEB E2E CHECKS PASSED (screenshots in ${out})`);
await browser.close();
