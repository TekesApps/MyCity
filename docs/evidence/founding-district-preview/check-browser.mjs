import assert from 'node:assert/strict';
import {readFile, writeFile} from 'node:fs/promises';
import {resolve, join} from 'node:path';
import {pathToFileURL} from 'node:url';

const [port, html, reportPath, out, mode] = process.argv.slice(2);
assert.ok(port && html && reportPath && out && ['desktop','mobile'].includes(mode),
  'Use PORT HTML RUST_REPORT OUTPUT_DIRECTORY desktop|mobile with one dedicated Chrome tab');
const report = JSON.parse(await readFile(reportPath, 'utf8'));
const url = pathToFileURL(resolve(html)).href;
const tabs = (await (await fetch('http://127.0.0.1:'+port+'/json/list')).json()).filter(t => t.type === 'page');
assert.equal(tabs.length, 1);
const ws = new WebSocket(tabs[0].webSocketDebuggerUrl);
await new Promise((ok, fail) => {ws.onopen=ok; ws.onerror=fail;});
let sequence = 0;
const pending = new Map(), requests = [], exceptions = [];
ws.onmessage = ({data}) => {
  const {id,method,params,result,error} = JSON.parse(data);
  if (id) {
    const {resolve,reject} = pending.get(id);
    pending.delete(id);
    if (error) reject(Error(error.message)); else resolve(result);
  }
  if (method === 'Network.requestWillBeSent') requests.push(params.request.url);
  if (method === 'Runtime.exceptionThrown') exceptions.push(params.exceptionDetails.text);
};
function call(method, params = {}) {
  return new Promise((resolve,reject) => {
    pending.set(++sequence, {resolve,reject});
    ws.send(JSON.stringify({id:sequence,method,params}));
  });
}
async function evaluate(expression) {
  const value = await call('Runtime.evaluate',{expression,returnByValue:true});
  if (value.exceptionDetails) throw Error(value.exceptionDetails.exception?.description || value.exceptionDetails.text);
  return value.result.value;
}
async function click(selector) {
  const point = await evaluate(`(() => {
    const e=document.querySelector(${JSON.stringify(selector)});
    e.scrollIntoView({block:'center',behavior:'instant'});
    const r=e.getBoundingClientRect(), x=r.x+r.width/2, y=r.y+r.height/2;
    return {x,y,hit:e.contains(document.elementFromPoint(x,y))};
  })()`);
  assert.ok(point.hit, selector);
  for (const type of ['mousePressed','mouseReleased'])
    await call('Input.dispatchMouseEvent',{type,x:point.x,y:point.y,button:'left',clickCount:1});
}
async function key(name, vk) {
  for (const type of ['keyDown','keyUp'])
    await call('Input.dispatchKeyEvent',{type,key:name,code:name,windowsVirtualKeyCode:vk,
      text:type==='keyDown' && name==='Enter'?'\r':''});
}
const pin = id => '[data-parcel="'+id+'"]';
async function assertPlan(card,home,work) {
  const plan = report.plans.find(p => p.home===home && p.work===work);
  const fields = await evaluate(`Object.fromEntries([...document.querySelectorAll(
    '${card} [data-field]')].map(e=>[e.dataset.field,e.innerText]))`);
  const label = id => report.parcels.find(p => p.id===id).label;
  assert.equal(fields.home,label(home)); assert.equal(fields.work,label(work));
  for (const group of ['commute','crew']) {
    assert.deepEqual(fields[group].match(/\d+/g).map(Number),
      [plan[group].served,plan[group].requested,plan[group].seconds]);
  }
  assert.match(fields.river,plan.river_preserved?/^未占用.*河岸保留/:/^已占用/);
}
try {
  const [width,height] = mode==='desktop'?[1360,900]:[390,844];
  for (const domain of ['Page','Runtime','Network']) await call(domain+'.enable');
  await call('Network.emulateNetworkConditions',{offline:true,latency:0,downloadThroughput:0,uploadThroughput:0});
  await call('Emulation.setDeviceMetricsOverride',{width,height,deviceScaleFactor:1,mobile:false});
  await call('Page.navigate',{url});
  for (let i=0;i<100;i++) {
    if (await evaluate(`location.href===${JSON.stringify(url)} && document.readyState==='complete'
      && document.querySelectorAll('[data-parcel]').length===4`)) break;
    await new Promise(ok=>setTimeout(ok,50));
  }
  assert.equal(await evaluate("document.querySelectorAll('[data-use=empty]').length"),4);
  assert.equal(await evaluate("document.querySelectorAll('[data-road-from]').length"),report.roads.length);
  assert.ok(await evaluate('document.documentElement.scrollWidth<=innerWidth'));
  await key('Tab',9);
  assert.equal(await evaluate('document.activeElement.dataset.parcel'),'west');
  await key('Enter',13);
  await click(pin('west'));
  assert.match(await evaluate("document.querySelector('#status').textContent"),/已有住宅/);
  assert.ok(await evaluate("document.querySelector('#save-plan').disabled"));
  await click(pin('mill'));
  await assertPlan('#current-plan','west','mill');
  await click('#save-plan');
  await click('#place-home'); await click(pin('bank'));
  await assertPlan('#current-plan','bank','mill');
  await click('#place-work'); await click(pin('west'));
  await assertPlan('#current-plan','bank','west');
  await assertPlan('#saved-plan','west','mill');
  await click('#save-plan');
  await click('#place-home'); await click(pin('orchard'));
  await assertPlan('#current-plan','orchard','west');
  await assertPlan('#saved-plan','bank','west');
  await evaluate('window.scrollTo(0,0)');
  assert.ok(await evaluate(`['commute','crew','river'].every(field=>{
    const r=document.querySelector('#current-plan [data-field='+field+']').getBoundingClientRect();
    return r.width>0 && r.y>=0 && r.bottom<=innerHeight;
  })`), 'Current arrival and land consequences should fit in the first viewport');
  assert.ok(await evaluate('document.documentElement.scrollWidth<=innerWidth'));
  const shot = await call('Page.captureScreenshot',{format:'png'});
  await writeFile(join(out,mode+'-layout.png'),Buffer.from(shot.data,'base64'));
  await click('#reset-plan');
  assert.equal(await evaluate("document.querySelectorAll('[data-use=empty]').length"),4);
  await assertPlan('#saved-plan','bank','west');
  await click('#clear-saved');
  assert.ok(await evaluate("document.querySelector('#saved-plan').hidden"));
  assert.deepEqual(exceptions,[]);
  assert.deepEqual(requests.filter(r=>r!==url&&!r.startsWith('data:')),[]);
  console.log(JSON.stringify({mode,width,height,chrome:(await call('Browser.getVersion')).product,
    layouts:['west/mill','bank/mill','bank/west','orchard/west'],mapPins:4,roads:report.roads.length,
    keyboard:true,conflictRejected:true,keptComparison:true,cleared:true,externalRequests:0,exceptions:0}));
} finally {
  ws.close();
}
