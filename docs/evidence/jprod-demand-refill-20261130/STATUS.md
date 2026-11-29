# 从第 93 日两城原档按销售缺口补货

`demand-refill` 读取本城第 92 日市场结算原票 21030092。企业 7 按原票里的未满足需求量向供应商 4 订货，供应商按自己库存 1 的原批次交割至企业库存 15。签单、付款入库、设备占用、续聘和新一日市场结算各有独立的交易记录。第 94 日实际销售仍取决于当日市场的可执行报价、道路、库存和买方资金。

## 正式操作

从仓库根目录、在新目录中运行。输入使用 v0.5.245 [复位设备补产验收](../jprod-next-production-20261129/STATUS.md) 的第 93 日终档。此前的验收脚本可从上阶段开局复建这两份原档。

```sh
set -e
cargo build --release --locked --offline -j1 -p mycity-headless --bin mycity-headless
mkdir work/demand-refill-demo
for city in on-time late; do
  world="work/demand-refill-demo/$city"
  cp -Rc "work/jprod-next/final02/$city-same-store/world" "$world"
  act() { target/release/mycity-headless finite-city "$world" demand-refill "$@"; }
  act status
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
  act close-95
done
```

在迟到城的 `order` 或 `work-midpoint` 返回后退出，复制整个世界目录到新路径，再用 `status` 冷开。分别从 `receive` 或 `sell` 继续。自动验收为每条路径重新复制同一份第 93 日原档，核对原件指纹、实际出勤、资金、批次成本、道路和税单，并逐张比较恢复路径与连续路径的全部原票。

```sh
python3 docs/evidence/jprod-demand-refill-20261130/check_demand.py target/release/mycity-headless work/demand-refill-check
```

## v0.5.246 验收

| 项目 | 准时城 | 迟到城 |
| --- | ---: | ---: |
| 第 92 日需求／实销／缺口 | 100／100／0 | 100／63／37 |
| 第 93 日原料／成品可用量 | 0／0 | 0／0 |
| 本轮采购量／采购实付 | 0／0 | 37／14 分 |
| 当班设备 81 占用／实际到岗／实付工资 | 0／0 小时／0 分 | 2／8 小时／80 分 |
| 第 94 日参考需求／可成交价格下的市场需求 | 100／0 | 100／100 |
| 第 94 日实产／实销／未满足市场需求 | 0／0／0 | 37／37／63 |
| 第 94 日货款／货运／用电费 | 0／0／0 | 370／259／37 分 |
| 第 94 日应税利润／计税（分） | 0／0 | 239／119 |
| 第 95 日实缴／缴后企业现金（分） | 0／49630 | 119／49130 |

准时城的设备 81 始终空闲。该城无货可售，市场没有可执行的报价。迟到城企业签单后库存和现金保持到交割前，供应商从原批次交割 37 单位、收款 14 分。13:00 在岗 1 人、设备占满两份容量、应计 40 分、实付 0 分。到结薪时工资 80 分，其中 29 分计入产品成本、51 分为闲置工时费用。销售后企业原料与成品均为零；迟到城生产用电从 237000 减至 200000，准时城电库存维持 87000。迟到城设备在销售结算后归还。第 94 日剩余 63 单位是当日市场结果。

已对照五条正式 CLI 路径。迟到城分别在签单待交割和工作 4 小时后迁移整个存档，准时城在零采购决定后迁移。每条路径的原票、道路、账户、库存以及终态引擎与该城连续运行相同。重复订货、交割、结薪日结和税款结算均逐票核对。[两城逐日对账与存档指纹](comparison.json)

同一发布程序从 v0.5.244 两份第 90 日旧档复跑上一轮补产，第 93 日完整比较结果与 v0.5.245 的记录一致。已验证既有住房 128 KiB 准入、原票尺寸、设施、工资、Store 和有限城市 CLI；本次使用 32 GB Mac 和外置 HP P900。完整 JPROD-1 联合负载与真实 16 GB 环境仍待验收。[构建、回归与资源记录](verification.json)
