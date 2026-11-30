import assert from "node:assert/strict";
import { mkdir, writeFile } from "node:fs/promises";
import path from "node:path";
import { pathToFileURL } from "node:url";

const [port, html, directory, mode] = process.argv.slice(2);
assert.ok(port && html && directory && ["desktop", "mobile"].includes(mode),
  "Use PORT PACKAGED_HTML OUTPUT_DIR desktop|mobile (dedicated Chrome debugging port)");
const url = pathToFileURL(path.resolve(html)).href;
const mobile = mode === "mobile";
const viewport = mobile ? { width: 390, height: 844 } : { width: 1360, height: 880 };
const tabs = await fetch(`http://127.0.0.1:${port}/json/list`).then(r => r.json());
const pages = tabs.filter(t => t.type === "page");
assert.equal(pages.length, 1, "Use a dedicated browser with one page");
const ws = new WebSocket(pages[0].webSocketDebuggerUrl);
await new Promise((resolve, reject) => {
  ws.onopen = resolve;
  ws.onerror = reject;
});
const pending = new Map(), exceptions = [], requests = [];
let serial = 0;
ws.onmessage = ({ data }) => {
  const { id, result, error, method, params } = JSON.parse(data);
  if (id) {
    const { resolve, reject } = pending.get(id);
    pending.delete(id);
    if (error) reject(Error(error.message));
    else resolve(result);
  }
  if (method === "Runtime.exceptionThrown")
    exceptions.push(params.exceptionDetails.exception?.description || params.exceptionDetails.text);
  if (method === "Network.requestWillBeSent") requests.push(params.request.url);
};

function send(method, params = {}) {
  return new Promise((resolve, reject) => {
    pending.set(++serial, { resolve, reject });
    ws.send(JSON.stringify({ id: serial, method, params }));
  });
}
async function evaluate(expression) {
  const response = await send("Runtime.evaluate", { expression, returnByValue: true });
  if (response.exceptionDetails) throw Error(response.exceptionDetails.exception?.description);
  return response.result.value;
}
const panel = () => evaluate('document.querySelector("#panel").innerText');
async function click(selector) {
  const point = await evaluate(`(() => {
    const el = document.querySelector(${JSON.stringify(selector)});
    if (!el) throw Error("Missing " + ${JSON.stringify(selector)});
    el.scrollIntoView({block:"center",behavior:"instant"});
    const r = el.getBoundingClientRect(), x = r.left + r.width / 2, y = r.top + r.height / 2;
    return { x, y, hit: el.contains(document.elementFromPoint(x, y)) };
  })()`);
  assert.ok(point.hit, `No pointer hit for ${selector}`);
  for (const type of ["mousePressed", "mouseReleased"])
    await send("Input.dispatchMouseEvent", { type, x: point.x, y: point.y, button: "left", clickCount: 1 });
}
async function key(name, vk) {
  for (const type of ["keyDown", "keyUp"])
    await send("Input.dispatchKeyEvent", { type, key: name, code: name, windowsVirtualKeyCode: vk,
      nativeVirtualKeyCode: vk, text: name === "Enter" && type === "keyDown" ? "\r" : "" });
}
async function tabTo(id) {
  for (let i = 0; i < 30; i++) {
    await key("Tab", 9);
    if (await evaluate("document.activeElement.id") === id) return;
  }
  assert.fail(`Tab navigation did not reach #${id}`);
}
async function snap(label) {
  await evaluate('window.scrollTo({top:0,behavior:"instant"})');
  const shot = await send("Page.captureScreenshot", { format: "png" });
  await writeFile(path.join(directory, mode + "-" + label + ".png"), Buffer.from(shot.data, "base64"));
}

const decision = () => evaluate('document.querySelector("#panel").dataset.decision');
async function lateCounts() {
  const counts = await evaluate(`["[data-late-before]", "[data-late-after]"].map(s =>
    document.querySelector(s)?.innerText.trim())`);
  for (const count of counts) assert.match(count ?? "", /^\d+$/);
  return { before: Number(counts[0]), after: Number(counts[1]) };
}
async function noQuiz() {
  assert.equal(await evaluate(`Array.from(document.querySelectorAll(
    "#diagnosis,.conclude,[name=capacity],[name=traffic]")).filter(e => e.getClientRects().length).length`), 0);
}

