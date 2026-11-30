/* 周一试演的固定输入。时刻单位为午夜后的分钟，姓名与住宅登记均为虚构。 */
(() => {
  "use strict";

  const shiftStart = 8 * 60;
  const homes = [
    {
      id: "home-1",
      label: "沿街一户",
      address: "榆树街 12 号",
      residents: ["何小满", "何秀兰"],
      rightHolder: "何秀兰",
      rightType: "房屋所有权",
      workerIds: [],
    },
    {
      id: "home-2",
      label: "沿街二户",
      address: "榆树街 14 号",
      residents: ["周明远", "陆青"],
      rightHolder: "许文慧",
      rightType: "房屋所有权，周明远一户承租",
      workerIds: [],
    },
  ];

  // 姓名、住址组、到站时刻 (07:mm)、下车步行至厂门分钟数。
  // 同分钟按票号排队。沿街两户另外按住宅登记关联，住址组只反映远近。
  const tickets = [
    ["罗颖", "near", 17, 3],
    ["江良", "far", 18, 3],
    ["唐昕", "near", 18, 4],
    ["彭昭", "near", 19, 3],
    ["吴红", "far", 19, 2],
    ["刘航", "near", 20, 3],
    ["吕敏", "far", 21, 3],
    ["张霁", "near", 21, 2],
    ["梁禾", "near", 22, 4],
    ["周明远", "near", 22, 4],
    ["白帆", "far", 23, 3],
    ["沈宁", "near", 23, 3],
    ["郑岚", "far", 24, 2],
    ["龚诚", "near", 25, 3],
    ["丁蓉", "far", 26, 4],
    ["徐思", "near", 29, 3],
    ["黄勇", "far", 30, 3],
    ["秦杨", "near", 30, 2],
    ["孙琪", "far", 31, 3],
    ["王欢", "near", 31, 4],
    ["谢琦", "far", 32, 3],
    ["钱宇", "near", 32, 2],
    ["冯梅", "near", 33, 3],
    ["姚泉", "far", 33, 4],
    ["蒋秋", "near", 34, 3],
    ["潘佳", "far", 34, 3],
    ["林果", "near", 35, 2],
    ["舒捷", "near", 35, 3],
    ["马澄", "far", 36, 3],
    ["杜新", "near", 36, 4],
    ["熊伟", "far", 37, 2],
    ["何小满", "near", 38, 4],
    ["石松", "near", 38, 5],
    ["孔悦", "far", 39, 4],
    ["卫红", "near", 40, 4],
    ["陶然", "near", 41, 5],
    ["赵蕊", "far", 43, 2],
    ["高云", "near", 44, 2],
    ["顾安", "far", 46, 3],
    ["邓乐", "near", 47, 2],
  ];
  const people = tickets.map(([name, group, minute, walkMinutes], index) => {
    const id = "W" + String(index + 1).padStart(2, "0");
    const home = homes.find((item) => item.residents.includes(name));
    if (home) home.workerIds.push(id);
    return {
      id,
      name,
      group,
      homeId: home?.id ?? null,
      stopAt: 420 + minute,
      walkMinutes,
      missedBusIds: [],
      busId: null,
    };
  });

  // 三班车同一路线：站台至路口 4 分钟，正常通过 1 分钟，出口至下客点 4 分钟。
  // 最后一班实测多排 4 分钟。货车在该班之前进入同一队列。
  const truck = {
    id: "T01",
    label: "沿街商店送货车",
    junctionAt: 470,
    normalClearAt: 471,
    clearAt: 476,
  };
  const buses = [
    { id: "B01", label: "早班一车", departAt: 446, capacity: 16, delay: 0 },
    { id: "B02", label: "早班二车", departAt: 461, capacity: 16, delay: 0 },
    { id: "B03", label: "早班三车", departAt: 468, capacity: 16, delay: 4 },
  ].map((bus) => {
    const junctionAt = bus.departAt + 4;
    const normalClearAt = junctionAt + 1;
    const clearAt = normalClearAt + bus.delay;
    return {
      ...bus,
      junctionAt,
      normalClearAt,
      clearAt,
      alightAt: clearAt + 4,
      passengerIds: [],
      leftBehindIds: [],
    };
  });

  function boardPassengers(riders, services) {
    const fifo = [...riders].sort(
      (a, b) => a.stopAt - b.stopAt || a.id.localeCompare(b.id),
    );
    for (const bus of services) {
      for (const person of fifo) {
        if (person.busId || person.stopAt > bus.departAt) continue;
        if (bus.passengerIds.length === bus.capacity) {
          // 班次已满，保留这一班的站台记录，让同一人在下一班继续排队。
          bus.leftBehindIds.push(person.id);
          person.missedBusIds.push(bus.id);
          continue;
        }
        bus.passengerIds.push(person.id);
        person.busId = bus.id;
        person.seat = bus.passengerIds.length;
        person.departAt = bus.departAt;
        person.waitMinutes = bus.departAt - person.stopAt;
        person.gateAt = bus.alightAt + person.walkMinutes;
        person.late = person.gateAt > shiftStart;
      }
    }
  }

  boardPassengers(people, buses);
  // 开局的两个单因素对照：首班有座；或所乘班次路口正常。
  for (const person of people) {
    const bus = buses.find((item) => item.id === person.busId);
    const firstBus = buses.find((item) => item.id === person.missedBusIds[0]) ?? bus;
    person.normalGateAt = person.gateAt - (bus.clearAt - bus.normalClearAt);
    person.firstBusGateAt = firstBus.alightAt + person.walkMinutes;
    person.cause = "onTime";
    if (person.late) {
      if (person.firstBusGateAt <= shiftStart && person.normalGateAt > shiftStart) {
        person.cause = "capacity";
      } else if (person.normalGateAt <= shiftStart && !person.missedBusIds.length) {
        person.cause = "traffic";
      } else {
        throw new Error("试演迟到原因需要复核：" + person.id);
      }
    }
  }

  function time(minutes) {
    return [Math.floor(minutes / 60), minutes % 60]
      .map((value) => String(value).padStart(2, "0"))
      .join(":");
  }

  window.Morning = {
    id: "monday-commute-01",
    label: "周一早班 · 固定试演记录",
    shiftStart,
    boardPassengers,
    people,
    buses,
    homes,
    truck,
    time,
  };
})();
