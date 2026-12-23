// Drives the real app window through the whole workflow: open a video, mark a clip,
// make subtitles, edit, undo, export. Linux only (needs tauri-driver, WebKitWebDriver
// and a display); the translation service is a stand-in, everything else is real.
//
//   xvfb-run -s "-screen 0 1500x950x24" node e2e/workflow.mjs <app> <video> <data dir> [screenshot dir]
import { spawn } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
import { join, resolve } from "node:path";
import assert from "node:assert/strict";

const [appPath, video, data, shots] = process.argv.slice(2).map((p) => resolve(p));
const out = join(data, "exported");
rmSync(join(data, "projects"), { recursive: true, force: true });
rmSync(out, { recursive: true, force: true });
mkdirSync(out, { recursive: true });
if (shots) mkdirSync(shots, { recursive: true });

// ---- stand-in translation service (OpenAI format)
let asked = "", requests = 0, breakNext = 0, keyOk = true;
const llm = createServer(async (req, res) => {
  let body = "";
  for await (const part of req) body += part;
  requests++;
  const send = (status, value) => { res.writeHead(status, { "content-type": "application/json" }); res.end(JSON.stringify(value)); };
  if (!keyOk) return send(401, { error: { message: "bad key" } });
  const text = JSON.parse(body).messages.at(-1).content;
  asked = text;
  let answer;
  const words = text.match(/WORDS TO SUBTITLE \((\d+) to (\d+)\)/);
  if (words) {
    const [first, last] = [Number(words[1]), Number(words[2])];
    const lines = [];
    let start = first;
    const listed = [...text.matchAll(/^(\d+): (.*)\n(\(pause)?/gm)];
    for (const [, n, w, pause] of listed) {
      const i = Number(n);
      if (pause || i === last || /[。、]$/.test(w) && i - start > 6) { lines.push({ first_word: start, last_word: i, translation: `测试译文第${lines.length + 1}句，内容不错` }); start = i + 1; }
    }
    if (breakNext > 0) { breakNext--; lines.pop(); } // an answer that skips words must be caught
    answer = { lines };
  } else if (text.includes("[translate]")) {
    answer = { lines: [...text.matchAll(/^(\d+) \[translate\]/gm)].map((m) => ({ n: Number(m[1]), translation: "补上的译文" })) };
  } else answer = { translation: "是" };
  send(200, { choices: [{ message: { content: JSON.stringify(answer) }, finish_reason: "stop" }] });
});
await new Promise((r) => llm.listen(0, "127.0.0.1", r));
writeFileSync(join(data, "settings.json"), JSON.stringify({ provider: "custom", keys: { custom: "k" }, custom: { baseUrl: `http://127.0.0.1:${llm.address().port}/v1`, model: "stand-in" }, export_dir: out }));

// ---- WebDriver
const driver = spawn("tauri-driver", [], { env: { ...process.env, SUBTITLER_DATA: data }, stdio: "inherit" });
const base = "http://127.0.0.1:4444";
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
let sid;
async function wd(method, path, body) {
  const r = await fetch(`${base}${path}`, { method, body: body && JSON.stringify(body) });
  const { value } = await r.json();
  if (value?.error) throw new Error(`${value.error}: ${value.message}`);
  return value;
}
const js = (script, ...args) => wd("POST", `/session/${sid}/execute/sync`, { script, args });
const invoke = async (cmd, args = {}) => {
  const r = await wd("POST", `/session/${sid}/execute/async`, {
    script: "const [c,a,done]=arguments; window.__TAURI_INTERNALS__.invoke(c,a).then(v=>done({ok:v}),e=>done({err:String(e)}))", args: [cmd, args],
  });
  if (r.err) throw new Error(r.err);
  return r.ok;
};
const ELEMENT = "element-6066-11e4-a52e-4f735466cecf";
const find = async (xpath) => (await wd("POST", `/session/${sid}/element`, { using: "xpath", value: xpath }))[ELEMENT];
const click = async (xpath) => wd("POST", `/session/${sid}/element/${await find(xpath)}/click`, {});
const twice = (xpath) => js("const e = document.evaluate(arguments[0], document, null, 9).singleNodeValue; for (const t of ['pointerdown', 'mousedown', 'pointerup', 'mouseup', 'click', 'dblclick']) e.dispatchEvent(new MouseEvent(t, { bubbles: true }))", xpath);
const button = (text) => click(`//button[contains(normalize-space(.), "${text}")]`);
const tab = (name) => click(`//button[@role='tab' and normalize-space(.)='${name}']`);
const labelled = (name) => click(`//button[@aria-label="${name}"]`);
/** 0 shows the whole video, 1 single frames. */
const zoom = (to) => js("const z = document.querySelector('.zoom'); z.value = arguments[0]; z.dispatchEvent(new Event('input', { bubbles: true }))", to);
const type = async (xpath, text) => wd("POST", `/session/${sid}/element/${await find(xpath)}/value`, { text });
const keys = (...ks) => wd("POST", `/session/${sid}/actions`, {
  actions: [{ type: "key", id: "k", actions: [...ks.map((k) => ({ type: "keyDown", value: k })), ...ks.reverse().map((k) => ({ type: "keyUp", value: k }))] }],
});
const drag = (x1, y1, x2, y2) => wd("POST", `/session/${sid}/actions`, {
  actions: [{ type: "pointer", id: "m", parameters: { pointerType: "mouse" }, actions: [
    { type: "pointerMove", x: Math.round(x1), y: Math.round(y1), duration: 0 }, { type: "pointerDown", button: 0 },
    { type: "pointerMove", x: Math.round((x1 + x2) / 2), y: Math.round(y2), duration: 80 }, { type: "pointerMove", x: Math.round(x2), y: Math.round(y2), duration: 80 }, { type: "pointerUp", button: 0 }] }],
});
const shot = async (name) => shots && writeFileSync(join(shots, `${name}.png`), Buffer.from(await wd("GET", `/session/${sid}/screenshot`), "base64"));
async function until(what, test, seconds = 30) {
  for (const end = Date.now() + seconds * 1000; ; await sleep(150)) {
    const v = await test();
    if (v) return v;
    if (Date.now() > end) { await shot("failed"); throw new Error(`timed out waiting for: ${what}\nnotice: ${await js("return document.querySelector('.notice')?.innerText ?? ''")}`); }
  }
}
const bodyHas = (text) => js("return document.body.innerText.includes(arguments[0])", text);
const saved = async (id) => { await until("saved", () => js("return document.querySelector('.state')?.innerText === 'Saved'")); return (await invoke("load_project", { id })).doc; };
const pass = (name) => console.log(`ok  ${name}`);
const CTRL = "\uE009", SHIFT = "\uE008";

let failed = false;
try {
  await until("tauri-driver", () => fetch(`${base}/status`).then(() => true, () => false));
  sid = (await wd("POST", "/session", { capabilities: { alwaysMatch: { "tauri:options": { application: appPath } } } })).sessionId;
  await wd("POST", `/session/${sid}/timeouts`, { script: 600_000 });
  await until("home screen", () => bodyHas("New project"));
  await shot("1-home-empty");

  // The system's file dialogs can't be driven from here, so these calls stand in for them.
  const file = join(out, "..", "企画.subtitler"), copy = join(out, "..", "copy.subtitler");
  rmSync(copy, { force: true });
  await assert.rejects(invoke("create_project", { path: "/nope.mp4", file }), /not found/);
  const { id } = await invoke("create_project", { path: video, file });
  assert.equal(await invoke("project_file", { id }), file);
  await wd("POST", `/session/${sid}/refresh`, {});
  await until("project in the list", () => js("return !!document.querySelector('.project')"));
  await click("//button[contains(@class,'project')]");
  await until("workspace", () => js("return !!document.querySelector('canvas')"), 120);
  await until("video loaded", () => js("return document.querySelector('video').readyState >= 2"));
  pass("a video opens, with preview and waveform");

  // Mark two clips: one with the keyboard, one by dragging on the clip strip.
  await js("document.querySelector('video').currentTime = 0; document.activeElement.blur()");
  await keys("i");
  await js("document.querySelector('canvas').scrollIntoView()");
  const box = await js("const r=document.querySelector('canvas').getBoundingClientRect(); return {x:r.x,y:r.y,w:r.width}");
  for (let i = 0; i < 5; i++) await keys(SHIFT, "\uE014"); // 5 seconds each
  await keys("o");
  let doc = await saved(id);
  assert.equal(doc.clips.length, 1);
  assert.equal(doc.clips[0].start, 0);
  await zoom(0);
  const dur = (await js("return document.querySelector('video').duration"));
  /** Middle of a speaker's track, counted from the top. */
  const trackY = (n) => rows[n];
  let rows = [];
  const measure = async () => (rows = await js("return [...document.querySelectorAll('.names .track')].map(e => { const r = e.getBoundingClientRect(); return r.y + r.height / 2 })"));
  const px = (t) => box.x + (t / dur) * box.w;
  await drag(px(40), box.y + 46, px(62), box.y + 46);
  doc = await saved(id);
  assert.equal(doc.clips.length, 2);
  assert.ok(Math.abs(doc.clips[1].start - 40) < 0.5 && Math.abs(doc.clips[1].end - 62) < 0.5, JSON.stringify(doc.clips));
  const tall = () => js("return document.querySelector('canvas').getBoundingClientRect().height");
  const edge = await js("const r = document.querySelector('.edge').getBoundingClientRect(); return { x: r.x + 300, y: r.y + 3 }");
  const usual = await tall();
  await drag(edge.x, edge.y, edge.x, edge.y + 40);
  assert.equal(await tall(), usual - 40);
  await drag(edge.x, edge.y + 40, edge.x, edge.y);
  assert.equal(await tall(), usual);
  await sleep(1500);
  await shot("2-clips");
  pass("clips can be marked by keyboard and by dragging");

  // A bad key is reported before any transcribing, and nothing is lost.
  keyOk = false;
  await button("Make subtitles");
  await until("key error", () => bodyHas("did not accept the API key"));
  assert.equal((await saved(id)).lines.length, 0);
  keyOk = true;
  pass("a bad key is explained at once");

  await button("Names");
  await type("//dialog[@open]//textarea", "深夜ラジオ、ミナ（译名：美奈）");
  await shot("2b-names");
  await click("//dialog[@open]//button[@aria-label='Close']");
  assert.equal((await saved(id)).about, "深夜ラジオ、ミナ（译名：美奈）");
  breakNext = 1;
  await button("Make subtitles");
  await until("progress", () => js("return !!document.querySelector('.job')"));
  await until("subtitles", () => bodyHas("Made "), 300);
  doc = await saved(id);
  assert.ok(doc.lines.length > 3);
  assert.ok(doc.lines.every((l) => l.target && l.source && l.end > l.start && doc.clips.some((c) => l.start >= c.start - 0.01 && l.end <= c.end + 0.01)), JSON.stringify(doc.lines));
  assert.ok(doc.lines.every((l, i) => !i || l.start >= doc.lines[i - 1].end - 0.001), "lines overlap");
  assert.ok(asked.includes("译名：美奈"), "the names were not sent along");
  await sleep(500);
  await shot("3-subtitles");
  pass(`real speech becomes ${doc.lines.length} timed lines, inside the clips, even after a faulty answer`);

  // The two bugs that lost work in the old app.
  const before = doc.lines[0].target;
  const target = "//textarea[@data-field='target']";
  const chinese = (n) => `(//div[@data-line])[${n}]//span[@data-text='target']`;
  // A click only selects, so a key pressed after it writes nothing.
  await click(chinese(1));
  assert.ok(await js("return !document.querySelector('.list input, .list textarea') && document.activeElement === document.body"));
  await twice("(//div[@data-line])[1]//span[@data-text='start']");
  assert.equal(await js("return document.activeElement.dataset.field"), "start");
  await keys("\uE00C");
  assert.ok(await js("return !document.querySelector('.list input')"));
  await twice(chinese(1));
  await type(target, "改");
  await tab("Style");
  await js("const s = document.querySelector('select[aria-label=Weight]'); s.value = '400'; s.dispatchEvent(new Event('change', { bubbles: true }))");
  doc = await saved(id);
  assert.ok(doc.lines[0].target.includes("改"), "text edit lost by a style change");
  assert.equal(doc.style.weight, 400);
  await js("document.activeElement.blur()");
  await keys(CTRL, "z"); await keys(CTRL, "z");
  await sleep(2500);
  doc = await saved(id);
  assert.equal(doc.lines[0].target, before);
  assert.equal(doc.style.weight, 700);
  await keys(CTRL, "y");
  assert.ok((await saved(id)).lines[0].target.includes("改"));
  await keys(CTRL, "z");
  pass("edits survive a quick style change, and undo stays undone");

  // Retime by dragging the end of the first line, split, merge, delete.
  await tab("Subtitles");
  doc = await saved(id);
  const l = doc.lines[0];
  await measure();
  await drag(px(l.end) - 1, trackY(0), px(l.end) - 1 - box.w * 0.004, trackY(0));
  let now = await saved(id);
  assert.ok(now.lines[0].end < l.end && now.lines[0].start === l.start, `${l.end} -> ${now.lines[0].end}`);
  await keys(CTRL, "z");
  assert.equal((await saved(id)).lines[0].end, l.end);
  await click(chinese(1));
  await keys("\uE007");
  assert.equal(await js("return document.activeElement.dataset.field"), "target");
  await keys(CTRL, "\uE007");
  now = await saved(id);
  assert.equal(now.lines.length, doc.lines.length + 1);
  assert.equal(now.lines[0].source + now.lines[1].source, l.source);
  await js("document.activeElement.blur()");
  await keys("\uE013"); await keys("m");
  assert.equal((await saved(id)).lines.length, doc.lines.length);
  await keys("\uE017");
  assert.equal((await saved(id)).lines.length, doc.lines.length - 1);
  await keys(CTRL, "z"); await keys(CTRL, "z"); await keys(CTRL, "z");
  assert.deepEqual((await saved(id)).lines, doc.lines);
  pass("lines can be retimed, split, merged and deleted, and all of it undone");

  // Blank one translation and fill it in again.
  await twice(chinese(1));
  await type(target, `${CTRL}a${CTRL}\uE003`);
  await button("Translate");
  await until("filled in", async () => (await saved(id)).lines[0].target === "补上的译文");
  pass("missing translations can be filled in on their own");

  // Playback moves, and reopening shows the same document.
  await js("document.activeElement.blur()");
  const t0 = await js("return document.querySelector('video').currentTime");
  await keys(" ");
  await until("playing", async () => (await js("return document.querySelector('video').currentTime")) > t0 + 0.5, 15);
  await keys(" ");
  await until("stopped", () => js("return document.querySelector('video').paused"));
  await until("back at the start", async () => Math.abs((await js("return document.querySelector('video').currentTime")) - t0) < 0.05);
  await keys(" ");
  await until("playing", async () => (await js("return document.querySelector('video').currentTime")) > t0 + 0.5, 15);
  await keys("k");
  await until("paused", () => js("return document.querySelector('video').paused"));
  assert.ok((await js("return document.querySelector('video').currentTime")) > t0 + 0.4);
  await js("document.querySelector('video').currentTime = arguments[0]", 0);
  await click("(//div[@data-line])[2]");
  await js("document.activeElement.blur()");
  await sleep(600);
  await shot("4-editing");
  await keys("r");
  await until("the line played", async () => js("return !document.querySelector('video').paused"));
  const second = (await saved(id)).lines[1];
  await until("the line stops by itself, at its start", async () => (await js("return document.querySelector('video').paused")) && Math.abs((await js("return document.querySelector('video').currentTime")) - second.start) < 0.05);
  pass("playback goes back to where it started, and a line can be repeated");

  // Speakers: by number key, by dragging to another track, and two on screen at once.
  await keys("2");
  doc = await saved(id);
  assert.equal(doc.speakers.length, 2);
  assert.equal(doc.lines[1].speaker, doc.speakers[1].id);
  const geometry = () => js("const r=document.querySelector('canvas').getBoundingClientRect(); return {x:r.x,y:r.y,w:r.width}");
  let area = await geometry();
  await measure();
  const track = trackY; // no speaker, 1, 2
  const at = (l) => area.x + (((l.start + l.end) / 2) / dur) * area.w;
  const before3 = doc.lines[2];
  await drag(at(doc.lines[2]), track(0), at(doc.lines[2]), track(1));
  doc = await saved(id);
  assert.equal(doc.lines[2].speaker, doc.speakers[0].id);
  assert.equal(doc.lines[2].start, before3.start, "changing track keeps the time");
  // Halfway through a drag, the landing place shows and nothing has changed yet.
  await wd("POST", `/session/${sid}/actions`, { actions: [{ type: "pointer", id: "m", parameters: { pointerType: "mouse" }, actions: [
    { type: "pointerMove", x: Math.round(at(doc.lines[3])), y: Math.round(track(0)), duration: 0 }, { type: "pointerDown", button: 0 },
    { type: "pointerMove", x: Math.round(at(doc.lines[3])) + 70, y: Math.round(track(2)), duration: 80 }] }] });
  await sleep(200);
  await shot("4a-dragging");
  assert.deepEqual((await saved(id)).lines, doc.lines);
  await wd("POST", `/session/${sid}/actions`, { actions: [{ type: "pointer", id: "m", parameters: { pointerType: "mouse" }, actions: [{ type: "pointerUp", button: 0 }] }] });
  assert.equal((await saved(id)).lines.find((x) => x.id === doc.lines[3].id).speaker, doc.speakers[1].id);
  await keys(CTRL, "z");
  // Pull the start of line 3 over line 2, so both are on screen.
  const [two, three] = [doc.lines[1], doc.lines[2]];
  await drag(area.x + (three.start / dur) * area.w + 1, track(1), area.x + ((two.start + (two.end - two.start) * 0.4) / dur) * area.w, track(1));
  doc = await saved(id);
  assert.ok(doc.lines[2].start < two.end - 0.1, "lines overlap");
  await keys("\uE013"); await keys("\uE015"); // up and down again, to its new start
  await sleep(500);
  const onVideo = () => js("return [...document.querySelectorAll('[data-subtitle]')].map(e => { const r = e.getBoundingClientRect(); return { id: e.dataset.subtitle, x: r.x + r.width / 2, y: r.y + r.height / 2, top: r.top, bottom: r.bottom } })");
  let both = await onVideo();
  assert.equal(both.length, 2);
  both.sort((a, b) => a.top - b.top);
  assert.ok(both[0].bottom <= both[1].top + 1, `subtitles cover each other: ${JSON.stringify(both)}`);
  await shot("4b-speakers");
  // Move one speaker's subtitles by dragging on the picture, then one line alone.
  const mine = both.find((b) => b.id === three.id);
  await drag(mine.x, mine.y, mine.x - 60, mine.y - 90);
  doc = await saved(id);
  assert.ok(doc.speakers[0].style.pos.x < 0.45 && !doc.lines[2].pos, JSON.stringify(doc.speakers[0].style));
  assert.ok(!doc.style.pos && !doc.speakers[1].style.pos);
  await sleep(300);
  both = await onVideo();
  assert.ok(Math.abs(both.find((b) => b.id === three.id).x - (mine.x - 60)) < 2);
  await click("(//div[@class[contains(.,'names')]]//button[contains(@class,'who')])[2]");
  // A free place is none of the nine standard ones.
  await until("the speaker's style", () => js("return document.querySelectorAll('.places button').length === 18 && !document.querySelector('.places [aria-checked=true]')"));
  await sleep(300);
  await shot("4c-speaker-style");
  // Alignment holds the text by its edge; the playback bar and timeline move together.
  const held = (await onVideo()).find((b) => b.id === three.id);
  await click("(//button[@aria-label='Left'])[1]");
  assert.equal((await saved(id)).speakers[0].style.align, "left");
  await sleep(200);
  assert.ok((await onVideo()).find((b) => b.id === three.id).x > held.x + 10);
  await click("(//button[@aria-label='Centre'])[1]");
  // Japanese has a look of its own, and the nine places work.
  await click("//input[@aria-label='Show the Japanese']");
  await js("const e = document.querySelector('[data-language=source] input[aria-label=\"Text colour\"]'); e.value = '#ffee00'; e.dispatchEvent(new Event('input', { bubbles: true }))");
  doc = await saved(id);
  assert.equal(doc.speakers[0].style.source.color, "#ffee00");
  assert.equal(doc.speakers[0].style.color.toLowerCase(), "#ffffff");
  assert.ok(!doc.speakers[1].style.source && !doc.speakers[1].style.bilingual);
  await sleep(300);
  await shot("4e-languages");
  await click("(//button[@aria-label='Top right'])[1]");
  await sleep(200);
  const corner = (await onVideo()).find((b) => b.id === three.id);
  assert.ok(corner.x > held.x + 50 && corner.y < held.y - 50, JSON.stringify([held, corner]));
  // The Japanese can go somewhere else, and back.
  await click("(//button[@aria-label='Bottom left'])[2]");
  assert.equal((await saved(id)).speakers[0].style.source.place.row, "bottom");
  await until("the Japanese on its own", async () => { const [a, b] = ["", ":source"].map((x) => three.id + x); const all = await onVideo(); return all.find((i) => i.id === b)?.y > all.find((i) => i.id === a)?.y + 100; });
  await click("(//section[@data-language='source']//input[@type='checkbox' and contains(@class,'switch')])[2]");
  assert.equal((await saved(id)).speakers[0].style.source.shadow, 4);
  await sleep(200);
  await shot("4f-apart");
  await click("(//button[@aria-label='Bottom left'])[2]");
  assert.ok(!(await saved(id)).speakers[0].style.source.place);
  await js("document.activeElement.blur()");
  for (let i = 0; i < 4; i++) await keys(CTRL, "z");
  assert.ok((await saved(id)).speakers[0].style.pos);
  const bar = await js("const r=document.querySelector('.scrub').getBoundingClientRect(); return {x:r.x,y:r.y+r.height/2,w:r.width}");
  const was = await js("return document.querySelector('video').currentTime");
  await drag(bar.x + (was / dur) * bar.w, bar.y, bar.x + bar.w / 2, bar.y);
  await sleep(300);
  assert.ok(Math.abs((await js("return document.querySelector('video').currentTime")) - dur / 2) < 1);
  await js("document.activeElement.blur()");
  await keys("\uE013"); await keys("\uE015");
  await zoom(1);
  await sleep(1200);
  await shot("4d-frames");
  assert.equal(await js("return document.querySelector('.notice.bad')?.innerText ?? ''"), "");
  const t1 = await js("return document.querySelector('video').currentTime");
  await keys(".");
  await sleep(200);
  assert.ok(Math.abs((await js("return document.querySelector('video').currentTime")) - t1 - 1 / 30) < 0.02);
  // Scrolling and zooming away from the playhead stay put, paused and playing; asking for a place shows it.
  const playheadX = () => js("return new DOMMatrix(getComputedStyle(document.querySelector('.playhead')).transform).m41");
  const wheel = (deltaY, ctrlKey = false) => js("document.querySelector('canvas').dispatchEvent(new WheelEvent('wheel', { deltaY: arguments[0], ctrlKey: arguments[1], clientX: arguments[2], bubbles: true, cancelable: true }))", deltaY, ctrlKey, box.x + box.w / 2);
  const onScreen = (at) => at >= 0 && at <= box.w;
  await zoom(0.5);
  await sleep(200);
  assert.ok(onScreen(await playheadX()));
  for (let i = 0; i < 8; i++) await wheel(400);
  await sleep(300);
  const away = await playheadX();
  assert.ok(away < -500, `scrolled back to the playhead: ${away}`);
  await wheel(-300, true);
  await sleep(300);
  assert.ok((await playheadX()) < away * 1.5, "zoomed back to the playhead");
  await shot("4e-scrolled-away");
  await keys(" ");
  await sleep(1000);
  assert.equal(await js("return document.querySelector('video').paused"), false);
  assert.ok((await playheadX()) < 0, "playing pulled the view back");
  await keys(" ");
  await sleep(400);
  assert.ok((await playheadX()) < 0, "stopping pulled the view back");
  await keys(".");
  await sleep(300);
  assert.ok(onScreen(await playheadX()), "a step did not show the playhead");
  await zoom(0);
  await sleep(800);
  pass("the timeline scrolls and zooms away from the playhead");
  pass("speakers have tracks, overlap on screen, and can be placed freely");

  // One panel is outlined, the one last clicked. The colours switch and stay switched.
  const outlined = () => js("return [...document.querySelectorAll('.panel[data-active]')].map(e => e.querySelector('h2')?.innerText ?? e.ariaLabel)");
  await drag(area.x + 5, area.y + 60, area.x + 6, area.y + 60);
  assert.deepEqual(await outlined(), ["Timeline"]);
  await tab("Subtitles");
  assert.deepEqual(await outlined(), ["Subtitles"]);
  const theme = () => js("return document.documentElement.dataset.theme");
  const first = await theme();
  await click("//button[contains(@aria-label,' colours')]");
  assert.notEqual(await theme(), first);
  assert.equal(await js("return localStorage.theme"), await theme());
  await sleep(600);
  await shot("4g-other-colours");
  await click("//button[contains(@aria-label,' colours')]");
  assert.ok(await bodyHas("Translation: stand-in, this computer"));
  pass("the panel in use is outlined, and light and dark switch");

  await tab("Export");
  await shot("5-export");
  for (const kind of ["Subtitles only", "Subtitles with styles", "Video with subtitles"]) {
    await click(`//label[contains(.,'${kind}')]/input`);
    const n = readdirSync(out).length;
    await button("Export 2 clips");
    await until(kind, () => readdirSync(out).filter((f) => !f.includes(".part")).length === n + 2, 180);
    await until("export finished", () => js("return !document.querySelector('.job')"));
  }
  const files = readdirSync(out).sort();
  assert.equal(files.length, 6, files.join());
  const ass = readFileSync(join(out, files.find((f) => f.endsWith("1.ass"))), "utf8");
  assert.ok(ass.includes("Style: 2,") && ass.includes("\\an5\\pos("), ass);
  assert.ok(readFileSync(join(out, files.find((f) => f.endsWith("1.srt"))), "utf8").includes("补上的译文"));
  await shot("6-exported");
  pass(`exported ${files.join(", ")}`);

  await labelled("Save");
  await until("said to be saved", () => js("return document.querySelector('.notice span')?.innerText === 'Saved'"), 5);
  await labelled("Projects");
  await until("home", () => js("return !!document.querySelector('.project')"));
  await sleep(400);
  await shot("7-home");
  await click("//button[contains(@class,'project')]");
  await until("reopened", () => js("return !!document.querySelector('canvas')"), 5);
  assert.ok(await until("lines shown", () => bodyHas("测试译文")).catch(() => js("return document.querySelectorAll('[data-line]').length > 0")));
  // The project is an ordinary file: a copy opens as a project of its own.
  const saidBefore = (await saved(id)).lines;
  assert.deepEqual(JSON.parse(readFileSync(file, "utf8")).doc.lines, saidBefore);
  writeFileSync(copy, readFileSync(file));
  const twin = await invoke("open_project", { file: copy });
  assert.ok(twin.id !== id && twin.name === "copy");
  assert.deepEqual(twin.doc.lines, saidBefore);
  await invoke("delete_project", { id: twin.id });
  assert.ok(existsSync(copy));
  pass("a project reopens at once with its work, and its file can be copied");

  await labelled("Settings");
  await sleep(200);
  await shot("8-settings");
  assert.ok(existsSync(join(data, "log.txt")));

  // Once more with the model on this computer, when it is there to test with.
  const local = [["Hy-MT3 7B", "Hy-MT3-7B-Q4_K_M.gguf"], ["Gemma 4 12B", "gemma-4-12B-it-qat-UD-Q4_K_XL.gguf"]].filter(([, f]) => existsSync(join(data, "models", f)));
  for (const [n, [name]] of local.entries()) {
    if (n) { await labelled("Settings"); await sleep(200); }
    await click("//label[contains(.,'This computer')]");
    await click(`//label[contains(.,'${name}')]`);
    await sleep(300);
    await shot("9-local-settings");
    await click("//button[normalize-space(.)='Save']");
    await until("saved", () => js("return document.querySelector('dialog .result.ok')?.innerText === 'Saved'"));
    await labelled("Close");
    assert.ok(await bodyHas(`${name}, this computer`));
    if (n) await keys(CTRL, "z"); // the lines of the model before
    await tab("Clips");
    await zoom(0);
    area = await geometry();
    if (!n) await drag(area.x + (72 / dur) * area.w, area.y + 46, area.x + (100 / dur) * area.w, area.y + 46);
    await button("Make subtitles");
    await until("local subtitles", () => bodyHas("Made "), 240);
    const made = (await saved(id)).lines.filter((l) => l.start > 70);
    for (const l of made) console.log("->", l.source, l.target);
    assert.ok(made.length > 2 && made.every((l) => l.target && !l.target.includes("译文")));
    await sleep(500);
    await shot("10-local");
    await labelled("Close").catch(() => {});
    pass(`subtitles can be made without any service: ${name}`);
  }
} catch (e) {
  failed = true;
  console.error(e);
  if (sid) await shot("failed").catch(() => {});
} finally {
  if (sid) await wd("DELETE", `/session/${sid}`).catch(() => {});
  driver.kill();
  llm.close();
}
process.exit(failed ? 1 : 0);
