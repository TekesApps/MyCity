const assert = require("node:assert/strict");

global.window = {};
require("../../../playtests/mayor-commute/morning.js");
const morning = window.Morning;
const original = JSON.stringify(morning);
require("../../../playtests/mayor-commute/dispatch.js");
const { search } = window.Dispatch;

// 前两班最晚也必须在送货车进入路口前通过。第 5 分钟不在可调范围。
assert.ok(morning.buses[1].normalClearAt + 4 <= morning.truck.junctionAt);
assert.throws(() => search(5), RangeError);
const fixed = search(0);
assert.equal(fixed.tested, 1);
assert.equal(fixed.proposal, null);
assert.deepEqual(fixed.baseline.buses, morning.buses);
for (const person of fixed.baseline.people) {
  const source = morning.people.find(row => row.id === person.id);
  for (const field of ["name", "group", "homeId", "stopAt", "walkMinutes",
    "busId", "seat", "gateAt", "late", "missedBusIds"]) {
    assert.deepEqual(person[field], source[field], person.id + " " + field);
  }
}
assert.equal(search(2).proposal, null); // 徐思 07:29 才到，首班始终留一空座。
const {tested, baseline, proposal} = search();
assert.equal(tested, 25);
assert.equal(baseline.lateCount, 9);
assert.equal(proposal.lateCount, 8);
assert.deepEqual(proposal.buses.map(b => b.departAt), [449, 461, 468]);
assert.deepEqual(proposal.buses.map(b => b.delay), [0, 0, 4]);
assert.equal(proposal.totalShift, 3);
assert.deepEqual(proposal.rescuedIds, ["W32"]);
assert.deepEqual(proposal.newlyLateIds, []);

const originalRiders = morning.buses[0].passengerIds;
assert.equal(originalRiders.length, 15);
assert.deepEqual(proposal.longerWaitIds, originalRiders);
assert.deepEqual(proposal.laterArrivalIds, originalRiders);
for (const [index, person] of proposal.people.entries()) {
  const before = baseline.people[index];
  assert.equal(person.id, before.id);
  if (originalRiders.includes(person.id)) {
    assert.equal(person.gateAt - before.gateAt, 3);
    assert.equal(person.waitMinutes - before.waitMinutes, 3);
  }
}
assert.deepEqual(proposal.buses.map(b => b.capacity), [16, 16, 16]);
// 实际到站顺序依票号递增。二班末席由 W32 补上，二班站台仍有四人落班。
assert.deepEqual(proposal.buses.map(b => b.passengerIds),
  [[0, 16], [16, 32], [32, 40]].map(([start, end]) =>
    morning.people.slice(start, end).map(p => p.id)));
assert.deepEqual(proposal.buses[1].leftBehindIds, ["W33", "W34", "W35", "W36"]);
assert.equal(proposal.people.find(p => p.id === "W32").gateAt, 474);
assert.equal(JSON.stringify(morning), original);
console.log(JSON.stringify({
  tested, fixedTimetableImproves: false, baselineRecordsMatched: baseline.people.length,
  departures: proposal.buses.map(b => morning.time(b.departAt)),
  lateBefore: baseline.lateCount, lateAfter: proposal.lateCount,
  rescued: proposal.rescuedIds, newlyLate: proposal.newlyLateIds,
  waitedAndArrivedThreeMinutesLater: originalRiders.length,
}));
