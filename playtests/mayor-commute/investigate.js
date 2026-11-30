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
  const seen = new Set();
  const panel = document.querySelector("#panel");
  const notes = document.querySelector("#notes");
  const submit = document.createElement("button");
  submit.className = "action conclude";
  submit.textContent = "整理调查结论";
  submit.hidden = true;
  document.querySelector(".notebook").append(submit);
  let site = "",
    view = "brief",
    group = "all",
    attendance = "late",
    solved = false;
  const answers = {};
  const locationTitles = {
    factory: "厂门签到簿",
    home: "沿街住户登记",
    station: "站台发车记录",
    junction: "路口通行记录",
  };
  function show(title, html, focus = true) {
    panel.innerHTML = '<h3 tabindex="-1">' + title + "</h3>" + html;
    panel.scrollTop = 0;
    notes.hidden = view === "brief";
    submit.hidden = seen.size < 4 || view === "quiz" || view === "result";
    submit.textContent = solved ? "查看调查结论" : "整理调查结论";
    for (const pin of document.querySelectorAll(".pin")) {
      pin.setAttribute("aria-pressed", String(pin.dataset.site === site));
      pin.dataset.seen = seen.has(pin.dataset.site);
    }
    document.querySelector("#count").textContent = seen.size + " / 4";
    document
      .querySelectorAll("#segments i")
      .forEach((el, i) => el.classList.toggle("done", i < seen.size));
    if (focus) panel.querySelector("h3").focus({ preventScroll: true });
    if (focus && matchMedia("(max-width:820px)").matches)
      panel.closest("section").scrollIntoView({ block: "start" });
  }
  function brief(focus) {
    site = "";
    view = "brief";
    show(
      "谁没赶上早班？",
      '<blockquote class="letter"><p>“我按时出门，还是赶不上。”</p><cite>榆树街住户 · 给市长的留言</cite></blockquote>' +
        '<p>从地图上任选一处开始。查出哪些人迟到，沿着他们的行程寻找原因。</p><p class="hint">' +
        (seen.size
          ? "已查过的地点可以回访。"
          : "可以先去厂门看看，也可以先听听街上的人怎么说。") +
        "</p>",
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
    view = "site";
    site = id;
    seen.add(id);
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
        '<p class="sub">按到站先后上车。查发车时的座位和留在站台的人，再与签到簿比对。</p>' +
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
        '<p class="sub">公交和送货车共用这个路口。观察车辆进入、驶离的时间；正常通过需 1 分钟。</p>' +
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
    view = "person";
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
  function quiz() {
    site = "";
    view = "quiz";
    const select = (key, label) =>
      '<label class="question">' +
      label +
      '<select name="' +
      key +
      '" required><option value="">选择职工</option>' +
      late
        .map((p) => '<option value="' + p.id + '">' + p.name + "</option>")
        .join("") +
      "</select></label>";
    show(
      "写下你的判断",
      '<p class="sub">用两位不同职工的记录说明原因。随时可以回地图查证。</p><form id="diagnosis">' +
        select("capacity", "谁因为满载，留在站台等了下一班？") +
        select("traffic", "谁第一班就上了车，却因路口排队迟到？") +
        '<button type="submit" class="action">提交判断</button><p role="status" id="feedback"></p></form>',
    );
    for (const key of ["capacity", "traffic"])
      panel.querySelector('[name="' + key + '"]').value = answers[key] || "";
  }
  function result() {
    view = "result";
    site = "";
    const a = person(answers.capacity),
      b = person(answers.traffic);
    show(
      "调查完成",
      '<p>同一个迟到名单里，有两种不同的延误。</p><div class="entry"><strong>' +
        a.name +
        " · 没挤上车</strong>" +
        bus(a.missedBusIds[0]).id +
        " 满载留站。若首班有座，预计 " +
        time(a.firstBusGateAt) +
        " 到岗；实际 " +
        time(a.gateAt) +
        "。</div>" +
        '<div class="entry"><strong>' +
        b.name +
        " · 上车后遇堵</strong>首班即上车。若路口正常通过，预计 " +
        time(b.normalGateAt) +
        " 到岗；实际 " +
        time(b.gateAt) +
        "。</div>" +
        '<p class="hint">本次开场调查到此结束。你仍可回到地图核对其他人。</p><button class="secondary" id="restart">重新调查</button>',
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
  submit.addEventListener("click", () => (solved ? result() : quiz()));
  panel.addEventListener("click", (e) => {
    const el = e.target.closest("button");
    if (!el) return;
    if (el.dataset.person) journey(el.dataset.person);
    else if (el.dataset.inspect) inspect(el.dataset.inspect);
    else if (el.id === "restart") {
      seen.clear();
      solved = false;
      delete answers.capacity;
      delete answers.traffic;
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
    } else if (view === "quiz") {
      answers[e.target.name] = e.target.value;
      document.querySelector("#feedback").textContent = "";
    }
  });
  panel.addEventListener("submit", (e) => {
    e.preventDefault();
    const a = person(answers.capacity),
      b = person(answers.traffic);
    if (a?.cause === "capacity" && b?.cause === "traffic") {
      solved = true;
      result();
    } else
      panel.querySelector("#feedback").textContent =
        a?.cause !== "capacity"
          ? "再核对第一位职工的留站记录。"
          : "再查第二位职工上车前是否留站，以及车辆在路口停了多久。";
  });
  const canvas = document.querySelector("#drawing");
  const redraw = () => window.StreetMap.draw(canvas);
  new ResizeObserver(redraw).observe(document.querySelector("#map"));
  redraw();
  brief(false);
})();
