# #115 第 61 日住房、岗位与两套交通图

基线 v0.5.239。仓根下执行 `python3 docs/evidence/jprod-day61-inputs-20261129/inspect.py`，可重取旁边 heads.json。脚本对两座连续城的 CURRENT→root→checkpoint index→checkpoint data、当期市场 profile 与第 61 日 proof 校验 SHA-256，只读到已发布头部。两城同 genesis，序号都是 1588，时间都是 5270400。不同城市的市场 day 61 都是需求、实际销售、运费为零。此处没有重跑 CLI 或编译。

| 来源 | 可用事实 | 限制 |
| --- | --- | --- |
| world.housing.state.units | 住房单元 71、楼 70、房东 1、家庭 7、租约 901 在册 | DwellingFact 仅证明合法可达，未登记指定交通图门号 |
| world.facility_work.state、world.venue | 实际已付薪的电气检修岗、成员区间 [0,4)、雇主 7、场地 1591、资源 1592；当期班次终点 5256000、已停工 | 场地无图及入口；到第61日终已无该有效班次。账户或操作人相同不能证明门号 |
| world.service_needs.delivery.opening | 指派到户服务，家庭 7 的目标门 102 在节点 3；crew 1 的站门 101 在节点 1；车辆边 1–4，动态开闭存入 edge_open | 该路由的对象是家庭，无 unit_id / building_id；站点属于警务服务，并非电气检修场地；两名警务成员工资合同都在 100000 截止 |
| world.town.profile、allocation、day61 proof | 家庭 7 的商店 1 报价 1 明确联到去回 source 101、102，市场行人门 11、12，边 21–24；每天固定各 4 人 | 与车辆图独立；分配表示可服务的行程，成交由当期经济条件决定。不能将预固定行程作为新派生通勤票或实际成交 |
| root 和 engine | 两城都无 spatial_transport_catalog_sha256、spatial_permissions | 现有创建时带权限的入口无法在原存档补发权限。警务 SetEdgeOpen 不影响市场图 |

## 现有合同

- `crates/city-headless/src/finite_city_scenario/opening.rs` 通过 `create_spatial_with_transport_allocation_profile` 建城。
- `crates/city-storage/src/lib.rs` 的 `create_spatial_with_transport_permissions` 采纳建城时授权；`stage_spatial_transport_candidate` 需要权限态；`spatial_transport_updates.rs::check_bounded_spatial_change` 明确禁止改 demands、节点、入口和容量。即使已合法获得关闭道路的权限，该接口也无法登记新的通勤需求。
- `crates/city-core/src/service_delivery_authority.rs` 的 Accept 验证当时工资覆盖；SetEdgeOpen 是 crew 雇主对本服务图发出的动作。
- `crates/city-core/src/transport.rs::Opening::assign` 可对有来源的需求进行分配；`crates/city-storage/src/town_transport.rs::settle_town_market` 由当前日与 profile 生票并结算。同一截面不能用两次独立分配当作共享容量/拥堵。

## 最小来源和验收边界

若需求是指定同城通勤反馈，可沿用 WALK 图、现有成员范围和实际场地班次。需新增原档可执行、可回读的住宅资产及场地接入口登记：操作人拥有相应资产/场地的登记权，所选图和入口存在，且对该入口接入有授权。原资产与入口所有人不同时必须取得相应接入权，不能靠编号等同或硬编码推断。来源明确记录世界/分支、图指纹、资产/场地、入口与生效时间。以当前在住家庭、其受雇成员、有效排班及这两条登记签出定向 OD，绑定导致需求的实际操作和来源版本。只要求定向反馈时可保留独立可复读通勤凭证；若要求影响共享市场容量和实际支付，还须在同一日的统一分配器中纳入通勤/购物需求，再由 Town 结算报价。日 61 后需要新一轮实际有效岗位。有入口但无当期工单/合同时应拒发。

验收应保留两份 v0.5.239 第 61 日 Store 的独立副本，在对应分支分别取得登记、在岗、定向行程原票及冷恢复结果。若交付实际经济反馈，另记录有库存、有购买力当日的实际销售和运费账，改变已授权路况并重算；第 61 日两张零销售的票无法证明该项。尚无可应用的生产补丁。
