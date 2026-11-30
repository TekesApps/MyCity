(() => {
  "use strict";
  const { people, buses, homes, truck, time, shiftStart } = window.Morning;
  const late = people.filter((p) => p.late);
  const person = (id) => people.find((p) => p.id === id);
  const bus = (id) => buses.find((b) => b.id === id);
  const groupName = (p) => (p.group === "near" ? "近站" : "远站");
  const chips = (ids) =>
    '<div class="chips">' +
    ids
      .map(
        (id) =>
          '<button class="chip" data-person="' +
          id +
          '">' +
          person(id).name +
          "</button>",
      )
      .join("") +
    "</div>";
  const panel = document.querySelector("#panel");
  const notes = document.querySelector("#notes");
  let site = "", decision = "pending", report;
  let group = "all", attendance = "late";
  const locationTitles = {
    factory: "厂门签到簿",
    home: "沿街住户登记",
    station: "站台发车记录",
    junction: "路口通行记录",
  };
  function show(title, html, focus = true) {
    panel.innerHTML = '<h3 tabindex="-1">' + title + "</h3>" + html;
    panel.scrollTop = 0;
    notes.hidden = !site;
    document.querySelector("#backmap").hidden = !site;
    panel.dataset.decision = decision;
    for (const pin of document.querySelectorAll(".pin"))
      pin.setAttribute("aria-pressed", String(pin.dataset.site === site));
    if (focus) panel.querySelector("h3").focus({ preventScroll: true });
    if (focus && matchMedia("(max-width:820px)").matches)
      panel.closest("section").scrollIntoView({ block: "start" });
  }
  function brief(focus) {
    site = "";
    if (decision !== "pending") return outcome(focus);
    const leftBehind = late.filter((p) => p.cause === "capacity").length;
    const onBoard = late.filter((p) => p.cause === "traffic").length;
    show(
      "市长，建议先调早班车",
      `<p>今天 ${people.length} 名职工中有 <strong>${late.length} 人迟到</strong>。${leftBehind} 人在站台没挤上车，另 ${onBoard} 人上了车，却堵在路口。</p>
       <p>让我用今天的客流试调一次发车时间。不加车，两户人家都能留下。</p>
       <button class="action" id="delegate">交给局长试调</button>
       <button class="secondary" id="hold">今天照旧</button>`,
      focus,
    );
  }
  function outcome(focus) {
    const baseline = report?.baseline;
    const trial = report?.proposal;
    const after = trial?.lateCount ?? late.length;
    const counts = `<div class="stats"><div><strong data-late-before>${late.length}</strong><small>原班迟到人数</small></div><div><strong data-late-after>${after}</strong><small>${decision === "hold" ? "照旧" : "试排"}迟到人数</small></div></div>`;
    const restart = '<button class="secondary" id="restart">重开同一早班</button>';
    if (decision === "hold") {
      show("今天按原班发车", counts + `<p>沿街两户照常居住。站台和路口的延误都还在。</p>` + restart, focus);
      return;
    }
    if (!trial) {
      show("局长回报 · 保留原班", counts + "<p>在现有三班车内，没有找到能减少迟到且让原来准时的人仍准时的排法。</p>" + restart, focus);
      return;
    }
    const shifts = trial.buses.flatMap((trip, i) =>
      trip.departAt === buses[i].departAt ? [] :
        [`${trip.label}从 ${time(buses[i].departAt)} 调到 ${time(trip.departAt)}`]);
    const waitExtra = trial.people.flatMap((r, i) =>
      r.waitMinutes > baseline.people[i].waitMinutes ? [r.waitMinutes - baseline.people[i].waitMinutes] : []);
    const waitCost = waitExtra.every(m => m === waitExtra[0])
      ? `各多等 ${waitExtra[0]} 分钟` : `最多多等 ${Math.max(...waitExtra)} 分钟`;
    const rows = trial.people.map((r, i) => {
      const before = baseline.people[i];
      return `<tr data-worker="${r.id}"><th scope="row">${r.name}</th><td data-before>${time(before.gateAt)}</td><td data-after>${time(r.gateAt)}</td></tr>`;
    }).join("");
    show(
      "局长回报 · 试排结果",
      counts + `<p>${shifts.join("、")}。${trial.rescuedIds.map(id => person(id).name).join("、")}赶上了早班。</p>
        <p>${waitExtra.length ? `${waitExtra.length} 人${waitCost}` : "没有人多等车"}，原先准时的人仍然准时。沿街两户都能留下。</p>
        <details id="comparison"><summary>查看 ${people.length} 人的签到对照</summary>
        <table><thead><tr><th>职工</th><th>原班签到</th><th>试排签到</th></tr></thead><tbody>${rows}</tbody></table></details>` + restart,
      focus,
    );
  }
  function roster() {
    const list = people.filter(
      (p) =>
        (attendance === "all" || p.late) &&
        (group === "all" || p.group === group),
    );
    return (
      '<p class="hint">共 ' +
      list.length +
      " 人 · 点姓名核对个人行程</p>" +
      list
        .map(
          (p) =>
            '<div class="row"><button class="linkbtn" data-person="' +
            p.id +
            '">' +
            p.name +
            "</button><span>" +
            groupName(p) +
            '</span><span class="mono">' +
            time(p.gateAt) +
            '</span><span class="' +
            (p.late ? "late" : "") +
            '">' +
            (p.late ? "迟到" : "准时") +
            "</span></div>",
        )
        .join("")
    );
  }
  function inspect(id) {
    site = id;
    let body;
    if (id === "factory") {
      body =
        '<p class="sub">开班 ' +
        time(shiftStart) +
        ' · 签到时间晚于开班即为迟到。</p><div class="stats"><div><strong>' +
        people.length +
        "</strong><small>当班职工</small></div><div><strong>" +
        late.length +
        "</strong><small>迟到</small></div><div><strong>" +
        (people.length - late.length) +
        "</strong><small>准时</small></div></div>" +
        '<div class="filters"><select id="group" aria-label="住址组"><option value="all">全部住址</option><option value="near">近站组</option><option value="far">远站组</option></select><select id="attendance" aria-label="签到范围"><option value="late">只看迟到</option><option value="all">全体签到</option></select></div><div id="roster">' +
        roster() +
        "</div>";
    } else if (id === "station") {
      body =
        '<p class="sub">周一原班按到站先后上车。每班记录了上车和留站的人。</p>' +
        buses
          .map(
            (b) =>
              '<div class="entry"><strong>' +
              time(b.departAt) +
              " · " +
              b.id +
              " " +
              b.label +
              "</strong>已上车 " +
              b.passengerIds.length +
              " / " +
              b.capacity +
              " 人 · 留站 " +
              b.leftBehindIds.length +
              " 人" +
              (b.leftBehindIds.length
                ? '<div class="hint">未能上这班车</div>' +
                  chips(b.leftBehindIds)
                : "") +
              "<details><summary>随车名册</summary>" +
              chips(b.passengerIds) +
              "</details></div>",
          )
          .join("");
    } else if (id === "junction") {
      body =
        '<p class="sub">周一公交和送货车共用这个路口。正常通过需要 1 分钟。</p>' +
        [...buses, truck]
          .sort((a, b) => a.junctionAt - b.junctionAt)
          .map(
            (b) =>
              '<div class="entry"><strong>' +
              b.id +
              " · " +
              b.label +
              "</strong>" +
              time(b.junctionAt) +
              " 进入 → " +
              time(b.clearAt) +
              " 驶离 · 共 " +
              (b.clearAt - b.junctionAt) +
              " 分钟" +
              (b.passengerIds && b.clearAt > b.normalClearAt
                ? '<div class="hint">通过时已在车上的职工</div>' +
                  chips(b.passengerIds)
                : "") +
              "</div>",
          )
          .join("");
    } else {
      body =
        '<p class="sub">路口旁的两户住宅仍有人居住。住址分组涵盖整个街区；下面两条是沿街门牌登记。</p>' +
        homes
          .map(
            (h) =>
              '<div class="entry"><strong>' +
              h.address +
              "</strong>现住：" +
              h.residents.join("、") +
              "<br>权利人：" +
              h.rightHolder +
              '<br><span class="hint">' +
              h.rightType +
              '</span><div class="hint">本户早班职工</div>' +
              chips(h.workerIds) +
              "</div>",
          )
          .join("");
    }
    show(locationTitles[id], body);
    if (id === "factory") {
      document.querySelector("#group").value = group;
      document.querySelector("#attendance").value = attendance;
    }
  }
  function journey(id) {
    const p = person(id),
      b = bus(p.busId);
    const missed = p.missedBusIds.map((k) => [
      time(bus(k).departAt),
      k + " 满载，仍在站台",
    ]);
    const entries = [
      [time(p.stopAt), "到站排队"],
      ...missed,
      [time(b.departAt), b.id + " 上车 · 第 " + p.seat + " 席"],
      [time(b.junctionAt), "随车进入路口"],
      [time(b.clearAt), "公交驶离路口"],
      [time(b.alightAt), "下车，步行 " + p.walkMinutes + " 分钟"],
      [
        time(p.gateAt),
        "厂门签到 · " +
          (p.late ? "迟到 " + (p.gateAt - shiftStart) + " 分钟" : "准时"),
      ],
    ];
    show(
      p.name + "的早班行程",
      '<p class="sub">' +
        p.id +
        " · " +
        groupName(p) +
        "组 · 开班 " +
        time(shiftStart) +
        "</p>" +
        entries
          .map(
            (e) =>
              '<div class="row"><b>' +
              e[0] +
              "</b><span>" +
              e[1] +
              "</span></div>",
          )
          .join("") +
        "<h4>核对原始记录</h4>" +
        ["station", "junction", "factory"]
          .map(
            (k) =>
              '<button class="secondary" data-inspect="' +
              k +
              '">' +
              locationTitles[k] +
              "</button>",
          )
          .join(""),
    );
  }
  document
    .querySelectorAll(".pin")
    .forEach((el) =>
      el.addEventListener("click", () => inspect(el.dataset.site)),
    );
  document.querySelector("#backmap").addEventListener("click", () => {
    const target =
      document.querySelector('.pin[aria-pressed="true"]') ||
      document.querySelector(".pin");
    target.focus({ preventScroll: true });
    document.querySelector(".atlas").scrollIntoView({ block: "center" });
  });
  notes.addEventListener("click", () => brief(true));
  panel.addEventListener("click", (e) => {
    const el = e.target.closest("button");
    if (!el) return;
    if (el.dataset.person) journey(el.dataset.person);
    else if (el.dataset.inspect) inspect(el.dataset.inspect);
    else if (el.id === "delegate" || el.id === "hold") {
      decision = el.id === "delegate" ? "trial" : "hold";
      if (decision === "trial") report = window.Dispatch.search();
      brief(true);
    } else if (el.id === "restart") {
      decision = "pending";
      report = undefined;
      group = "all";
      attendance = "late";
      brief(true);
    }
  });
  panel.addEventListener("change", (e) => {
    if (e.target.id === "group" || e.target.id === "attendance") {
      group = panel.querySelector("#group").value;
      attendance = panel.querySelector("#attendance").value;
      panel.querySelector("#roster").innerHTML = roster();
    }
  });
  const canvas = document.querySelector("#drawing");
  const redraw = () => window.StreetMap.draw(canvas);
  new ResizeObserver(redraw).observe(document.querySelector("#map"));
  redraw();
  brief(false);
})();
