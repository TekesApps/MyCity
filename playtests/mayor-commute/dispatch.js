/* 离线局长试排。原班次、座位、住宅和货车记录均从同一周一开局读取。 */
(() => {
  "use strict";

  const morning = window.Morning;

  function replay(firstShift, secondShift) {
    const shifts = [firstShift, secondShift, 0];
    const buses = morning.buses.map((original, index) => {
      const shift = shifts[index];
      const departAt = original.departAt + shift;
      const junctionAt = original.junctionAt + shift;
      const normalClearAt = original.normalClearAt + shift;
      const truck = morning.truck;
      const delay = junctionAt >= truck.junctionAt
        ? Math.max(0, truck.clearAt - junctionAt)
        : 0;
      const clearAt = normalClearAt + delay;
      return {
        ...original, departAt, junctionAt, normalClearAt, clearAt, delay,
        alightAt: clearAt + (original.alightAt - original.clearAt),
        passengerIds: [], leftBehindIds: [],
      };
    });
    const people = morning.people.map(({id, name, group, homeId, stopAt, walkMinutes}) =>
      ({id, name, group, homeId, stopAt, walkMinutes, missedBusIds: []})
    );
    morning.boardPassengers(people, buses);

    const rescuedIds = [], newlyLateIds = [], laterArrivalIds = [], longerWaitIds = [];
    for (const [index, person] of people.entries()) {
      const original = morning.people[index];
      if (original.late && !person.late) rescuedIds.push(person.id);
      if (!original.late && person.late) newlyLateIds.push(person.id);
      if (person.gateAt > original.gateAt) laterArrivalIds.push(person.id);
      if (person.waitMinutes > original.waitMinutes) longerWaitIds.push(person.id);
    }
    return {
      buses, people, lateCount: people.filter(person => person.late).length,
      rescuedIds, newlyLateIds, laterArrivalIds, longerWaitIds,
      totalShift: firstShift + secondShift,
    };
  }

  // 前两班各延后 0–4 分钟。即使二班延至上限，仍在货车到达时清空路口。
  function search(maxDelay = 4) {
    if (!Number.isInteger(maxDelay) || maxDelay < 0 || maxDelay > 4)
      throw new RangeError("调班上限须为 0 至 4 的整数分钟");
    const baseline = replay(0, 0);
    let proposal = null;
    let tested = 0;
    for (let first = 0; first <= maxDelay; first++) {
      for (let second = 0; second <= maxDelay; second++) {
        const run = first === 0 && second === 0 ? baseline : replay(first, second);
        tested++;
        if (run.newlyLateIds.length || run.lateCount >= baseline.lateCount) continue;
        if (!proposal || run.lateCount < proposal.lateCount ||
            (run.lateCount === proposal.lateCount && run.totalShift < proposal.totalShift))
          proposal = run;
      }
    }
    return {tested, baseline, proposal};
  }

  window.Dispatch = {search};
})();
