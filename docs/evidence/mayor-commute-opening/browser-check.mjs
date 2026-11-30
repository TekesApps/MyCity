import fs from "node:fs";
import path from "node:path";
import assert from "node:assert/strict";
import { pathToFileURL } from "node:url";
const [port, html, dir, mode] = process.argv.slice(2);
assert.ok(
  port && html && dir && ["desktop", "mobile"].includes(mode),
  "Use PORT HTML OUTPUT_DIR desktop|mobile",
);
const tabs = await fetch("http://127.0.0.1:" + port + "/json/list").then((r) =>
  r.json(),
);
const ws = new WebSocket(
  tabs.find((t) => t.type === "page").webSocketDebuggerUrl,
);
await new Promise((ok, fail) => {
  ws.onopen = ok;
  ws.onerror = fail;
});
const pending = new Map(),
  errors = [],
  requests = [];
let id = 0;
ws.onmessage = (e) => {
  const r = JSON.parse(e.data);
  if (r.id) {
    const cb = pending.get(r.id);
    pending.delete(r.id);
    r.error ? cb[1](new Error(r.error.message)) : cb[0](r.result);
  }
  if (r.method === "Runtime.exceptionThrown")
    errors.push(r.params.exceptionDetails.text);
  if (r.method === "Network.requestWillBeSent")
    requests.push(r.params.request.url);
};
function send(method, params = {}) {
  return new Promise((ok, no) => {
    pending.set(++id, [ok, no]);
    ws.send(JSON.stringify({ method, params, id }));
  });
}
async function ev(expression) {
  const r = await send("Runtime.evaluate", { expression, returnByValue: true });
  if (r.exceptionDetails)
    throw Error(
      r.exceptionDetails.exception?.description || r.exceptionDetails.text,
    );
  return r.result.value;
}
async function click(sel) {
  const point = await ev(
    "(()=>{const x=document.querySelector(" +
      JSON.stringify(sel) +
      ');if(!x)throw Error("no element");x.scrollIntoView({block:"center"});const r=x.getBoundingClientRect();return [r.x+r.width/2,r.y+r.height/2,x===document.elementFromPoint(r.x+r.width/2,r.y+r.height/2)||x.contains(document.elementFromPoint(r.x+r.width/2,r.y+r.height/2))];})()',
  );
  assert.ok(point[2], sel + " not hit-testable");
  for (const type of ["mousePressed", "mouseReleased"])
    await send("Input.dispatchMouseEvent", {
      type,
      x: point[0],
      y: point[1],
      button: "left",
      clickCount: 1,
    });
}
const text = () => ev('document.querySelector("#panel").innerText');
async function setValue(sel, val) {
  await ev(
    "(()=>{const x=document.querySelector(" +
      JSON.stringify(sel) +
      ");x.value=" +
      JSON.stringify(val) +
      ';x.dispatchEvent(new Event("change",{bubbles:true}));})()',
  );
}
async function key(key, code, vk) {
  for (const type of ["keyDown", "keyUp"])
    await send("Input.dispatchKeyEvent", {
      type,
      key,
      code,
      text: key === "Enter" && type === "keyDown" ? "\r" : "",
      windowsVirtualKeyCode: vk,
      nativeVirtualKeyCode: vk,
    });
}
async function snap(name) {
  fs.writeFileSync(
    path.join(dir, mode + "-" + name + ".png"),
    Buffer.from(
      (await send("Page.captureScreenshot", { format: "png" })).data,
      "base64",
    ),
  );
}
const mobile = mode === "mobile",
  width = mobile ? 390 : 1360,
  height = mobile ? 844 : 880;
await send("Page.enable");
await send("Runtime.enable");
await send("Network.enable");
await send("Emulation.setDeviceMetricsOverride", {
  width,
  height,
  deviceScaleFactor: 1,
  mobile: false,
});
await send("Page.navigate", { url: pathToFileURL(path.resolve(html)).href });
for (
  let i = 0;
  i < 150 &&
  !(await ev('!!window.Morning && !!document.querySelector("#panel h3")'));
  i++
)
  await new Promise((r) => setTimeout(r, 100));
assert.match(await text(), /谁没赶上早班/);
assert.doesNotMatch(await text(), /满载|9 人迟到/);
assert.equal(
  await ev("document.documentElement.scrollWidth<=innerWidth"),
  true,
);
await snap("opening");
await key("Tab", "Tab", 9);
assert.equal(await ev("document.activeElement.dataset.site"), "home");
await key("Enter", "Enter", 13);
assert.match(await text(), /何秀兰/);
assert.match(await text(), /承租/);
await click(".pin.factory");
assert.equal(await ev('document.querySelectorAll("#roster .row").length'), 9);
await setValue("#group", "near");
assert.equal(await ev('document.querySelectorAll("#roster .row").length'), 6);
await setValue("#group", "far");
assert.equal(await ev('document.querySelectorAll("#roster .row").length'), 3);
await setValue("#attendance", "all");
assert.equal(await ev('document.querySelectorAll("#roster .row").length'), 16);
await setValue("#group", "near");
assert.equal(await ev('document.querySelectorAll("#roster .row").length'), 24);
await setValue("#group", "all");
assert.equal(await ev('document.querySelectorAll("#roster .row").length'), 40);
await click(".pin.station");
assert.match(await text(), /07:41/);
assert.match(await text(), /16 \/ 16 人 · 留站 5 人/);
await click('.entry .chips [data-person="W32"]:not(details button)');
assert.match(await text(), /08:05/);
assert.match(await text(), /满载/);
await click(".pin.junction");
assert.match(await text(), /沿街商店送货车/);
await click('[data-person="W37"]');
assert.match(await text(), /08:03/);
assert.doesNotMatch(await text(), /仍在站台/);
await click(".pin.factory");
await setValue("#attendance", "late");
await ev("window.scrollTo(0,0)");
await snap("factory");
assert.equal(await ev('document.querySelector("#count").textContent'), "4 / 4");
await click(".conclude");
await setValue('[name="capacity"]', "W37");
await setValue('[name="traffic"]', "W32");
await click("#diagnosis button");
assert.match(await text(), /再核对/);
await setValue('[name="capacity"]', "W32");
await setValue('[name="traffic"]', "W37");
await click("#diagnosis button");
assert.match(await text(), /调查完成/);
assert.match(await text(), /07:54/);
assert.match(await text(), /07:59/);
await click(".pin.home");
await click(".conclude");
assert.match(await text(), /调查完成/);
await click("#restart");
assert.equal(await ev('document.querySelector("#count").textContent'), "0 / 4");
assert.equal(errors.length, 0, JSON.stringify(errors));
assert.equal(requests.filter((u) => /^https?:/.test(u)).length, 0);
console.log(
  JSON.stringify({
    mode,
    viewport: [width, height],
    chrome: (await send("Browser.getVersion")).product,
    late: 9,
    near: 6,
    far: 3,
    checks: [
      "opening",
      "keyboard",
      "four site hit targets",
      "roster filters",
      "W32 full bus",
      "W37 junction",
      "revisit",
      "incorrect and correct diagnosis",
      "restart",
      "no external requests or exceptions",
    ],
  }),
);
ws.close();
