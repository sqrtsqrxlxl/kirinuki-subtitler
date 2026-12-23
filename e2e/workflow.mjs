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
let requests = 0, breakNext = 0, keyOk = true;
const llm = createServer(async (req, res) => {
  let body = "";
  for await (const part of req) body += part;
  requests++;
  const send = (status, value) => { res.writeHead(status, { "content-type": "application/json" }); res.end(JSON.stringify(value)); };
  if (!keyOk) return send(401, { error: { message: "bad key" } });
  const text = JSON.parse(body).messages.at(-1).content;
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
const button = (text) => click(`//button[contains(normalize-space(.), "${text}")]`);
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
  await until("home screen", () => bodyHas("Open a video"));
  await shot("1-home-empty");

  await assert.rejects(invoke("create_project", { path: "/nope.mp4" }), /not found/);
  const { id } = await invoke("create_project", { path: video });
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
  await keys("\uE014", SHIFT); await keys(SHIFT, "\uE014"); await keys(SHIFT, "\uE014"); await keys(SHIFT, "\uE014"); await keys(SHIFT, "\uE014");
  await keys("o");
  let doc = await saved(id);
  assert.equal(doc.clips.length, 1);
  assert.equal(doc.clips[0].start, 0);
  await button("Whole video");
  const dur = (await js("return document.querySelector('video').duration"));
  const px = (t) => box.x + (t / dur) * box.w;
  await drag(px(40), box.y + 32, px(62), box.y + 32);
  doc = await saved(id);
  assert.equal(doc.clips.length, 2);
  assert.ok(Math.abs(doc.clips[1].start - 40) < 0.5 && Math.abs(doc.clips[1].end - 62) < 0.5, JSON.stringify(doc.clips));
  await shot("2-clips");
  pass("clips can be marked by keyboard and by dragging");

  // A bad key is reported before any transcribing, and nothing is lost.
  keyOk = false;
  await button("Make subtitles for 2 clips");
  await until("key error", () => bodyHas("did not accept the API key"));
  assert.equal((await saved(id)).lines.length, 0);
  keyOk = true;
  pass("a bad key is explained at once");

  breakNext = 1;
  await button("Make subtitles for 2 clips");
  await until("progress", () => js("return !!document.querySelector('.job')"));
  await until("subtitles", () => bodyHas("Made "), 300);
  doc = await saved(id);
  assert.ok(doc.lines.length > 3);
  assert.ok(doc.lines.every((l) => l.target && l.source && l.end > l.start && doc.clips.some((c) => l.start >= c.start - 0.01 && l.end <= c.end + 0.01)), JSON.stringify(doc.lines));
  assert.ok(doc.lines.every((l, i) => !i || l.start >= doc.lines[i - 1].end - 0.001), "lines overlap");
  await sleep(500);
  await shot("3-subtitles");
  pass(`real speech becomes ${doc.lines.length} timed lines, inside the clips, even after a faulty answer`);

  // The two bugs that lost work in the old app.
  const before = doc.lines[0].target;
  const target = "(//textarea[@data-field='target'])[1]";
  await type(target, "改");
  await button("3 Style");
  await click("//label[contains(.,'Bold')]/input");
  doc = await saved(id);
  assert.ok(doc.lines[0].target.includes("改"), "text edit lost by a style change");
  assert.equal(doc.style.bold, false);
  await js("document.activeElement.blur()");
  await keys(CTRL, "z"); await keys(CTRL, "z");
  await sleep(2500);
  doc = await saved(id);
  assert.equal(doc.lines[0].target, before);
  assert.equal(doc.style.bold, true);
  await keys(CTRL, "y");
  assert.ok((await saved(id)).lines[0].target.includes("改"));
  await keys(CTRL, "z");
  pass("edits survive a quick style change, and undo stays undone");

  // Retime by dragging the end of the first line, split, merge, delete.
  await button("2 Subtitles");
  doc = await saved(id);
  const l = doc.lines[0];
  await drag(px(l.end) - 1, box.y + 150, px(l.end) - 1 - box.w * 0.004, box.y + 150);
  let now = await saved(id);
  assert.ok(now.lines[0].end < l.end && now.lines[0].start === l.start, `${l.end} -> ${now.lines[0].end}`);
  await keys(CTRL, "z");
  assert.equal((await saved(id)).lines[0].end, l.end);
  await click("(//div[@data-line])[1]//textarea");
  await button("Split");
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
  await type(target, `${CTRL}a${CTRL}\uE003`);
  await until("missing notice", () => bodyHas("no translation"));
  await button("Translate missing");
  await until("filled in", async () => (await saved(id)).lines[0].target === "补上的译文");
  pass("missing translations can be filled in on their own");

  // Playback moves, and reopening shows the same document.
  await js("document.activeElement.blur()");
  const t0 = await js("return document.querySelector('video').currentTime");
  await keys(" ");
  await until("playing", async () => (await js("return document.querySelector('video').currentTime")) > t0 + 0.5, 15);
  await keys(" ");
  await until("paused", () => js("return document.querySelector('video').paused"));
  await js("document.querySelector('video').currentTime = arguments[0]", 0);
  await click("(//div[@data-line])[2]");
  await sleep(600);
  await shot("4-editing");
  pass("playback works");

  await button("4 Export");
  await shot("5-export");
  for (const kind of ["SRT file", "ASS file", "Video with subtitles"]) {
    await click(`//label[contains(.,'${kind}')]/input`);
    const n = readdirSync(out).length;
    await button("Export 2 clips");
    await until(kind, () => readdirSync(out).filter((f) => !f.includes(".part")).length === n + 2, 180);
    await until("export finished", () => js("return !document.querySelector('.job')"));
  }
  const files = readdirSync(out).sort();
  assert.equal(files.length, 6, files.join());
  assert.ok(readFileSync(join(out, files.find((f) => f.endsWith("1.srt"))), "utf8").includes("补上的译文"));
  await shot("6-exported");
  pass(`exported ${files.join(", ")}`);

  await button("Videos");
  await until("home", () => js("return !!document.querySelector('.project')"));
  await sleep(400);
  await shot("7-home");
  await click("//button[contains(@class,'project')]");
  await until("reopened", () => js("return !!document.querySelector('canvas')"), 5);
  assert.ok(await until("lines shown", () => bodyHas("测试译文")).catch(() => js("return document.querySelectorAll('[data-line]').length > 0")));
  pass("a project reopens at once with its work");

  await click("//button[normalize-space(.)='Settings']");
  await sleep(200);
  await shot("8-settings");
  assert.ok(existsSync(join(data, "log.txt")));

  // Once more with the model on this computer, when it is there to test with.
  if (existsSync(join(data, "models/Hy-MT3-7B-Q4_K_M.gguf"))) {
    await click("//label[contains(.,'This computer')]");
    await sleep(300);
    await shot("9-local-settings");
    await button("Save");
    await until("saved", () => bodyHas("Saved."));
    await button("Close");
    llm.close();
    await click("//button[normalize-space(.)='1 Clips']");
    await button("Whole video");
    const at = await js("const r=document.querySelector('canvas').getBoundingClientRect(); return {x:r.x,y:r.y,w:r.width}");
    await drag(at.x + (72 / dur) * at.w, at.y + 32, at.x + (100 / dur) * at.w, at.y + 32);
    await button("Make subtitles for 1 clip");
    await until("local subtitles", () => bodyHas("Made "), 200);
    const made = (await saved(id)).lines.filter((l) => l.start > 70);
    for (const l of made) console.log("->", l.source, l.target);
    assert.ok(made.length > 2 && made.every((l) => l.target && !l.target.includes("译文")));
    await sleep(500);
    await shot("10-local");
    pass("subtitles can be made without any service");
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
