# 交通局长接办早班 · v0.5.250

[下载离线试玩](https://github.com/TekesApps/MyCity/releases/download/v0.5.250/MyCity-commute.html)。打开即可在简报中选「交给局长试调」或「今天照旧」。无需点地图或回答测验。地图仍展示原班记录；试排结果可展开 40 人的新旧签到，亦可重开走另一条路径。[试玩设计](../../mayor-commute-playtest.md) · [#51](https://github.com/TekesApps/MyCity/issues/51)

![窄屏试排回报及可选地图](mobile-trial.png)

## 固定开局的实际回放

复用上版 40 人与三班各 16 席的输入。局长按原票分出 5 人没挤上车、另 4 人在路口遇堵。允许前两班各延后 0–4 分钟，末班和货车时序固定。局长实际枚举 25 组，在原先准时者仍准时的条件下，先减少迟到人数，再取改动分钟数最少的排法。搜索复用原班的排队、上车与签到规则。

| 市长决定 | 迟到 | 具体得失 |
|---|---|---|
| 今天照旧 | 9 人 | 发车为 07:26、07:41、07:48。两户仍住在原住宅。 |
| 交给局长试调 | 8 人 | 首班延至 07:29，多带走徐思，二班给何小满腾出一个位子。何小满的厂门签到由 08:05 提前到 07:54。原首班 15 人各多等 3 分钟，仍均准时。车辆、座位和住宅登记均沿用原班。 |

这是独立早班的同客流试排。跨日投运、持续委托、外部模型推理和工具往返，以及陌生玩家计时均待验。正式授权见 [#45](https://github.com/TekesApps/MyCity/issues/45)，模型适配见 [#47](https://github.com/TekesApps/MyCity/issues/47)。

## 复跑记录

原班逐票检查和调度边界均通过。允许调整 0 分钟和最多 2 分钟时都找不到改善。打包 HTML 的 SHA-256 为 `6643f401528afa7cbfaafce207d6d9494c1167706898f88523518647f6a18cc5`。

Chrome 157 在 1360×880 和 390×844 离线运行了两条分支。通过键盘交办和照旧、指针打开地图和具名行程、从地图返回回报、展开 40 人对照、重开。核对所有人的原班签到、两案总数及原准时者的记录。两次均无外部请求或页面异常。窄屏为桌面 Chrome 仿真。[桌面回执](desktop-receipt.json) · [窄屏回执](mobile-receipt.json)

首轮桌面测试在核对原班签到时读到 9 条而预期 40 条。测试的单次向下键未将原生筛选器切到「全体签到」。复跑用既有的选择值及 change 事件触发页面重绘，保留逐人断言。原生菜单的系统键盘操作和实体手机未测。

```sh
node docs/evidence/mayor-commute-opening/check-records.cjs
node docs/evidence/mayor-commute-delegation/check-dispatch.cjs
python3 playtests/mayor-commute/package.py /tmp/MyCity-commute.html
```

使用带本地调试端口、只有一页的专用 Chrome；Node 需支持 WebSocket。以下命令依次打开同一个打包文件，保存实际读到的 40 条记录和三张关键画面。

```sh
node docs/evidence/mayor-commute-delegation/browser-check.mjs "$CHROME_PORT" /tmp/MyCity-commute.html "$OUTPUT_DIR" desktop
node docs/evidence/mayor-commute-delegation/browser-check.mjs "$CHROME_PORT" /tmp/MyCity-commute.html "$OUTPUT_DIR" mobile
```
