const fs = require("node:fs");
const path = require("node:path");
const vm = require("node:vm");
const assert = require("node:assert/strict");
const context = { window: {} };
vm.runInNewContext(
  fs.readFileSync(
    path.join(__dirname, "../../../playtests/mayor-commute/morning.js"),
    "utf8",
  ),
  context,
);
const { people, buses, homes, shiftStart, truck } = context.window.Morning;
const unassigned = Array.from(people).sort(
  (a, b) => a.stopAt - b.stopAt || a.id.localeCompare(b.id),
);
assert.equal(new Set(people.map((p) => p.id)).size, 40);
assert.equal(new Set(people.map((p) => p.name)).size, 40);
for (const b of buses) {
  const eligible = unassigned.filter((p) => p.stopAt <= b.departAt);
  const boarded = eligible.slice(0, b.capacity);
  assert.deepEqual(
    Array.from(b.passengerIds),
    boarded.map((p) => p.id),
  );
  assert.deepEqual(
    Array.from(b.leftBehindIds),
    eligible.slice(b.capacity).map((p) => p.id),
  );
  for (const [index, p] of boarded.entries()) {
    assert.equal(p.seat, index + 1);
    assert.equal(p.busId, b.id);
    assert.equal(p.gateAt, b.clearAt + 4 + p.walkMinutes);
    assert.equal(p.normalGateAt, b.normalClearAt + 4 + p.walkMinutes);
    const first = buses.find((t) => t.departAt >= p.stopAt);
    assert.equal(p.firstBusGateAt, first.alightAt + p.walkMinutes);
    assert.equal(p.late, p.gateAt > shiftStart);
    unassigned.splice(unassigned.indexOf(p), 1);
  }
}
assert.equal(unassigned.length, 0);
const late = people.filter((p) => p.late);
assert.equal(late.length, 9);
for (const [group, size, delayed] of [
  ["near", 24, 6],
  ["far", 16, 3],
]) {
  assert.equal(people.filter((p) => p.group === group).length, size);
  assert.equal(late.filter((p) => p.group === group).length, delayed);
}
const left = late.filter(
  (p) =>
    p.missedBusIds.length &&
    p.firstBusGateAt <= shiftStart &&
    p.normalGateAt > shiftStart,
);
const gridlock = late.filter(
  (p) => !p.missedBusIds.length && p.normalGateAt <= shiftStart,
);
assert.equal(left.length, 5);
assert.equal(gridlock.length, 4);
assert.ok(
  left.every((p) => p.cause === "capacity") &&
    gridlock.every((p) => p.cause === "traffic"),
);
assert.ok(
  homes.length === 2 &&
    homes.every(
      (h) =>
        h.rightHolder &&
        h.workerIds.every((id) =>
          h.residents.includes(people.find((p) => p.id === id).name),
        ),
    ),
);
assert.ok(
  buses.some(
    (b) => b.junctionAt < truck.clearAt && truck.junctionAt < b.clearAt,
  ),
);
console.log(
  JSON.stringify({
    workers: 40,
    late: late.map((p) => p.name),
    nearLate: 6,
    farLate: 3,
    leftBehind: 5,
    onboardDelay: 4,
    homes: homes.length,
  }),
);
