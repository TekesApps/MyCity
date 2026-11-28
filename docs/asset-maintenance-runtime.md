# 单资产维护的实际履约接线

范围：#36 的业务子任务 [#159](https://github.com/TekesApps/MyCity/issues/159)。复用[P53设施规范](product-facility-and-equipment-profiles.md)、原维护候选、原建设资本与[实际劳动](facility-operation-runtime.md)。本页是有限接线合同，不是完整维护、现实工程认证或已验收声明。

## 当前实际状态与权威边界

v0.5.226基线有原#36隔离候选，但没有真实维护工单、材料消费、停机和原票接线。root已核对原patch SHA与完整原件：Snapshot/advance/deliver/due_page可消费；candidate不能证明钱物或工时已经发生。现有facility_work的实际工时来自连续供应设备work_covered，不能直接用于停机保养。原advisor只读窄核建议薄维护authority与原劳动内核；不是执行验收。

v227/228 接入维修工时来源与工资续办，v229 将维修起点绑定至真实投运票，v232 接通到期、排空和安全停机。v0.5.234 完成首个 30 日周期的原场地用工、领料与实际费用、部分停工读档续办、复位和恢复用途。受影响的 Store、真实 session 和 normal 角色已通过有限验收。[整数预期、实测回执与旧档兼容结果](evidence/maintenance-repair-20261128/STATUS.md)。

## 实际维修与续办

显式维修策略 3 使用同一个已投运资产、四人合同和实物批次。策略 1 的登记档和策略 2 的停机档继续按原版本读取。实际雇佣由系统在原场地真实进入之后开始。停工可保留在场状态；若已离场，须持同一场地、成员和用途的另一张有效使用票再次进入。新开局提供第二个有限时窗。续办命令携带这次的 use_id，原工资合同保留首次开工时间、已做工时、欠薪及余数。

检查和服务以原 P5 完成边界计工。25 毫 Q 材料按已完成服务人秒的累计比例向下取整，每段从同一原库存扣差额，并按该批次实际成本入账；检查只计人工。工资按应得额计入原资产后续费用，付款由原 Pay 清偿；城镇日结读取当日尚未消费的费用。完工关闭人员活动，人员安全退出后由所有者或系统显式恢复原设备容量。实际进场采用已有受信主机 Enter。该有限开局提供第一个 30 日保养窗口。之后的周期仍会产生到期责任；后续重聘和新的合法现场窗口由父任务 #36 跟踪。

## 一个明确的最低可信策略

1. 单个construction实际投运资产、单被动电气支撑部件，普通30DAY服务周期从真实commissioned_at起算。只支持新开局明确注册，不给旧资产重建年龄或猜历史。原capital basis/残值/投运/折旧曲线保持；物理设备仍可在折旧完成后工作。
2. 本地冻结维护profile只适用于该电气部件，明确要求原Electric基础资格及实际在场，不让所有维修默认适用Electric。新有限fixture可显式注册合法的初始资格和有效期，但不改旧档，不以非零source ID替代实际writer读取。保留旧Driver/Police资格以验证业务共存。
3. 本首门被动部件只按日历磨损，操作磨损率明确0，无事故损伤输入，不冒认Boot批次为另一资产的运行暴露。磨损/改善参数由新开发者profile冻结并单独标游戏参数，不能引用测试数当实测物理规律。替换、桥、Interaction、自动事故及多档另属原父域。
4. P53至少一净班组小时必须4名实际相容人员工作3600秒=14400人秒。原工资算法按每成员小时价与真实区间累计，余数、原保护资金和PaidWageWindow来源保留；不复制工资/资金账。maintenance JobKind与生产RUN来源类型明确区分，旧连续供应provider不能接收维护工单为产出。
5. 新工单的明确配方需有相容的有限实物Stock及原lot成本；参考0.001K和参考单价只决定合法配方，不把现金变材料，也不改实际basis。候选只有在root Prepared实际消费人秒/材料后才能推进；部分工料的实际改善沿原min(work fraction, material fraction)及累计差额，不能凭付款恢复condition。

### 首个有限输入的明确参数与来源

新注册使用facility authority v3及maintenance opening v1，原生产v2和缺省None保持原语义。维护payload挂在原facility按需backing中，不加World常驻领域，不建立新工资或容量池。旧候选profile v1保留替换配方；维护专用v2明确替换不支持，配方为0且拒绝Replace，不能为通过注册虚构替换投入。

project7的普通电气支撑部件1：30DAY检查和服务周期；每次检查1440人秒（4人×360秒），服务14400人秒（4人×3600秒）；日历磨损10bps/DAY、运行磨损0、服务改善200bps。首次due为真实投运61200秒+30DAY。材料限定原owner7的Raw Stock15、25毫Q；固定参考K=28916分与参考单价1200分/Q给出0.001K对应向上取整25毫Q的原型配方，不把参考价写成真实Stock成本。原Stock实际1000毫Q/basis1000分，25毫Q真实成本为25分；工资每成员小时2000分，检查和服务合计8800分，未发生前仍只属独立预期。无另收的年度参考费。这些是明确游戏参数，平衡/容量没有实测支持。

