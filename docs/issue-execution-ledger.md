# MyCity Issue 执行与验收台账

v0.5.251 · #51 / #166。在同一空地自由组合住宅和工场，12 个布局按同一 Rust 路网预演。桌面、窄屏均可改案并保留一版比较。正式建城、授权开工及多 Agent 接入待办。[操作与回执](evidence/founding-district-preview/STATUS.md)。

v0.5.250 · #51 / #143。交通局长从同一开局查明延误，市长从简报一键交办或照旧。局长试排 25 组，迟到 9→8，原首班 15 人各多等 3 分钟并仍准时。桌面及窄屏离线验收通过；正式模型、持续授权与跨日投运待接。[操作与回执](evidence/mayor-commute-delegation/STATUS.md)。

v0.5.249 · #51 / #143 / #165。已交付前七分钟的离线街区调查，四处地点共享 40 人的个人行程，逐人签到与两种迟到归因可回查；桌面与窄屏打包入口通过。真实玩家计时、完整 20 分钟和经营档公交未测。[操作与验收](evidence/mayor-commute-opening/STATUS.md)。

## v0.5.248 · 需求、GitHub 与实现对账（2026-11-30）

实现证据基线为 v0.5.247。本次追溯从[仓库转录的早期需求](product-coverage-and-requirements.md)出发；未逐句复查历史聊天，没有把未转录的输入算作已覆盖。以下为本次核对范围。

