/* Street artwork uses a 1000 × 640 logical viewport shared with the location pins. */
(() => {
  function draw(canvas) {
    const bounds = canvas.getBoundingClientRect();
    const width = bounds.width || 1000;
    const height = width * 0.64;
    const ratio = window.devicePixelRatio || 1;
    canvas.style.aspectRatio = "1000 / 640";
    canvas.width = Math.round(width * ratio);
    canvas.height = Math.round(height * ratio);
    const g = canvas.getContext("2d");
    g.setTransform(canvas.width / 1000, 0, 0, canvas.height / 640, 0, 0);

    function rect(x, y, w, h, color) {
      g.fillStyle = color;
      g.fillRect(x, y, w, h);
    }
    function shape(points, fill, stroke, weight = 1) {
      g.beginPath();
      points.forEach(([x, y], i) => (i ? g.lineTo(x, y) : g.moveTo(x, y)));
      g.closePath();
      g.fillStyle = fill;
      g.fill();
      if (stroke) {
        g.strokeStyle = stroke;
        g.lineWidth = weight;
        g.stroke();
      }
    }
    function line(x, y, xx, yy, color, weight = 1) {
      g.beginPath();
      g.moveTo(x, y);
      g.lineTo(xx, yy);
      g.strokeStyle = color;
      g.lineWidth = weight;
      g.stroke();
    }
    function oval(x, y, rx, ry, color) {
      g.beginPath();
      g.ellipse(x, y, rx, ry, 0, 0, Math.PI * 2);
      g.fillStyle = color;
      g.fill();
    }
    function tree(x, y, size) {
      const colors = [
        ["#73947b", "#94b193", "#afc7a3"],
        ["#889a73", "#aab88a", "#c5cc9b"],
        ["#668e7e", "#8bb29c", "#a6c6ae"],
      ][Math.abs(Math.round(x + y)) % 3];
      oval(x + 6, y + 3, size * 0.94, size * 0.43, "#536c592b");
      line(x, y, x - 1, y - size, "#876e53", 2.5);
      oval(x - 2, y - size, size, size * 0.86, colors[0]);
      oval(
        x - size * 0.25,
        y - size * 1.24,
        size * 0.89,
        size * 0.74,
        colors[1],
      );
      oval(
        x - size * 0.48,
        y - size * 1.43,
        size * 0.47,
        size * 0.36,
        colors[2],
      );
    }
    function block(x, y, w, d, h, roof, front, side) {
      const top = y - h;
      shape(
        [
          [x, y],
          [x + w, y],
          [x + w + 13, y + d + 9],
          [x + 9, y + d + 9],
        ],
        "#665f4e26",
      );
      shape(
        [
          [x - 4, top + d],
          [x + w - 4, top + d],
          [x + w, y + d],
          [x, y + d],
        ],
        front,
      );
      shape(
        [
          [x + w - 4, top],
          [x + w, y],
          [x + w, y + d],
          [x + w - 4, top + d],
        ],
        side,
      );
      rect(x - 4, top, w, d, roof);
      return top;
    }
    function house(x, y, w, d, h, palette) {
      const [lit, shade, wall] = palette;
      const top = block(x, y, w, d, h, lit, wall, "#aa977f");
      const ridge = top + d * 0.43 - 5;
      shape(
        [
          [x - 7, top - 2],
          [x + w - 3, top - 2],
          [x + w - 12, ridge],
          [x + 3, ridge],
        ],
        lit,
      );
      shape(
        [
          [x + 3, ridge],
          [x + w - 12, ridge],
          [x + w - 2, top + d + 2],
          [x - 6, top + d + 2],
        ],
        shade,
      );
      line(x + 3, ridge, x + w - 12, ridge, "#f0d9b9", 1.4);
      for (let wx = x + 5; wx < x + w - 9; wx += 15) {
        rect(wx, top + d + 6, 7, 8, "#6d807c");
        rect(wx, top + d + 6, 3, 3, "#b7ccc1");
        rect(wx - 1, top + d + 14, 9, 1.4, "#efe3cc");
      }
      rect(x + w - 17, y + d - 12, 7, 12, "#776853");
      rect(x + w - 21, top + 3, 5, 8, "#98775f");
      rect(x + w - 22, top + 2, 6, 3, "#ebceb1");
    }
    const clay = ["#dfad88", "#c48668", "#f3ddbd"];
    const sage = ["#adb9a4", "#819682", "#e1d8bc"];
    const slate = ["#a5b5b4", "#849b9d", "#eee3cb"];
    function car(x, y, color, length = 18) {
      rect(x + 2, y + 3, length, 8, "#5c645c3b");
      rect(x, y + 1, length, 7, color);
      rect(x + 2, y, length - 4, 9, color);
      rect(x + 5, y + 1, length - 10, 6, "#61797b");
      rect(x + 7, y + 1, length - 14, 6, color);
      rect(x + length - 2, y + 1, 2, 2, "#f4e7bb");
    }
    function person(x, y, color) {
      oval(x + 1.5, y + 1, 2.7, 1.3, "#54544a45");
      line(x - 1, y - 3, x - 1, y, "#52574f", 1.3);
      line(x + 1, y - 3, x + 1, y, "#52574f", 1.3);
      oval(x, y - 4, 2.1, 3, color);
      oval(x - 0.3, y - 7.1, 1.6, 1.6, "#ae815e");
      oval(x - 0.6, y - 8, 1.45, 0.95, "#5c584e");
    }

    rect(0, 0, 1000, 640, "#e5e1ce");
    g.translate(500, 320);
    g.rotate(-0.153);
    g.translate(-500, -320);
    // Parcel edges and narrow residential lanes follow the same street grid.
    for (const y of [-25, 102, 437]) {
      rect(-90, y, 1210, 22, "#d2cdbd");
      rect(-90, y + 4, 1210, 14, "#e9e4d5");
    }
    for (const x of [77, 291, 457, 680, 988]) {
      rect(x, -95, 18, 620, "#d4cdbd");
      rect(x + 3, -95, 12, 620, "#efe7d9");
    }
    for (let row = 0; row < 2; row++) {
      for (let i = -1; i < 11; i++) {
        const x = i * 102 + 12,
          y = row * 115 - 46;
        rect(x, y + 7, 77, 75, "#cbd2b7");
        rect(x + 6, y + 12, 65, 64, "#d9dcc4");
        house(
          x + 9,
          y + 24,
          42 + (((i % 3) + 3) % 3) * 5,
          24,
          17,
          [sage, slate, clay][(i + row + 3) % 3],
        );
        tree(x + 67, y + 67, 8);
      }
    }
    rect(104, 155, 177, 145, "#bac7a6");
    rect(110, 161, 165, 135, "#d6d8b9");
    for (const x of [120, 204]) {
      rect(x + 21, 217, 11, 84, "#eae0ca");
      house(x, 213, 62, 38, 28, x === 120 ? clay : sage);
      line(x, 282, x + 18, 282, "#a99e7e", 3);
      line(x + 37, 282, x + 59, 282, "#a99e7e", 3);
      tree(x + 7, 274, 9);
    }
    house(-20, 216, 64, 33, 21, slate);
    house(319, 180, 75, 36, 31, slate);
    house(482, 178, 60, 36, 22, clay);
    for (const [x, y, s] of [
      [48, 264, 13],
      [107, 194, 11],
      [251, 179, 13],
      [316, 257, 12],
      [381, 248, 10],
      [444, 217, 14],
      [514, 268, 11],
    ])
      tree(x, y, s);

    // The rectangular courtyard, roof lights and open roller doors identify the works.
    rect(705, 151, 262, 148, "#b6bbab");
    rect(710, 156, 252, 138, "#d1cfc0");
    block(731, 173, 174, 62, 35, "#9db4ae", "#c4c4af", "#9b9e90");
    for (let x = 728; x < 898; x += 29) {
      shape(
        [
          [x, 137],
          [x + 18, 134],
          [x + 18, 197],
          [x, 201],
        ],
        "#b9c9bc",
      );
      shape(
        [
          [x + 18, 134],
          [x + 25, 139],
          [x + 25, 199],
          [x + 18, 197],
        ],
        "#809b95",
      );
    }
    for (const x of [742, 780, 818, 856]) {
      rect(x, 209, 24, 24, "#657775");
      for (let yy = 212; yy < 230; yy += 4)
        line(x + 2, yy, x + 22, yy, "#93a49b");
      rect(x - 2, 232, 28, 3, "#e9dbc0");
    }
    block(914, 169, 31, 42, 14, "#c7bea7", "#b6a78f", "#a69885");
    for (let x = 714; x < 962; x += 12) {
      if (x > 780 && x < 837) continue;
      line(x, 290, x, 282, "#8f9c8f", 1.6);
      line(x, 285, x + 11, 285, "#a5ac9b");
    }
    for (const [x, y] of [
      [746, 260],
      [754, 261],
      [892, 252],
      [900, 259],
    ]) {
      rect(x, y, 6, 5, "#ad8f67");
      line(x + 3, y, x + 3, y + 5, "#dcc6a1");
    }

    // Boulevard and crossing. Draw markings before vehicles and passengers.
    rect(-100, 299, 1220, 64, "#c8bfad");
    rect(-100, 301, 1220, 60, "#eee5d2");
    rect(-100, 311, 1220, 40, "#a7aaa1");
    rect(565, -110, 55, 636, "#ede5d3");
    rect(572, -110, 41, 636, "#a7aaa1");
    rect(562, 311, 62, 40, "#a7aaa1");
    g.setLineDash([10, 11]);
    line(-110, 331, 553, 331, "#e9debe", 1.7);
    line(635, 331, 1120, 331, "#e9debe", 1.7);
    line(592, -95, 592, 294, "#eee3c8", 1.7);
    line(592, 367, 592, 520, "#eee3c8", 1.7);
    g.setLineDash([]);
    for (const x of [556, 621]) {
      for (let y = 315; y < 350; y += 6) rect(x, y, 7, 3, "#f7edda");
    }
    for (const y of [302, 353]) {
      for (let x = 575; x < 612; x += 6) rect(x, y, 3, 7, "#f7edda");
    }
    for (const [x, y] of [
      [551, 306],
      [626, 355],
    ]) {
      line(x, y, x - 1, y - 13, "#606e64", 1.6);
      rect(x - 3, y - 17, 4.4, 8, "#5d6862");
      oval(x - 0.8, y - 15, 1, 1, "#e1a47c");
    }
    for (const [x, c] of [
      [489, "#d5aa67"],
      [520, "#c78572"],
      [649, "#778d94"],
      [677, "#d7cbb0"],
      [880, "#c78b72"],
      [180, "#ebe0bc"],
    ])
      car(x, 335, c);
    car(72, 317, "#879e8d");
    car(699, 317, "#c18c69");
    rect(464, 335, 21, 10, "#e1d5b7");
    rect(459, 335, 7, 10, "#8e9b8b");
    rect(459, 337, 3, 6, "#586f72");
    // Station canopy, a waiting line and a full-size city bus.
    rect(355, 303, 55, 6, "#c8baa2");
    for (const x of [358, 378, 400]) line(x, 307, x, 294, "#668176", 2);
    shape(
      [
        [353, 294],
        [399, 294],
        [405, 299],
        [357, 299],
      ],
      "#709789",
    );
    line(358, 299, 405, 299, "#4f776d", 2);
    for (let i = 0; i < 8; i++)
      person(
        404 + i * 4.3,
        307 + (i % 2) * 2,
        ["#7b8068", "#c58966", "#718c93"][i % 3],
      );
    rect(392, 317, 51, 12, "#57766a3d");
    rect(389, 314, 51, 13, "#537b6e");
    rect(392, 313, 45, 7, "#a9bd9f");
    rect(392, 321, 44, 4, "#c8d9c4");
    for (let x = 394; x < 433; x += 6) rect(x, 320, 4, 4, "#536d6b");
    rect(435, 315, 3, 8, "#526d69");
    for (const x of [398, 430]) oval(x, 327, 2.5, 1.5, "#4f5952");

    // Shopfront opposite the intersection, with a striped awning and delivery bay.
    rect(634, 366, 121, 69, "#d5cbb6");
    block(658, 392, 89, 32, 24, "#baae97", "#e1cdaa", "#b8ac94");
    rect(660, 370, 78, 22, "#c9bea3");
    rect(663, 398, 71, 6, "#e8dac0");
    for (let x = 662; x < 738; x += 9) rect(x, 401, 5, 7, "#bc8067");
    for (let x = 665; x < 734; x += 14) rect(x, 409, 10, 12, "#7f9894");
    rect(635, 380, 13, 23, "#c1ad85");
    rect(636, 382, 11, 14, "#ebdfc4");
    rect(636, 398, 11, 6, "#79918c");
    for (const [x, y, s] of [
      [30, 399, 13],
      [59, 404, 10],
      [272, 397, 11],
      [312, 386, 10],
      [366, 391, 13],
      [483, 409, 12],
      [785, 394, 13],
      [931, 374, 12],
    ])
      tree(x, y, s);
    for (const [x, y, w] of [
      [-18, 410, 52],
      [106, 407, 55],
      [180, 410, 53],
      [395, 407, 49],
      [822, 401, 63],
      [1000, 402, 74],
    ])
      house(x, y, w, 27, 18, slate);

    // The lower bank carries a continuous towpath and reeds, fading into open water.
    const bank = [
      [-120, 508],
      [62, 501],
      [197, 477],
      [330, 472],
      [450, 489],
      [573, 512],
      [680, 521],
      [810, 509],
      [960, 472],
      [1120, 462],
    ];
    const bankStrip = (offset, color) =>
      shape(
        [...bank.map(([x, y]) => [x, y + offset]), [1150, 850], [-150, 850]],
        color,
      );
    bankStrip(-12, "#bdcbb0");
    bankStrip(6, "#f0e5c9");
    bankStrip(12, "#acb99d");
    bankStrip(21, "#e4d8b9");
    bankStrip(26, "#9abbb3");
    bankStrip(30, "#aecbc2");
    for (let i = 0; i < 108; i++) {
      const x = ((i * 137) % 1173) - 90,
        y = 552 + ((i * 41) % 151);
      line(x, y, x + 6 + (i % 14), y - 0.8, "#cbded2", 1);
    }
    for (const [x, y, s] of [
      [8, 482, 13],
      [40, 480, 11],
      [95, 478, 15],
      [192, 458, 13],
      [225, 460, 10],
      [315, 454, 12],
      [357, 455, 10],
      [425, 461, 14],
      [470, 470, 12],
      [541, 483, 14],
      [655, 499, 14],
      [702, 494, 11],
      [771, 487, 15],
      [811, 481, 10],
      [901, 459, 12],
      [947, 449, 14],
    ])
      tree(x, y, s);
    for (const [x, y] of [
      [229, 486],
      [251, 483],
      [681, 532],
      [708, 530],
      [914, 500],
    ]) {
      for (let j = 0; j < 6; j++)
        line(x + j * 2, y, x + j * 2 - 2, y - 4 - (j % 3), "#91a589", 1.2);
    }
  }
  window.StreetMap = { draw };
})();
