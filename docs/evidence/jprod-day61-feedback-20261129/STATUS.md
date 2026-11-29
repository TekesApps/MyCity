# 第 61 日设备共用、缺电停泵与复水

正式程序以同一份 v0.5.239 城市为起点，在资源 81 上验证业主 7 与上次实际使用者账户 2 的竞争与并用，再以同城原设备、原水、电和现金办理收费泵送及发电。两档旧的 1588 张原票、61 张道路凭证和 genesis 逐项保留。[输入审计](../jprod-day61-inputs-20261129/STATUS.md)

| 同一城的实际操作 | 准时原档 | 迟到原档 |
| --- | ---: | ---: |
| 设备 81 同时占用峰值／各自安全退出后占用 | 2／0 | 2／0 |
| 原余电可完成的泵批数 | 1 | 3 |
| 拒绝下一泵时的余电 | 87 Wh | 0 Wh |
| 发电作业在制成本 | 734 分 | 736 分 |
| 恢复一泵后的电库存 | 387 Wh | 300 Wh |
| 本批新增付费，由运营商 3 实付给承包商 4 | 700 分 | 1100 分 |
| 发电新增废水库存 | 60 L | 60 L |

容量不足和使用别人的令牌各留下具体拒绝票；重试和冷开均能读回原票。两人也可直接预约、并用和退出。两档都没有设备租价，此处分别核对使用归属、现金和原工料费用。共用并未触发新的收费。

泵每次消耗 100 Wh 电和 600 L 原水。两档遭遇的拒绝均有原水可用、现金足够，已付费用和库存没有因失败再扣。随后使用本城燃料和混合水池中的 60 L 水发电；这批水经在制品转入等量废水库存，电入库后才可再启动泵。原库存没有成分检测或排放许可，供水水质、污泥处置、实际排放仍待 #92/#94。

发电中点的同一份存档分别一次推进 30 游戏秒及逐秒推进 30 次，随后办理同一泵。全部财务、库存数量与成本、在制品、令牌及设备容量在两端一致。参考路径多 29 张真实时钟票。首次验证发现维修快照引用各自路径末张时钟票，其操作号与修订号随这 29 次推进而变。已分别验证引用、差值和其余全部维修字段，保留首次失败脚本与原城。逐项复核结果见[机器记录](result.json)。

## 复验

在仓库根构建 release 程序，使用含两份 v0.5.239 原档的外置 work 及新的输出目录。每条业务命令均单独打开 Store，退出后再由下一次调用继续。

```sh
cargo build --release --locked --offline -j1 -p mycity-headless --bin mycity-headless
python3 docs/evidence/jprod-day61-feedback-20261129/check_feedback.py target/release/mycity-headless work/jprod-feedback-rerun
```

交互操作从 `mycity-headless finite-city WORLD equipment-status` 开始。依次执行 `equipment-owner-reserve`、`equipment-owner-enter`；此时可执行 `equipment-check-capacity`、`equipment-check-authority` 查看拒绝原票。继续执行 `equipment-worker-reserve`、`equipment-worker-enter`、`equipment-owner-exit`、`equipment-worker-exit`。水务依次为 `water-drain`、`water-generate`、`water-repump`、`water-finish`。用 `water-status` 可随时查看原票、在制和库存。[独立量价核算](check_water.py)

两个命令组只在第 61 日日结已提交的原场景执行。CPU 单一交易写入，使用原 Timeline 游戏钟、容量、费用和 WAL；无后台轮询、GPU 或 IPC 工作。原开局回归另走准时与迟到路径。全产品同窗误差、真实 16 GB、八城共用资源与总体 M0 仍待联合测量。

[运行与资源原记录](run.json)标识固定源码、release 可执行文件、回归和一条真实迟到城抽水命令的进程用量。原件在外置 HP P900 的 `work/jprod115-day61/{stage1,stage2,build02}`，保留失败与通过的城市、命令输出、冻结源码和程序以供冷恢复。[上一阶段远端 Issue 回执](v240-issue-receipts.json)