try {
  await mkdir(directory, { recursive: true });
  await send("Page.enable");
  await send("Runtime.enable");
  await send("Network.enable");
  await send("Network.emulateNetworkConditions", {
    offline: true, latency: 0, downloadThroughput: 0, uploadThroughput: 0,
  });
  await send("Emulation.setDeviceMetricsOverride", { ...viewport, deviceScaleFactor: 1, mobile: false });
  await send("Page.navigate", { url });
  for (let i = 0; i < 100; i++) {
    if (await evaluate(`location.href === ${JSON.stringify(url)} && document.readyState === "complete" && !!document.querySelector("#delegate")`)) break;
    await new Promise(resolve => setTimeout(resolve, 100));
  }
  assert.equal(await decision(), "pending");
  const opening = await panel();
  assert.match(opening, /9\s*人迟到/);
  assert.match(opening, /5\s*人[^。，；]*(?:没挤上车|候车|等车|满载|留站)/);
  assert.match(opening, /4\s*人[^。；]*路口/);
  assert.ok(await evaluate('document.documentElement.scrollWidth <= innerWidth'));
  if (mobile) assert.ok(await evaluate(`document.querySelector("#panel").getBoundingClientRect().top < innerHeight &&
    document.querySelector(".notebook").getBoundingClientRect().top < document.querySelector(".atlas").getBoundingClientRect().top`), "Brief should appear first at 390px");
  await noQuiz();
  await snap("opening");

  // Each branch starts with a fresh morning and a decision before map inspection.
  await tabTo("hold");
  await key("Enter", 13);
  assert.equal(await decision(), "hold");
  const hold = await lateCounts();
  assert.equal(hold.before, 9);
  assert.equal(hold.after, hold.before);
  const holdText = await panel();
  await noQuiz();
  await snap("hold");
  await click(".pin.home");
  assert.match(await panel(), /何秀兰/);
  await click("#notes");
  assert.equal(await decision(), "hold");
  assert.equal(await panel(), holdText);
  await click("#restart");
  assert.equal(await decision(), "pending");
  assert.equal(await panel(), opening);
  await tabTo("delegate");
  await key("Enter", 13);
  assert.equal(await decision(), "trial");
  const trial = await lateCounts();
  assert.equal(trial.before, hold.before);
  assert.ok(trial.after < hold.after, "Trial should reduce actual lateness for this opening");
  const trialText = await panel();
  await noQuiz();
  await snap("trial");
  await click("#comparison > summary");
  assert.ok(await evaluate('document.querySelector("#comparison").open'));
  const comparison = await evaluate(`[...document.querySelectorAll("#comparison [data-worker]")].map(row => ({
    id: row.dataset.worker, before: row.querySelector("[data-before]").innerText.trim(),
    after: row.querySelector("[data-after]").innerText.trim()
  }))`);
  assert.equal(comparison.length, 40);
  assert.equal(new Set(comparison.map(row => row.id)).size, 40);
  for (const row of comparison) {
    assert.match(row.before, /^(?:[01]\d|2[0-3]):[0-5]\d$/);
    assert.match(row.after, /^(?:[01]\d|2[0-3]):[0-5]\d$/);
  }
  assert.equal(comparison.filter(row => row.before > "08:00").length, trial.before);
  assert.equal(comparison.filter(row => row.after > "08:00").length, trial.after);
  assert.ok(comparison.every(row => row.before > "08:00" || row.after <= "08:00"), "Originally on-time workers should stay on time");
  await click(".pin.home");
  assert.match(await panel(), /承租/);
  await click(".pin.station");
  assert.match(await panel(), /07:41/);
  await click('.chip[data-person="W32"]:not(details button)');
  assert.match(await panel(), /08:05/);
  assert.match(await panel(), /满载/);
  await click(".pin.junction");
  assert.match(await panel(), /沿街商店送货车/);
  await click('.chip[data-person="W37"]');
  assert.match(await panel(), /08:03/);
  await click(".pin.factory");
  assert.equal(await evaluate('document.querySelectorAll("#roster .row").length'), hold.before);
  // Compare every prior time with the actual original factory register.
  await tabTo("attendance");
  // Select the full reference register without automating Chrome's OS-native picker.
  await evaluate(`(() => {
    const attendance = document.querySelector("#attendance");
    attendance.value = "all";
    attendance.dispatchEvent(new Event("change", { bubbles: true }));
  })()`);
  const register = await evaluate(`[...document.querySelectorAll("#roster .row")].map(row => ({
    id: row.querySelector("[data-person]").dataset.person, time: row.querySelector(".mono").innerText
  }))`);
  assert.equal(register.length, comparison.length);
  const byPerson = new Map(register.map(row => [row.id, row.time]));
  for (const row of comparison) assert.equal(row.before, byPerson.get(row.id), row.id);
  await noQuiz();
  await click("#notes");
  assert.equal(await decision(), "trial");
  assert.deepEqual(await lateCounts(), trial);
  assert.ok(await evaluate('!!document.querySelector("#comparison")'));
  await click("#restart");
  assert.equal(await decision(), "pending");
  assert.equal(await panel(), opening);

  assert.deepEqual(exceptions, []);
  assert.deepEqual(requests.filter(r => r !== url && !r.startsWith("data:")), [], "Package has external dependencies");
  const report = { mode, viewport, chrome: (await send("Browser.getVersion")).product,
    opening, hold, holdText, trial, trialText, comparison, externalRequests: [], exceptions };
  await writeFile(path.join(directory, mode + "-receipt.json"), JSON.stringify(report, null, 2) + "\n");
  console.log(JSON.stringify({ mode, viewport, chrome: report.chrome, hold, trial, workers: comparison.length }));
} finally {
  ws.close();
}
