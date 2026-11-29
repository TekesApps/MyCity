# 同一座城市的补产、保养与日结

这是 #21 的有限操作场景。两个决定都从同一开局出发，使用已投运的工程资产、原发电机、有限库存、真实道路运输、四名电工和原城镇账本。每条命令独立打开指定存档，打印当前状态后退出。命令需要同一台主机上的本地操作者权限。

从仓库根目录构建一次。以下示例使用外置 work 下一个尚未使用的城市名称。父目录须已存在。

```sh
cargo build --release --locked -p mycity-headless --bin mycity-headless
city=work/city-21-on-time
bin=./target/release/mycity-headless
"$bin" finite-city "$city" init
"$bin" finite-city "$city" refill-on-time
"$bin" finite-city "$city" service-start
"$bin" finite-city "$city" status
"$bin" finite-city "$city" service-resume
"$bin" finite-city "$city" settle
```

| 命令 | 推进到哪里 |
| --- | --- |
| `init` | 创建城市，履行原住房、工资、公服、首批供给和工程投运操作，停在第 61,200 秒。 |
| `refill-on-time` | 第 2 日日结后启动发电机，60 秒后第二批电入库，继续结到第 4 日。 |
| `refill-late` | 改在第 3 日日结前 30 秒启动。当天结账时这批电仍在生产，第 4 日可用。另选一个新目录运行这条分支，可比较相同开局下的结果。 |
| `service-start` | 逐日真实结账，首次 30 日保养到期时停机、到场、检查与部分服务。停工后先付 1,000 分并退出场地。存档可在此移交。 |
| `service-resume` | 读档，经过 601 个游戏秒的停工空档，凭第二张场地票继续原合同。完工后退出、复位、付清，实际预订、占用并释放原两单位容量。 |
| `settle` | 第 31 日按原道路凭证和税务规则结账，读取实际发生的工料费用。 |
| `status` | 读取当前阶段、可用下一步、日结账目、库存、工资、场地及原回执。 |

每次调用使用同一存档路径。重新执行已完成的步骤会返回当前状态；同城只接受最先提交的补产决定。中途退出后可重跑原命令续办。工资和材料按实际维修进度入账，付款清偿原工资，不会再次计费。命令使用固定版本的开局和规则标识。另用新目录可从初始条件重复操作，保留先前存档以便对照。

验收要求两个独立城市分别走准时和迟到分支，比较第 3 日的真实销售、库存成本和税务结果。每一分支都要在同一存档经历第 30 日保养停工与冷开续办、第 31 日日结。检查越序调用、重复执行、道路原凭证、复位后的实际容量、分和毫 Q 的守恒。完整 #21 的其他城市、工程和财务反馈继续按父合同跟踪。

两种补产决定的第 3 日销售量分别为 100 和 68。最终两条路径均确认 8,825 分保养费用。[发布版逐阶段基准](evidence/finite-city-scenario-20261128/STATUS.md)。

在项目现有 HP P900 验收环境，可从仓库根直接复跑两条分支。测试会创建独立城市，并保留每次进程的输出和退出记录。

```sh
mkdir -p work/finite-city-acceptance
MYCITY_FINITE_SCENARIO_ROOT="$PWD/work/finite-city-acceptance" \
  cargo test --release --locked --offline -j1 -p mycity-headless \
    --test finite_city_scenario -- --test-threads=1 --nocapture
```

### 从第 31 日原档续聘和补产

在已经完成 `settle` 的城市运行以下命令。若要比较两个选择，先在 CLI 退出后复制这份第 31 日存档，每个副本选择一次。`status` 的 `renewed_payroll` 对应新合同 23，`payroll` 仍可核对合同 21；`cycle2_market` 显示第 32、36、37 日的市场原票摘要。

```sh
"$bin" finite-city "$city" renew-on-time
"$bin" finite-city "$city" status
"$bin" finite-city "$city" operate
```

`renew-on-time` 当日续聘并启动第三批发电。`renew-late` 先结第 32 日，再续聘，在第 36 日日结前 30 秒开机。两条命令都停在发电在制阶段。下次启动 CLI 时，`operate` 按实际到期时刻入库，逐日结至第 37 日。旧合同的工资、停工空档和原资产第一次保养均可回查。[第二周期的设计与验收范围](finite-city-second-cycle.md)

### 办理第二次保养

在同一城市完成 `operate` 后继续。原项目在投运后 60 日到期。此时第一周期的电气资格与现场票已到期，原工程容量由 2 降为 0。

```sh
"$bin" finite-city "$city" second-outage
"$bin" finite-city "$city" second-start     # 当期班组尚未核准，返回 Unauthorized
"$bin" finite-city "$city" second-crew
"$bin" finite-city "$city" status
```

`second-crew` 记录当期四人的电气复核结果，凭新票进入原场地。查看 `second_material_short`。若为 true，此时 `second-start` 返回 Stock。用下面两条命令由公司 7 订购实际缺口、承包方 4 确认交货。订货和收货之间可以退出。若库存已足，直接进入维修。

```sh
"$bin" finite-city "$city" second-order
"$bin" finite-city "$city" second-receive
```

```sh
"$bin" finite-city "$city" second-start
"$bin" finite-city "$city" status
"$bin" finite-city "$city" second-finish
"$bin" finite-city "$city" close-cycle
```

`second-start` 停在本次已工作 2161 秒的现场，期间巡检完成，服务仍在进行。下次冷开后 `second-finish` 完成余下 1799 秒，安全退出、支付本期实薪、恢复设备，并实际预订、占用、释放两单位容量。`close-cycle` 办理第 61 日日结。两期累计工时工资见 `labor`；在 `maintenance` 核对两次巡检与保养计数，在 `material_purchase` 核对本期采购原票、两批原料与余量。

### 从开局连续运行两个周期，或在中途退出后继续

选两个新目录，用固定版本的 `mycity-headless` 各启动一个进程。每个进程持有自己的 Store，从开局运行至第 61 日日结。

```sh
"$bin" finite-city work/two-cycles-early run-on-time
"$bin" finite-city work/two-cycles-late run-late
```

`run-on-time` 两次均选择准时，`run-late` 两次均选择迟到。它们调用上文相同的补产、用工、场地、采购、维修及市场命令。手动在第一与第二周期分别选择不同策略时，可继续使用逐步命令。

中途结束进程后，先用 `status` 检查原目录，再重跑同一条 `run-on-time` 或 `run-late`。已选定的分支、已成交的原票和在制责任都从现有存档恢复。结清后再次运行返回同一终态。

按下面的命令复验中断恢复，在一个新的证据目录中保留连续和中断城市、每次中断位置、原票比较结果及完整两期存档。脚本只终止它自己启动的 CLI 子进程。

```sh
python3 docs/evidence/finite-city-two-cycles-20261129/check_recovery.py \
  "$bin" work/two-cycles-verification
```