| 核对对象 | 发现与处理 |
|---|---|
| 需求与能力 | 61 条 REQ、37 项能力与 [GitHub #23 的两张映射表](https://github.com/TekesApps/MyCity/issues/23)逐行核对名称、关联编号及 REQ 的 UI 边界，归属一致。9 条需求显式登记 UI 延期。 |
| Issue 状态 | 全仓 163 个 Issue，开放 126、关闭 37。编号、开闭和阶段标签初查已相符。33 项“开发中”含 31 个父项，当前执行流记录的共享工作与独立准备均为零。 |
| 分类与标题 | 根据原题和范围，为 5 个已关闭缺陷（#152–154、#156–157）补 `type:defect`，为两个已验业务子项（#151、#155）补 `type:capability`。本地 #152–159 的 8 个标题按远端原文对齐。 |
| 正文追溯 | 对账前 151 项有正文指纹，其中 143 项匹配，8 项有变化（#5、#8、#57、#117、#118、#136、#163、#164），另有 12 项未记录。按现行正文重建本地 163 项指纹；先前快照保存在 v0.5.247。指纹覆盖正文，阶段验收另查评论和固定版本。 |
| 实现抽核 | 第 97 日双城补产实测与 [#115 回执](https://github.com/TekesApps/MyCity/issues/115#issuecomment-7265636903)、[#21 回执](https://github.com/TekesApps/MyCity/issues/21#issuecomment-7265637471)对应。#21 的本地最新证据从 v0.5.239 更新到 [v0.5.247](evidence/jprod-demand-day95-20261130/STATUS.md)，两个父项继续开放。#163、#164 完成的是续聘和第二次保养的有限合同。此次未重新运行游戏或审验所有关闭项的全部工件。 |

新输入在 GitHub 去重并登记原意、验收条件和关联 REQ；设计更新回链同一 Issue，实施按同一编号提交或开 PR。阶段交付回填已测结果、未测项和固定版本，核对远端后更新本地台账。反向收到 Issue 修订时，也要更新相应设计和验收条件。仓库根目录运行 `python3 docs/inputs/issue-ledger/check_github.py` 可只读核对当前状态、标题、正文指纹、缺陷分类及 #23 映射。遇到差异先核原因。

[通勤与住宅市长试玩](mayor-commute-playtest.md)复用 #51 跟踪场景，#35 跟踪比选与协商，#79 跟踪公交，#143 跟踪延期画面。各项仍沿原范围和阶段。本次交付桌面试玩设计；尚待软件接线与陌生玩家实测。


v0.5.247 · #115 / #21。从第 95 日两城续办，第 94 日原票决定采购 0／63 单位；迟到城实产实销 63，设备当班占满、实际到岗 8 小时，次日实缴税款 230 分。待交割和班中迁移读档逐票一致。 [验收记录](evidence/jprod-demand-day95-20261130/STATUS.md)。

v0.5.246 · #115 / #21。从两份第 93 日原档按第 92 日实销缺口决策。准时城空班；迟到城实购、实产、实销各 37 单位，实付工资 80 分，第 95 日实缴税款 119 分，待交割和班中两种冷开复跑均通过。 [验收记录](evidence/jprod-demand-refill-20261130/STATUS.md)。

v0.5.245 · #115 / #21。从复位设备 81 的两份原档续办装备岗位的 8 小时补产、实付工资和日结销售。两城实际产销 100／63，税单 390／212 分已于次日支付，班中及跨日分页中途迁移复跑通过。 [验收记录](evidence/jprod-next-production-20261129/STATUS.md)。

v0.5.244 · #115 / #21。从两份第 90 日原档续办第三次保养；迟到班补足 480 人秒，两城各有当期班次、实际通勤、工资与材料账、途中读档及设备复位后的实际占用。 [验收记录](evidence/jprod-third-service-20261129/STATUS.md)。

v0.5.243 · #115 / #21。家庭 7 的四名电工经授权的入口 11、12 步行 81 秒赴第 90 日检查班，两城各实测准时 800 分、迟到 533 分及在途和工作中读档续办。 [验收记录](evidence/jprod-commute-20261129/STATUS.md)。

v0.5.242 · #115 / #21。四路同城对照完成第63日日结：迟到城复水后实销88，运费616分，税款312分已实缴；另三路实销均为0。 [验收记录](evidence/jprod-day63-market-20261129/STATUS.md)。

v0.5.241 · #115 / #21。同池并用与退出、缺电拒绝及收费复水通过两城原档验收，30 游戏秒逐秒对照的账物和容量差为零。 [验收记录](evidence/jprod-day61-feedback-20261129/STATUS.md)。

v0.5.240 · #115 / #21。两份第 61 日原档核对了 98 行非 UI 需求和能力、333 项能力来源，七组协同缺口已逐项定位。 [验收记录](evidence/jprod-day61-inputs-20261129/STATUS.md)。

v0.5.239 已完成 #21 两个经营周期的复跑。两条路径各 6 次实际中断，恢复后各 1588 张原票、61 份日结道路凭证和完整引擎均与连续运行一致。 [验收与复跑](evidence/finite-city-two-cycles-20261129/STATUS.md)。

v0.5.238 已验收 #164 的第二次到期停机、当期人员复核、实物补足、维修工资与设备恢复。四种经营路径均结至第 61 日。 [验收与复跑](evidence/finite-city-second-service-20261129/STATUS.md)。

v0.5.237 已验收 #163 的续聘、补产与第 37 日日结。从同一首轮准时存档续办，两条路径新增销售 581 和 468，实付工资 480 和 400 分。 [验收与复跑](evidence/finite-city-renewal-20261129/STATUS.md)。

v0.5.236 已验收 #21 的可操作同城场景。准时或迟到补产均可接续实际电气保养、原票读档与第 31 日日结。[操作方法](finite-city-scenario.md) · [两条路径的实测结果](evidence/finite-city-scenario-20261128/STATUS.md)。完整父任务继续开放。 本阶段交付 1 个有限场景，Issue 关闭 0 项，18 个既有完整源码包继续待集成。

v0.5.235 同步 [#159 关闭回执](evidence/maintenance-repair-20261128/closure.json)（2026-11-28T08:53:18Z）。[v0.5.234 实现、验证及未测范围](evidence/maintenance-repair-20261128/STATUS.md)，提交 `e55f44d7610f`，直接发布，无 PR。单资产真实到期、停机、工料和费用、续办、复位及持久恢复已完成有限验收。#36、#117、#21 完整范围仍开放。

v0.5.235 发布时，共享接线与独立准备均为 0，当期新验收业务 1 项、完整源码积压 18 包。该时点的 #21 有限城市操作于 v0.5.236 开始验收，后续见上方版本记录。

v0.5.233 同步 [#160 关闭回执](evidence/maintenance-outage-final11/closure.json)。游戏实现与验收见 [v0.5.232](evidence/maintenance-outage-final11/STATUS.md)。#159 接续实际维修、续办与复位。

**当前v0.5.231设计收敛与Issue台账同步：**本版本仅同步设计文档补充（[模型粒度收敛](model-granularity-and-convergence.md)、[概率分桶错峰](regional-probabilistic-decisions.md)）与GitHub/本地Issue台账：补登既有未关缺陷[#160](https://github.com/TekesApps/MyCity/issues/160)，并在[#6](https://github.com/TekesApps/MyCity/issues/6)与[#49](https://github.com/TekesApps/MyCity/issues/49)下新增未派工`stage:todo`有界业务子任务[#161](https://github.com/TekesApps/MyCity/issues/161)（汇点可达势场预筛）与[#162](https://github.com/TekesApps/MyCity/issues/162)（增量脏标记粗汇总层），同步更新`#6/#49/#61/#62/#73/#98/#101/#141/#142`。[统筹回执](evidence/issue-granularity-coordination-20261119/STATUS.md)。游戏源码与已发布验证仍为`v0.5.229`；工作区未提交的`#159/#160`代码及24份M0保留WIP原样保留不随本tag发布；当前唯一共享在制仍为`#159`（`1+0`），本阶段新验收业务`0`/历史补关`0`/缺陷关闭`0`/18包积压不变，可靠起点仍`unknown`。

<details><summary>v229/v230投运起点检查点（游戏代码基线）</summary>

**当前v0.5.229进行中检查点：**root唯一共享#159，活动准备0。新维修登记/独立场地与原建设投运起点已接通；实际同场景旧公服到返、原票重复、checkpoint读回及旧18/Journal/同槽/默认栈、旧Store和normal兼容通过。[固定结果、失败与差项](evidence/maintenance-runtime-20261029/REGISTRATION.md)。完整due→停机→实际工料/费用→复位及maintenance恢复仍未闭合，159/36/117开放；本阶段新验收/历史/缺陷关闭0，积压18不核销。#151原合同已关闭，不重做。暂缓94/替换/Bridge/自动事故/多档/GPU；不扩派工或M0门。

</details>

<details><summary>v228工资兼容阶段（历史）</summary>

**当前v0.5.228进行中检查点：**root唯一共享159，活动准备0；维护工资内核现保留停工空档/最近续办来源和原累计，原生产终态/旧wire不变。原18/Journal、内核/旧设施、旧Store冷恢复与原normal角色有限兼容通过，[具体结果/失败及仍未接线](evidence/maintenance-runtime-20261029/RESUME.md)。实际维护现场、停机、工料/费用和maintenance恢复门未完成，159/36/117开放，本阶段关闭0/积压18。

</details>

<details><summary>v226已结束阶段（历史结论）</summary>

**当前v0.5.226关闭台账，游戏实现/验证v0.5.225：**#158新本地pool成本策略已有限验收，新开局显式版本使合法暂停/冷恢复不改成本，旧账语义保持。原18/Journal、受影响共享与实际同城补货/原normal预算门通过；[#158已实际关闭](evidence/boot-cost-partition-20261029/closure.json)。root共享0项、活动准备0项；原36/94只读准备已完成并冻结，未授予新模块写权。父8/21/117/115开放，本阶段新业务0/历史0、具体缺陷关闭1项（158），18完整包不机械减项。[结果与边界](evidence/boot-cost-partition-20261029/STATUS.md)。


</details>

<details><summary>此前执行快照，仅对标明版本有效</summary>


**当前有限验收v0.5.219，台账同步v0.5.220：**#21既有资产成本与住房/实际Payroll/警方到返/Boot/公服/Town同存档两日、必要停止关闭、原50000拒绝及Store/normal门已实际验证；完整21/115保持Open。#151/#155业务及152–154/156缺陷按各自既有固定版本已关，不重复统计。本阶段新关业务0/历史0/缺陷0，18完整包积压不核销；[实际证据与未验范围](evidence/finite-city-asset-intake-20261029/STATUS.md)。当前root共享0项、只读输入准备1项，无生产写权。下一只消费已有道路经营proof，先明确具体最小输入，不等待整个交通领域完成。

**历史v0.5.216：**#21公服实际供给桥的有限接线/原票/恢复/回收/normal门已验证，下一Payroll成员时窗合同待固定。完整21/115开放、0编码/0活动准备。本增量新业务关闭0/历史0/缺陷0、18完整包不核销；[实际证据](evidence/finite-city-runtime-20261028/BRIDGE.md)。原151关闭不重复统计。

**历史v0.5.215：**#21有限城市共同输入正在唯一共享接线（root，0准备），本地Boot profile/两日共存/实际WAL与checkpoint冷恢复通过；实际公服供给桥及其完整业务资源门尚缺。[证据与未验范围](evidence/finite-city-runtime-20261028/STATUS.md)。本增量新业务0/历史0/缺陷0，完整包18不变；下述151关闭属于上个阶段，不重复计入。

**已完成v0.5.214阶段（游戏v213）：**#151已验收并实际关闭，#152/#153/#154具体缺陷已关闭，父117开放。[回执](evidence/asset-capital-runtime-20261028/closure.json)。本阶段新业务1／历史0／缺陷3；完整交付包18未整包核销，117自有资本段已消费。root唯一共享writer，当前0接线+0准备。下一只固定一个已有业务的有限城市共同输入；原并行候选没有近期消费方的暂缓，不据旧表恢复派工。

<details><summary>历史台账与原派工快照</summary>

**当前v0.5.212：**#102原Sim角色授权来源、Air当前owner固定合同容量与历史执行分离已有限接线；同一固定source01/default stack串行48项通过，原池平衡，停止丢回复保持未确认，恢复仍沿原票。见[实际结果与未验范围](evidence/task-resource-facts-20261028/STATUS.md)。本增量冻结0共享+0准备；完整102/103/104开放，原134仍对应v206/207验收。新业务/历史/缺陷关闭均0，18源码包积压保持。以下为既有固定版本历史。



当前v0.5.211证据同步（游戏v210）：#102共同绑定的Air精确页计划已实际接线并有限验证，root0+0，26项结果按固定source04/source02对应；[证据与复用依据](evidence/bound-air-pages-20261028/STATUS.md)。完整102/103/104开放，无新业务关闭；18源码包积压保持。以下旧状态仅历史。
**当前v0.5.207：**#134实现/验证v206，已实际回填并关闭；关闭回执及结果见[当前执行](execution-current.md)与[证据](evidence/service-recovery-20261026/STATUS.md)。root0+0，无新派工，18源包积压未机械减项。以下带旧版本的“当前/下一”属于对应历史快照，不恢复旧owner或派工。父57/74开放、原M0与WIP不变。

**v0.5.202 实际收尾：**#149已按完整有限合同验收并关闭（2026-10-26T04:23:38Z），父118开放、136关联补项已同步。实现／测试与验证看v200/201；v202仅关闭台账。[回执](evidence/timeline-target-emergency-20261026/closure.json)。当前实际0+0，无新派工；下一沿#134的具体实际到达／返程／履约来源消化已有交付，不用73/74计划冒充事实。

统计窗口2026-10-25T02:39:00Z至2026-10-26T04:23:38Z：新验收业务5、历史补关0、缺陷3（148/149/150），待集成18／待验证0；本阶段业务0／历史0／缺陷1。可靠可实施／全范围源码交付起点缺失，周期unknown，不以本窗口/tag数表示进度。下方较早当前结论为历史快照。

**v0.5.201 验证终态：**#149当前生产修复／source02测试的4父专项、9组受影响回归、原8+新1默认栈、原normal角色取消→冷重启→实际退出均通过，原advisor窄核无阻断。当前root正完成发布／Issue回填（1+0）；实际关闭另看回执，不按本tag增加业务数。[完整结果](evidence/timeline-target-emergency-20261026/STATUS.md)。24WIP及全部失败／恢复原件保留，原M0与预算不改。下方较早版本状态为历史快照。

**v0.5.200 审计检查点：**#149是唯一共享在制（root 1+0）。v199原程序已实际复现普通额度不足时退出／取消／继续均被拒绝；修复候选与专属测试已入库，**尚未编译或运行，未验收、Issue保持开放**。[最新审计入口](../AUDIT_HANDOFF.md)及[状态与差项](evidence/audit-main-20261026/STATUS.md)。#136/#137与#150的既有有限验收仍对应各自原固定版本，不能推导本候选通过。下方带旧版本的当前表述属于历史快照。

当前实际在制见[执行清单](execution-current.md)：137业务与150默认栈缺陷实际回填关闭，父120开放；共享0+准备0。累计新业务5/历史0/缺陷2，积压18待集成/0待验证；v199仅关闭回执。下一149源码报告先实测，不把预测当失败或把tag当验收。

2026-10-25，台账阶段v0.5.191，游戏实际验收v0.5.190。总体入口为[PRODUCT_BLUEPRINT](PRODUCT_BLUEPRINT.md)，需求见[逐条矩阵](product-coverage-and-requirements.md)。#132有限业务和#148布局缺陷已完整验收、发布、回填并实际关闭；父域/M0/16GB仍开放，见[设施证据](evidence/facility-operation-20261025/STATUS.md)。v191只同步关闭，不重跑或重复计业务；WIP和失败恢复原件保留。

## 覆盖和归属

核对 GitHub 原123个Issue（118开放、5关闭）、185条原评论、61条REQ、37项能力、97个既有业务Issue，以及已发布业务结果与恢复原件。原生已有99个父子关系；保留原关系，补上领域到总览、新拆子任务及独立缺陷的归属，不复制平行树。领域父3–24归总览2；23为覆盖索引，143单列UI延期。已有Issue的原完整合同保留，新执行卡纠正过期owner/状态。

没有发现须另造领域父任务的整块非UI需求缺口。16个Issue原只在能力映射中直接出现；适用业务补入REQ直接映射，112/113保留独立冻结验收映射。这属于索引修正，不是新增需求。声明有界概率/稳定随机的机制仍归14/56/61/62及其具体consumer，通用文档不算通用代码完成。

本轮按独立业务能力补建125–147共23个子任务：11个历史完整合同验收关闭、11个剩余业务接线/扩展保持开放、1个UI延期保持开放。原25/26有限F/E、122–124具体栈缺陷保留关闭。所有领域大父任务保持开放。新台账的“完成”只指各自有限完整合同，不是全领域/当前HEAD重验。

## 状态、负责人及关闭门

|状态|含义|
|---|---|
|待开发|尚无本范围合格实现；负责人未派工则无写授权|
|开发中|完整范围尚在推进；父任务可含已完成切片，非宣称后台worker正在运行|
|待集成|原模块/候选已交付，但实际writer/provider/消费者接线未闭合|
|待验证|真实接线存在，完整约定回归/恢复/必要预算或发布证据尚缺|
|阻塞|有具体前置/硬件或冻结验收缺口，保留差项，不把未解当短缺|
|完成|完整有限合同已实际验收，Issue实际关闭并保留可恢复证据|

主agent统一集成/关闭，独立issue实施沿原owner和明确文件清单。未派工不赋予写权；候选目录和模块不能越过共享Engine/World/assembly/Timeline/账本/Store/decoder/Cargo/lib边界。每项新开发先固定具体文件所有权与接口。编译测试串行，复用HP P900唯一target/work。

关闭须同时核实现/真实接线、独立业务正常/拒绝/边界结果、原票重试和保存恢复、该合同必要的资源证据。硬件门归114，不能要求每个有限业务先完成整个领域，也不能用32GB代替真实16GB。原M0 normal/四速/故障/28800s和真实16GB保持112/113/114独立追踪。

## 本轮已验历史业务子任务

|子任务|父任务|已验业务合同|实现/验收版本与原结果|
|---|---|---|---|
|[#125](https://github.com/TekesApps/MyCity/issues/125)|#118|原场所人员共池：预留、实际占用、安全退出与恢复|v0.5.168 / v0.5.171；[原证据](evidence/venue-authority-20261024/STATUS.md)|
|[#126](https://github.com/TekesApps/MyCity/issues/126)|#54|免费线下课程：实际备课/教学工时、成员排他和阶段退出|v0.5.177 / v0.5.178；[原证据](evidence/education-authority-20261024/STATUS.md)|
|[#127](https://github.com/TekesApps/MyCity/issues/127)|#55|课程资格：真实课时/日历双门、原考试授予撤销与岗位读取|v0.5.178 / v0.5.179；[原证据](evidence/qualification-authority-20261025/STATUS.md)|
|[#128](https://github.com/TekesApps/MyCity/issues/128)|#55|开局资格源：无教育依赖的来源绑定读取与Unknown恢复语义|v0.5.180；[原证据](evidence/baseline-qualification-20261025/STATUS.md)|
|[#129](https://github.com/TekesApps/MyCity/issues/129)|#5|唯一成员活动账：独立登记、教育借账与恢复排他|v0.5.181；[原证据](evidence/independent-member-authority-20261025/STATUS.md)|
|[#130](https://github.com/TekesApps/MyCity/issues/130)|#101|必要任务续办：服务需求与原连续供给RunDue的真实调度/恢复|v0.5.183 / v0.5.185；[原证据](evidence/service-due-opening-20261025/STATUS.md)|
|[#131](https://github.com/TekesApps/MyCity/issues/131)|#120|开局原字节与同槽发布：指定合法profile的WAL/冷恢复/丢应答|v0.5.170 / v0.5.185；[原证据](evidence/opening-venue-store-20261024/STATUS.md)|
|[#144](https://github.com/TekesApps/MyCity/issues/144)|#86|原连续发电—双泵源：实际投入产出、原成本与停机恢复|v0.5.184 / v0.5.185；[原证据](evidence/continuous-service-supply-20261025/STATUS.md)|
|[#145](https://github.com/TekesApps/MyCity/issues/145)|#57|原住房入住后的自然需求：发生/到期、覆盖与恢复|v0.5.182 / v0.5.183；[原证据](evidence/service-natural-needs-20261025/STATUS.md)|
|[#146](https://github.com/TekesApps/MyCity/issues/146)|#10|有限实缴股权：税保护、分红、清算资本返还与持久恢复|v0.5.144 / v0.5.149 / v0.5.158；[原证据](evidence/core-equity-runtime-144/STATUS.md)|
|[#147](https://github.com/TekesApps/MyCity/issues/147)|#12|有界工程补偿：原合同实际付款、计入工程成本与恢复|v0.5.135；[原证据](evidence/core-construction-compensation-135/STATUS.md)|

闭环范围按各Issue具体限定：代理需求不是疾病；过程水不是认证水；原型日税/固定报价不是完整税制；原场所在场不是交通/教学/服务履约。#130的P0持久阶段未观察、预算拒绝未注入分别如实记录，通用目录/联合门留135。#147不含法律估价/司法托管退款，它们归40/41及原父。

本轮没有将source交付、advisor接受或tag本身作为成功证据。原测试的默认栈/真实world/固定程序、lost reply/原票和独立冷进程证据均在关联STATUS；工作目录原件实际存在，工程补偿原程序及完整源ZIP本轮再次核对原SHA，D28的原业务world/冷读目录仍在。没有重新打开旧缺陷或重跑历史测试。

## 剩余接线和验证积压

|任务|状态|所需具体能力/差项|
|---|---|---|
|[#132](https://github.com/TekesApps/MyCity/issues/132)|待验证|source16专属core12、source17 Store5+3cold通过；v2实际工资窗口反例已修复；source18共享回归运行中，扩展收入/退出/默认栈与发布未完成；所有失败保留|
|[#133](https://github.com/TekesApps/MyCity/issues/133)|待开发|当前没有V2实际原writer/合格出水消费桥；不新派开发，root按原owner交付集成|
|[#134](https://github.com/TekesApps/MyCity/issues/134)|阻塞|原交付已冻结；由原实施方按排程补模块，root唯一集成；当前未派新任务|
|[#135](https://github.com/TekesApps/MyCity/issues/135)|待集成|通用候选到实际目录/全部必要provider未完成；原交付先集成，不新派工|
|[#136](https://github.com/TekesApps/MyCity/issues/136)|完成|原池时窗内核完整有限合同已验；[证据](evidence/canonical-capacity-20261026/STATUS.md)，其它consumer仍归父/领域任务|
|[#137](https://github.com/TekesApps/MyCity/issues/137)|完成|通用factory/provider/schema连接仍缺；不要求所有领域先完成，不宣称全产品开局可用|
|[#138](https://github.com/TekesApps/MyCity/issues/138)|待开发|尚无实际收费教育业务实现/验收；owner未派工，先消化已有接线|
|[#139](https://github.com/TekesApps/MyCity/issues/139)|待开发|基础教育完整实际profile未实现；不等待#52整个生命周期，但缺合法年龄源时阻塞相应验收|
|[#140](https://github.com/TekesApps/MyCity/issues/140)|待开发|通用转停学未实现；当前阶段退出不等于可迁移课程进度|
|[#141](https://github.com/TekesApps/MyCity/issues/141)|待开发|招聘与通勤/排班内生匹配未实现；原资格Eligible不等于受雇|
|[#142](https://github.com/TekesApps/MyCity/issues/142)|待开发|当前设施工资是固定有限合同，不是完整招聘或自适应调薪；未派工|
|[#143](https://github.com/TekesApps/MyCity/issues/143)|阻塞|政策性延期，无开发/编译/测试授权；本轮仅建立范围归属|

当前132显式authority v2将真实paid增量接入原住房工资窗口；source16 core12与source17 Store5（另3次独立冷恢复）通过。source18工作区检查通过，共享回归仍在串行运行；扩展工资/退出/F/恢复和默认栈门、最终发布未齐，132及55/92不关闭。此前实际4分工资丢失反例source12与旧v1实验原件继续保留。source06曾因HotReceipt扩张触原WorkingLimit；改原持久JournalRecord上下文，不升原限，所有失败/固定程序/world原件保留。

前八批交付不是新派工队列；先消化既有源码与未验证provider：

|批次|原Issue|完整持久交付包（HP P900 work）|当前处理|
|---|---|---|---|
|1|31/27/96|`issue-31-27-96-source-handoff-20261023`|逐能力复用；后续已验业务见125–147，原包其余部分不继承验收|
|2|32/36/75|`issue-32-36-75-source-handoff-20261023`|逐能力复用；后续已验业务见125–147，原包其余部分不继承验收|
|3|85/117/74|`issue-85-117-74-source-handoff-20261023`|117自有资本段已由151/v213实际消费验收；其余父范围继续开放，不继承整包验收|
|4|118/101/73/85增量|`issue-118-101-73-85-source-handoff-20261023`|逐能力复用；后续已验业务见125–147，原包其余部分不继承验收|
|5|102/120/97|`issue-102-120-97-source-handoff-20261024`|逐能力复用；后续已验业务见125–147，原包其余部分不继承验收|
|6|103/61/28|`issue-103-61-28-source-handoff-20261024`|逐能力复用；后续已验业务见125–147，原包其余部分不继承验收|
|7|104/57/98|`issue-104-57-98-source-handoff-20261024`|逐能力复用；后续已验业务见125–147，原包其余部分不继承验收|
|8|86/94/54|`issue-86-94-54-source-handoff-20261024`|逐能力复用；后续已验业务见125–147，原包其余部分不继承验收|

## 顺序、具体依赖与可并行边界

1. #132/#148已完整验收、发布、回填关闭；root当前只激活#133真实联合接线，原advisor仅复核新发现的P5劳动成本前缀阻断，不重审全产品。
2. 沿已完成125/128/129/130/131/144能力接133处理水，再接134真实公服。133内补真实Water岗位/质量与有限残余出口；134所需交通/人员/供水来源不能由候选或计划冒充。
3. 消化135/136/137通用目录/时窗池/typed装配。新consumer只依赖确切接口与版本，不能以整个父领域先关闭为门。供给—需求反馈跨已提交切片，禁止未来输出启动同刻循环。
4. 并行候选只限已交付模块的原owner补证/独立接口检查：#117资产成本、#28离线provider/许可缓存、#61人时暴露/unknown覆盖；各自专属模块/测试/fixture，不写共享核心，不自行Cargo。它们完整业务验收仍等合法来源与root统一接线。
5. 新收费/基础教育/转学/招聘/调薪138–142待已有积压消化和所有权固定后再派；本轮未新启动开发会话或worker。

|优先级|可独立推进内容|不能假设已验证的依赖|
|---|---|---|
|P0 串行|133真实处理与成本/恢复；134按具体合法来源后续履约|候选策略、实际到达/水质、GPU或native峰值|
|P1 可并行准备|#117原成本模块补证、#28离线检索许可/缓存、#61暴露分段和unknown oracle|不冒用未集成provider；不先写共享Store/Timeline|
|P1 后续串行|135/136/137原包接线|不是全上游领域完成；TaskKey/来源/时窗需真实固定合同|
|P2 待排程|138–142与其它待开发业务|先固定owner/文件与合法输入，未派工不自动写代码|
|单独冻结门|112/113/114与109–111校准/长漂移|无真实16GB仍未测，不以业务测试替M0或吞吐|

## 全Issue归属与持续流程

机器台账：[registry.json](inputs/issue-ledger/registry.json)；61REQ/37能力及原UI边界：[requirements.json](inputs/issue-ledger/requirements.json)。父子关系与stage标签以GitHub回读为准，台账每次真实状态变化同步。

每轮：核对新需求与已有Issue → 固定独立业务合同/owner/文件/具体能力依赖 → 优先消化既有交付 → 串行实际验证和恢复 → 回填实现/实际结果/not_run/提交tag/PR → 完整子任务关闭 → 刷新父清单及REQ台账。未达标保留开放；父任务仍按自身完整范围验收。见[AGENTS.md](../AGENTS.md)。

本轮结构整理证据保留`work/issue-structure-20261025/`，预算128MiB；原123Issue/185评论/99原生关系、完整修改前后正文、关闭请求/回读、覆盖提案与审计结论均保留。源WIP不入本次文档提交；24个无关观察/M0文件保持字节一致。外置恢复原件不删除；没有新tree/target/timer。

### #148: original housing header budget regression

Defect [#148](https://github.com/TekesApps/MyCity/issues/148) belongs to #4. Source18 original18-unit Enable failed; source19 independently measured131088B against original131072B. The private optional carrier reduces World by16B and counts its present24B wrapper once. Source23 actual layout/flat-wire/null/copy/original96B Wait and cold replay pass; latest18 shared/10 affected/6 default-stack groups also pass. Historical #26 and stack defects122-124 remain separate closed scopes; fixtures, budgets and M0 gates are unchanged. #132/#148 finite evidence is complete, stage publication/Issue final backfill is next; domain parents remain open.

## v0.5.191 实际关闭与下一轮

#132（新验收业务）和#148（具体缺陷）在v190完整实际证据及发布回填后已关闭，直接父#55/#4清单同步且仍开放。本阶段历史补登记0，当前积压21待集成/0待验证，收尾实际0+0。下一共享项#133排队未激活，随后按来源解阻#134并消化#135–137。起点缺可靠证据的验收耗时仍unknown；见[实际关闭记录](evidence/facility-operation-20261025/closure.json)。v191只是台账同步，不算第二项业务验收；未改M0、WIP/恢复原件，不新增派工或调度器。

## 当前未发布在制：#133

v190的#132/#148已关，v191只同步台账。当前root将#133激活为唯一共享接线，实际1+0，不新增会话/worker或源码批次。确切文件/版本/验收入口见execution-flow.json及Issue133；原water_treatment.rs/facility_work.rs等内核冻结。现有V1在source.advance后补记工资会重算累计出水成本，不能用于V2已出流状态；原advisor窄核确认私有联合prefix→真实劳动/资金暂存→组件及Stock/成本/租约/原票复核→原Prepared一次提交的边界。修订4明确earned成本与paid收入、cycle工资前缀及有来源费用/WIP责任，不修改V1或v188物理曲线。5000/5500、质量守恒和0→3→4成本预期仅算术核对；V2实际生产/编译/测试全部not_run，#133和父#92均开放。证据仍原HP P900 work，既有合同盘预算768MiB；所有M0/World/Engine/role/normal/default栈门及24WIP/旧恢复原件保持。

## 2026-10-26 v192有限业务验收准备

#133原四项完整有限合同已由真实处理/出流/费用/原票/存档/共享及有限角色资源证据覆盖；[具体证据与保留原件](evidence/water-treatment-runtime-20261025/STATUS.md)。未用组件/advisor/tag代业务；当前仍待发布及GitHub关闭回读，本窗口业务计数暂仍132=1、历史补登记0、缺陷148=1。父92不关闭，134真实来源仍阻塞，135–137排队；无新派工/target/timer。

## v193当前关闭台账

有限#133按完整四项合同及v192实际实现/共享/default-stack/原票/保存恢复/有限角色资源验收、回填并关闭；父92清单勾选但仍Open。窗口新业务2（132/133）、历史补登记0、缺陷1（148），21待集成/0待验证，首可实施/全范围首源码时间缺证则耗时unknown。[实际时刻与原件](evidence/water-treatment-runtime-20261025/closure.json)。v193只记录关闭，不重复计新业务；实际0+0，下一按来源处理134与既有135–137。

## v195关闭台账

#135游戏增量在v194完整实际验收并发布，Issue及父101清单已独立回读；[关闭记录](evidence/task-registry-directory-20261026/closure.json)。本次文档不重复计业务。下一136/137按具体依赖消化，134缺真实到返来源；未知耗时起点不杜撰。

## v0.5.197 当前关闭增量

#136实现v196之后的受影响共享、原默认栈、实际normal角色保存重启/联合业务全部通过，原票/完整参考/冷恢复与必要预算齐全，已回填并关闭。父118继续开放；[关闭原件](evidence/canonical-capacity-20261026/closure.json)。当前统计和下一137以顶部执行清单为准，早期排队/进行中文字仅历史，不授予新写权。

## v0.5.198 typed装配与默认栈修复

137接原Opening/EngineSlot/Store同一源，150只分离typed大临时帧，当前默认8门/CLI/normal角色/同槽/完整恢复均通过，见[证据](evidence/typed-opening-provider-20261026/STATUS.md)。Issue关闭需发布后回读，尚不增加计数。下一149原报告为源码推导，先实际复现；不把其未验证的新组合用本阶段覆盖，也不新开重复模型线。

## v199 真实回读终态

137/2026-10-26T03:11:09Z和150/2026-10-26T03:11:16Z均经独立GET Closed/stage:done；父120只同步子清单继续Open。[关闭记录](evidence/typed-opening-provider-20261026/closure.json)。旧v198“待关闭”只为发布时快照，现由顶部替代，不重复统计。149尚未实际复现，下一排程；新验收1/历史0/缺陷1分开计。

</details>


## v0.5.217 有限岗位群组验收终态（关闭回执待发布后回读）

#155真实成员/公服排他、实际工时→工资/住房收入/经营、退出欠薪及恢复；#156无入住已有收入原票恢复缺陷，已按[固定证据](evidence/payroll-members-runtime-20261028/STATUS.md)完成有限验收。代码冻结0+0，原M0/WIP不变。统计是业务1/历史0/缺陷1，不按程序、tag或源码包数算进度；18整包尚未机械核销。旧回收长例本次超时/历史复用单列，不当当前通过，可靠开发周期仍unknown。


## v0.5.218 实际关闭回读

155于2026-10-28T15:22:30Z、156于15:22:39Z实际Closed/stage:done；父21/5子清单已核回且保持Open。[回执](evidence/payroll-members-runtime-20261028/closure.json)。本阶段新验收业务1/历史0/缺陷1，完整源包退休0；本补录不重复计数。窗口累计业务补齐已验151及155、缺陷152–154/156，可靠开发耗时仍unknown。当前0+0，已有交付优先，无新派工/模型批次或预算放宽。

</details>
