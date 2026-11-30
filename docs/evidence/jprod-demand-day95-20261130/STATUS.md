# 第 95 日原档按第 94 日销售缺口继续补货

从 v0.5.246 已结清税款的两份第 95 日原档续办。使用 `demand-refill 95` 选择开局日，程序读取本城第 94 日销售原票 21030094，以原票的未满足需求量决定采购。旧的 `demand-refill STEP` 继续办理第 93 日开局。

## 操作和读档

在仓库根目录使用新的副本目录。输入来自[上一轮补货验收](../jprod-demand-refill-20261130/STATUS.md)，也可以按该记录从第 93 日复建。

```sh
set -e
cargo build --release --locked --offline -j1 -p mycity-headless --bin mycity-headless
mkdir work/demand-day95-demo
for city in on-time late; do
  world="work/demand-day95-demo/$city"
  cp -Rc "work/jprod-demand/final01/$city-same-store/world" "$world"
  act() { target/release/mycity-headless finite-city "$world" demand-refill 95 "$@"; }
  act order
  if [ "$city" = late ]; then
    act receive
    act equip
    act hire
    act start
    act work-midpoint
  fi
  act sell
  if [ "$city" = late ]; then act release; fi
  act close-97
done
```

在迟到城 `order` 或 `work-midpoint` 完成后退出，复制整个世界目录，使用新路径运行 `demand-refill 95 status`。两个存档点分别从 `receive` 和 `sell` 继续。以下命令从各自的原档单独复跑每条路径，并核对第 97 日终态。

```sh
python3 docs/evidence/jprod-demand-refill-20261130/check_demand.py target/release/mycity-headless work/demand-day95-check --opening-day 95
```

## 双城账目

| 记录 | 准时城 | 迟到城 |
| --- | ---: | ---: |
| 第 94 日市场需求／实销／未满足 | 0／0／0 | 100／37／63 |
| 第 95 日企业原料／成品库存 | 0／0 | 0／0 |
| 本轮订货及交割数量／货款 | 0／0 分 | 63／26 分 |
| 设备 81 当班占用／实际工时／实付工资 | 0／0 小时／0 分 | 2／8 小时／80 分 |
| 第 96 日参考需求／可成交报价下的市场需求 | 100／0 | 100／100 |
| 第 96 日实产／实销／未满足 | 0／0／0 | 63／63／37 |
| 销售收入／运费／用电费 | 0／0／0 分 | 630／441／63 分 |
| 第 96 日应税利润／计税 | 0／0 分 | 461／230 分 |
| 第 97 日实缴／企业期末现金 | 0／49630 分 | 230／49361 分 |

准时城继续空班，生产原料和成品保持为零，设备 81 空闲。迟到城订单 115055001 从供应商批次 5 的偏移 37 起订 63 单位，交割原票 115055002 将原料和 26 分成本转入企业库存 15。两张连续订单累计采购 100 单位，原批次累计成本 40 分。生产合同 27 使用本轮占满设备的令牌。工资中 50 分进入产品成本，30 分计为闲置工时费用；运费由买方支付。销售后设备归还，企业原料和成品均为零，迟到城电库存由 200000 降至 137000。

迟到城分别从订货待交割和 13:00 班中读档。前一处库存和账户尚未变动，后一处已有 1 人工作 14400 秒、应计 40 分、实付 0 分。准时城在零订单决定后迁移复跑。对照同一起点的连续路径，检查全部历史交易和新增原票、道路凭证、资金、库存、设备及完整终态。旧版第 93 日命令也用本次发布程序复跑，对比 v0.5.246 的两份第 95 日原档。[逐日对账和存档指纹](comparison.json) · [构建和回归记录](verification.json)

本次在 32 GB Mac 与外置 HP P900 上运行。完整 JPROD-1 联合负载及真实 16 GB 环境仍待验收。