新fixture另明确期初维修场地1591、Resource1592容量4，owner/operator7，用途159，绑定该唯一维修合同22的[0,4)成员及30DAY+17h至20h窗口。新场地容量不是资产输出的2单位，人口/现金/材料原件不增。用途159仅在该maintenance注册及合同/场地归属匹配时进入原Venue路径，不开放未绑定的新用途；注册不是Accept/Enter，也不替代实际员工通勤或工时。

owned按facility root+维护Box及component Vec容量累计；prepare前计入维护副本，恢复沿原Engine同槽/copy并计所有payload。编码包络继续占原8KiB预算，注册先为完整单部件snapshot留3KiB，实际状态再次核验；不增M0/Journal额度。

## 真正的停机、现场与退出

- 临时停机不调用Construction Withdraw，不触发永久停折旧/拆除。首个明确新fixture的资产operating_base_capacity=0、Resource初始0，投运真实发布2单位；原base2 fixture和M0保留。这样停机不撤回归属不明的旧共同容量。
- 停机Begin必须核现有及未来已接受占用/预留，先完成安全停止；从原canonical资源暂时扣除本资产实际贡献，新的使用入口不能获得被停贡献。拒新不取消已接受义务；资源使用与维护互斥，复位只恢复原贡献一次，不建立另一容量池。
- 维护现场必须有自身明确的owner/operator、用途、成员范围/完整窗口及空间容量来源，并沿原Venue Accept/实际Enter记录。不能延长旧owner1/operator3的0..7200生产场地offer冒充project7在30DAY后的准入。显式可信host Enter与自动交通到达要区分：即使采用原显式host活动版本，也不得把路径计划/预计到达当Enter，不能声称员工通勤已经自动模拟。
- Timeline按真实完成边界分段：日历due、资格变化、工单开始/停止/完成、人员退出、日结均须切段。无产物的维护时段独立于生产覆盖，但仍由原成员活动账排他；不开第二时钟/worker/调度器。
- Stop只释放未来人员活动，不归还已耗材料/抹除工资和余数/重置进度。必要due、已改善condition、未付工资保留。部分完成保持停机，可冷恢复继续；实际配方齐备且安全复位才解除停机。工单的结束状态不能取消法律或财务责任。

### 停工再续仍是同一个劳动合同

原运行工资记录要求work_seconds=settled-started、Stop终态。维护不能照搬此连续假定：维护专属Resume保留首次begin/started、累计应得/已付/余数及工作量，另留真实空档秒数和最近续办来源（新成员活动id、当前资格读取、上次停止票）。只有明确ElectricalMaintenance v2可续，原生产合同仍终态。总历时=实际工作秒+空档秒；空档不计工或工资。每次续办仍由原成员/资格/在场/Funds核验后准入，不自动复用旧活动或重新计一份工资。

新增摘要字段在旧记录为0/None并省略序列化，旧格式缺省读回；仍需原Store回执核对，DTO结构验证不是历史真实性证据。已丢的逐段细节不能由历时平均补造。按需payload/encoded最大包络及恢复副本一起计费，不能加大8KiB或省略必要字段换通过。

## 钱物、费用与保存恢复

材工仅按实际发生费用化一次，进入原资产实际费用与Town税消费者；不是Construction.spent变动、不是自动资本化。支付只清原债，不能重复费用化。参考年度维护费、独立报价及实际工资/材料的承担方须明确，同一来源不得双收。资金保护沿原Funds，原工资应付和已付分别保留，恢复不能重抽或重计。

可选按需维护backing绑定原project/owner/投运票/部件代次/profile、完整candidate snapshot、最早due、工单状态/区间与材料余数、原劳动/费用/复位回执。全套同prepare/validate/commit和Store root发布；无配置不分配此payload。owned包括heap、索引/恢复工作区与候选副本，Store包含Engine不能重复计费。旧明确版本保持旧语义，缺来源旧候选不猜迁移。

## 文件所有权与执行门

root共享唯一writer：maintenance_authority、assembly按需backing/owned、transaction/原票/资源、timeline_driver、facility_work来源适配、旧facility_authority生产拒绝、member_activity活动kind、asset_cost_authority真实维护费用；restore/decoder额外文件先按实际接线核定。独立准备仅原asset_maintenance模块/专属测试与maintenance_opening/独立oracle两项，交付后冻结，由root接收。

验证依次：原18/128KiB、Journal4096、无配置/同槽缺省及默认栈；新来源装配和独立劳动/候选算术；实际due→停机→部分材工→复位与旧业务共存；成员资格/在场/容量/材料拒绝、欠薪后付/暂停恢复；原票重试、WAL/检查点冷恢复及写入中断；受影响共享和原normal角色/恢复workspace门。0项选择不算通过。完整合同通过才回填关闭159；完整36/117保留剩余范围。

仍用原HP P900唯一target/work串行，不改M0负载/Wait/预算。24无关WIP及所有失败源/程序和必要完整恢复原件保留。真实16GB/native总峰值、产品持续速度/人口、长期、GPU和UI不由本门签收。
