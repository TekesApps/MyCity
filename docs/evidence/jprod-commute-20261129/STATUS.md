# 家庭 7 从住宅 71 到检修场地 1591

## 正式操作

在仓库根构建程序。从准时或迟到的第 61 日原存档复制出新的城市目录，再在该副本执行下面的命令。每条命令退出后均可重新打开同一城市继续办理。

```sh
cargo build --release --locked --offline -j1 -p mycity-headless --bin mycity-headless
city=work/commute-example
cp -Rc work/finite-city-21-cycles/replay-release01/cities/on-time/continuous/world "$city"
operate() { target/release/mycity-headless finite-city "$city" commute "$@"; }
operate register gate 2 11 115050001
operate register home 1 11 115050002
operate register site 7 12 115050003
operate schedule
operate depart-on-time
operate midpoint
operate status
operate enter
operate work-midpoint
operate finish
```

`register` 的参数依次为签权角色、操作账户、入口和本次交易号。重发同一笔交易使用同一交易号。从另一副本执行 `depart-late` 可比较同一班次迟到 120 秒的后果。场地签到、成员排他、按原合同核算的实际工资和收付款均走原 Store。

## 业务范围

门 11 的持有人 2 授权住宅接入，房东 1 登记住宅 71，场地及门 12 的持有人 7 登记工作端。登记绑定现有租约 901、家庭 7、场地许可和图指纹。按检修班次里家庭所属的四名成员签发行程，步行路段 21、24 的行程时间从图分配结果计算。出发后成员由原成员账本占用，场地凭当期预约和通勤时点办理入场，工资从开始实际检查起算。

第三次自然到期的设备先停机，复核人员后提前 600 游戏秒通知班次。检查窗口为 360 秒，费率沿用每人每小时 2000 分的原合同。第三班处理检查；到期实物保养及尚欠的检查工作仍由原资产记录。市场的日配送和警务车辆路由各沿自身合同；本班步行时段的验收不包含全天混合交通拥堵。真实 16 GB 与完整 JPROD 联合预算仍待验收。

## 复验

```sh
python3 docs/evidence/jprod-commute-20261129/check_commute.py target/release/mycity-headless work/commute-rerun
```

有保留原档时，上述脚本直接检查旧两城的原票和引擎 SHA。从新签出复跑时，也可以用同一程序从开局生成这两份输入，再交给同一个检查器。命令应使用新的输出目录。

```sh
cities=work/commute-rebuilt-cities
for choice in on-time late; do
  mkdir -p "$cities/$choice/continuous"
  target/release/mycity-headless finite-city "$cities/$choice/continuous/world" "run-$choice"
done
python3 docs/evidence/jprod-commute-20261129/check_commute.py target/release/mycity-headless work/commute-rebuilt-check --cities "$cities"
```

## v0.5.243 实测记录

两份原档各自保留了 1,588 张旧交易原票及 61 份道路凭证。每份先从第 61 日逐日结算到第 90 日，再从同一预约档分开选择出发时间。四人走同一张图的 11 → 12，经过边 21、24，用时 81 游戏秒，途中工时、应计、实付和现金均保持原值。下表的工资为四人本班合计，付款方为账户 7，收款方为账户 2。

| 第 61 日原档 | 本班选择 | 出发／实际入场（游戏秒） | 每人工作秒 | 合计人秒 | 本班实付（分） | 累计实付（分） | 末笔序号 |
| --- | --- | --- | ---: | ---: | ---: | ---: | ---: |
| 准时 | 准时 | 7837719／7837800 | 360 | 1440 | 800 | 18400 | 2346 |
| 准时 | 迟到 | 7837839／7837920 | 240 | 960 | 533 | 18133 | 2346 |
| 迟到 | 准时 | 7837719／7837800 | 360 | 1440 | 800 | 18400 | 2346 |
| 迟到 | 迟到 | 7837839／7837920 | 240 | 960 | 533 | 18133 | 2346 |

两城的准时班都完成第三次检查，迟到班都完成 960 人秒、还欠 480 人秒，保留 1200/3600 分计薪余数。两种选择都保留第三次实物保养义务，设备继续停机。

每项选择分别使用原路径操作和迁移读档操作。后者在出发后第 40 秒、到岗后第 120 秒将世界目录复制到新位置，在新进程继续。每对路径的完整原票、90 份道路凭证、终态引擎与业务输出逐项相同。错误签权、错门、缺入口持有人签权和提前入场均拒绝。另从每个在途副本错过整班，核对退出、释放四个预约名额、零工资增量及重试结果。重复结薪保持原序号和余额。[逐分支结果](comparison.json)

用同一发布程序从开局另跑准时和迟到两个旧周期场景，末端 CLI 输出分别与 v0.5.239 原件逐字节相同。旧住房 18 单元的 131072 B 准入、原票 3488 B、原工时工资、缺省来源、Store 原票和有限城市 CLI 回归均通过。首次验证暴露了新通勤票的解码和游戏时点记录缺口；外置 work 保留两次失败的原存档和 stderr。发布候选从两份原档重新签权并冷开全部要求的中途位置。[程序指纹、回归及资源记录](verification.json)
