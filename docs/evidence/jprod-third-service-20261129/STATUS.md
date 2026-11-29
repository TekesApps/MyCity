# 家庭 7 续办第 90 日第三次保养

## 正式操作

使用 v0.5.243 第 90 日两份原档的副本，分别选原准时城的准时检查班，以及原迟到城的迟到检查班。以下命令从仓库根运行，需要新的输出目录。存档来自[上一阶段通勤验收](../jprod-commute-20261129/STATUS.md)，也可以按该页命令重新生成。

```sh
cargo build --release --locked --offline -j1 -p mycity-headless --bin mycity-headless
for branch in on-time late; do
  world="work/third-service-$branch"
  cp -Rc "work/jprod-commute/final01/$branch-$branch-same-store/world" "$world"
  act() { target/release/mycity-headless finite-city "$world" third-service "$@"; }
  act status && act schedule && act depart && act road-midpoint && act enter || exit 1
  act complete-inspection || exit 1
  if [ "$branch" = on-time ]; then act order && act receive || exit 1; fi
  act work-midpoint && act finish && act restore && act use && act release || exit 1
done
```

每条命令均可在新进程中办理。班组通过原有入口 11、12，从住宅 71 赴场地 1591。原设备继续停机，场地按新班次预约。迟到档的欠量为 480 人秒，在场四人先工作 120 秒；准时档在原检查已完成后直接准备材料。一次保养按原资产配方消耗 25 个最小材料单位。先付清原合同工资，再显式复位；`use` 取得原设备 81 的两个名额并实际占用，`release` 归还同一张令牌。

## 两份存档复验

```sh
python3 docs/evidence/jprod-third-service-20261129/check_service.py target/release/mycity-headless work/third-service-comparison
```

`--cities` 可指定前一阶段的验收输出目录。检查器用已发布指纹核对旧引擎、原票和 90 份日道路凭证，然后复制两份原档。每城比较连续办理与途中迁移存档后续办的完整引擎、原票及逐项账目。

## v0.5.244 验收结果

两份原档各自包含 2346 张原票和 90 份道路凭证。后续四人班重新确认资格、取得场地预约，使用原授权步行图从入口 11 到 12，经边 21、24 共用 81 游戏秒。在途无工时和工资增量。班次在原游戏钟 7838760 秒开始。

| 第 90 日原档 | 本班每人实际工时 | 本班实付 | 材料来源、实耗及成本 | 本班费用 |
| --- | ---: | ---: | --- | ---: |
| 准时 | 3600 秒保养 | 8000 分 | 企业缺料，供应商库存 1 原批次交割 25，支付 10 分，全数用于保养 | 8010 分 |
| 迟到 | 120 秒补检 + 3600 秒保养 | 8267 分 | 企业库存 15 从 88 扣到 63，耗 25、成本 25 分 | 8292 分 |

迟到档先补足 480 人秒检查，前班工资余数在实际工作中结清。两城第三次保养均交付 14400 人秒；合同 22 累计工时均为 11880 班组秒、实付 26400 分、余数为零。结薪后显式复位前容量仍为零，提前复位与使用均被拒。复位后两城设备容量均恢复到 2，住户账户 2 用新令牌实际占满两份容量，再释放至零占用。费用记入原资产后续费用。

两城分别从在途第 40 秒、保养第 1800 秒迁移存档，迟到城另从补检完成时迁移，准时城另从已订货待交割、已收货待开工两处迁移。恢复后完整引擎、全部原票及道路凭证与各自连续办理结果相同；工资、库存、材料报价和实际占用都在检查器中单独核对。从保留缺料拒绝票的副本补办采购、履约、复位及占用，终态资金和工料与正常分支相同，多出的一张原票正是缺料拒绝。重复结薪与设备操作保留原票。[逐城结果](comparison.json) · [可执行对账](check_service.py)

原住房 18 单元 128 KiB 准入、原票 3488 B、旧维护来源、工资与 Store 冷恢复、有限城市 CLI 回归均通过。以本次发布程序从两份第 61 日旧档复跑上一版的四种通勤组合和迁移读档，各组逐票及终态指纹与 v0.5.243 记录相同。本次实测在 32 GB Mac 与外置 HP P900 上完成；完整 JPROD-1 联合负载及真实 16 GB 仍待验收。[构建、回归及资源记录](verification.json)
