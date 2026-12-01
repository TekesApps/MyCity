# 从空地布置第一片城区

[下载《河岸新街区》](https://github.com/TekesApps/MyCity/releases/download/v0.5.251/MyCity-founding.html)，在浏览器离线打开。先点四块空地中的一块放住宅，再选一块放工场。保留当前布局作对照，改一处或两处选址，再决定要不要留下柳岸。地图显示西关对外入口、五段双向道路与四宗地的固定位置。此阶段是首局开工前的规划预演。[首局设计](../../first-release-game-design.md) · [#166](https://github.com/TekesApps/MyCity/issues/166)

## 实际预演

预演同一个早班：12 名职工从住宅出发，8 名外援从西关入口进场，目的地同为拟建工场。交通模型按职工、外援的顺序分配时窗内的道路容量。每组分别显示抵达人数及已获分配者的平均路程时间。柳岸的保留条件是两项用途均未占用该地块。

| 住宅／工场 | 职工到岗／平均时间 | 外援到场／平均时间 | 柳岸用地 |
|---|---|---|---|
| 西关场／磨坊坪 | 12/12，421 秒 | 5/8，574 秒 | 保留 |
| 柳岸／西关场 | 12/12，244 秒 | 8/8，75 秒 | 占用 |

保持工场在西关场，只把住宅从柳岸移到果园坡，外援仍为 8/8、75 秒；12 名职工的平均行程由 244 秒增至 312 秒，柳岸得以留用。

磨坊坪两条入向道路在一个时窗分别容纳 8 和 9 人。因此 12 名职工先行后，外援最多能到 5 人。道路时间、容量、用地与人数组合是本小开局的设计输入；所有 12 套布局均由同一 Rust 核心分配器运行。浏览器仅查对应输出，不复制路网算法。预演不创建经营档。开工拨款、真实入住和就业、实际 AI 助理、陌生玩家试玩、全城 16 GB 负载仍待后续验证。

## 复跑

```sh
cargo build --release --locked --offline -j1 -p mycity-headless --bin mycity-headless
target/release/mycity-headless founding-preview > /tmp/founding-plans.json
target/release/mycity-headless founding-preview west mill
python3 playtests/founding-district/package.py /tmp/founding-plans.json /tmp/MyCity-founding.html
python3 docs/evidence/founding-district-preview/check-cli.py target/release/mycity-headless
```

命令行 12 个单独查询逐项匹配批量输出，两组确有时间取舍；同一宗地、未知或不完整参数等 5 个拒绝样例通过，空目录保持为空。采用专用 Chrome 调试端口、单页签和已存在的输出目录，对打包 HTML 在桌面 1360×900 和窄屏 390×844 依次复跑。实测指针和键盘选址、同地拒绝、对照保留、四种布局逐项比对、清空并移除对照；同时使用第 95 日迟到城存档的独立副本，对 v0.5.247 固定程序和本版的原 `demand-refill 95 status` 回读，6200 字节输出一致。两个视口均离线，无外部请求和页面异常。初版窄屏需要滚动才能看全三项预测，调整地图高度与卡片顺序后，两种尺寸均在首屏显示全部三项。窄屏为桌面 Chrome 仿真。[验收数字与文件指纹](verification.json)

```sh
node docs/evidence/founding-district-preview/check-browser.mjs "$CHROME_PORT" /tmp/MyCity-founding.html /tmp/founding-plans.json "$OUTPUT_DIR" desktop
node docs/evidence/founding-district-preview/check-browser.mjs "$CHROME_PORT" /tmp/MyCity-founding.html /tmp/founding-plans.json "$OUTPUT_DIR" mobile
```

![保留布局后重新安置住宅和工场](layout.png)
