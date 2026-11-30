# 市长试玩前七分钟 · 早班调查

[下载离线试玩](https://github.com/TekesApps/MyCity/releases/download/v0.5.249/MyCity-commute.html)。保存 HTML 文件并用浏览器打开。复跑旧流程请使用上述固定版本的下载包，或在 v0.5.249 检出其 [index.html](https://github.com/TekesApps/MyCity/blob/v0.5.249/playtests/mayor-commute/index.html) 及相邻文件。当前试玩见[局长简报](../mayor-commute-delegation/STATUS.md)。开场按自己的节奏调查，不设强制倒计时。

从街区的任意标记开始。厂门签到簿可以在全体、迟到、近站和远站之间筛选；从任一姓名可查个人的到站、留站、上车、经过路口和签到时刻。站台保留每班车的上车名册；路口可查同一班车和送货车的进出时间。住宅街可查两户的居住者及权利人。访问四处后，选择两位不同职工提交归因，可返回地图找证据并重试。

![厂门签到簿与可回访的街区地图](factory.png)

## 这局使用的记录

这是独立的固定试演开局。每次打开按 40 份职工输入、三班车的座位与发车时间、路口通行时间和下车步行时间复算。各地图地点共用本次计算的同一批记录。08:00 前或正点签到算准时。普通通行与首班有座的到岗时刻只用于对照，画面上的实际签到另列。

| 核对项 | 实际结果 |
| --- | --- |
| 签到 | 40 人中 9 人迟到。近站 24 人中 6 人迟到，远站 16 人中 3 人迟到。 |
| 等不上车 | B02 在 07:41 坐满 16 席，5 人留站改乘 B03。何小满实际 08:05 到岗，若 B02 有座可在 07:54 到岗；保持原班次仅消除路口拥堵，仍要到 08:01。 |
| 上车后仍堵 | 另 4 人首次候车即乘上 B03。该车 07:52 进入路口、07:57 驶离，正常只需 1 分钟。赵蕊实际 08:03 到岗，正常通行是 07:59。 |
| 住宅 | 榆树街 12、14 号均有人居住；分别展示产权人及承租关系。40 人的住址远近分组与两户登记分开。 |

## 验收与复跑

逐人复核 FIFO、载客上限、座号、签到及两种归因。使用 Chrome 真实页面的指针命中、键盘 Tab/Enter 和筛选控件变化，核对四处可达、个人记录、错误答案可重试、正确提交、回访和重开。仓库入口实测 1360×880，打包的单文件入口另测 1360×880 和 390×844，均无外部网络请求或运行时异常。[结果、程序与下载包 SHA-256](verification.json)

```sh
node docs/evidence/mayor-commute-opening/check-records.cjs
python3 playtests/mayor-commute/package.py /tmp/MyCity-commute.html
```

浏览器复跑需带本地调试端口的 Chrome、Node（支持全局 WebSocket）及已有截图输出目录。例如用独立 Chrome 配置启动空白页面，提供其本地调试端口后运行以下命令。脚本会导航到指定的本地文件。

```sh
node docs/evidence/mayor-commute-opening/browser-check.mjs "$CHROME_PORT" /tmp/MyCity-commute.html "$OUTPUT_DIR" desktop
node docs/evidence/mayor-commute-opening/browser-check.mjs "$CHROME_PORT" /tmp/MyCity-commute.html "$OUTPUT_DIR" mobile
```

本轮已交付 #165 的开场操作原型。尚待真实陌生玩家计时试测；窄屏使用桌面 Chrome 仿真，未验证实体手机及 VoiceOver。长期经营档的公交与签到接入、公路/公交方案比选及第 7–20 分钟仍由 [#51](https://github.com/TekesApps/MyCity/issues/51)、[#79](https://github.com/TekesApps/MyCity/issues/79) 和 [#143](https://github.com/TekesApps/MyCity/issues/143) 后续跟踪。
