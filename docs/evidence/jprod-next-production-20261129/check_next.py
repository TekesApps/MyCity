"""Exercise post-service production from the two accepted v244 archive heads."""
import argparse
import json
import runpy
import subprocess
from pathlib import Path

DAY = 86400
STEPS = ('close-91', 'order', 'receive', 'equip', 'hire', 'start', 'work-midpoint',
         'close-midpoint', 'sell', 'release', 'close-93')


def equal(label, actual, expected):
    if actual != expected:
        raise AssertionError(f'{label}: {actual!r} != {expected!r}')


def match(label, actual, **fields):
    for name, value in fields.items():
        equal(f'{label}.{name}', actual[name], value)


def stock_rows(engine):
    return {s['value']['id']: s['value'] for s in engine['world']['stocks']['slots'] if s['value']}


def balances(engine):
    return {s['value']['id']: s['value']['cash'] for s in engine['world']['accounts']['slots'] if s['value']}


def verify_day(day, branch, e, base, proof):
    old = base['world']
    world = e['world']
    profile = old['town']['profile']
    recipe, = profile['recipes']
    shop, = profile['shops']
    rule, = profile['tax_rules']
    old_stocks = stock_rows(base)
    stocks = stock_rows(e)
    late = branch == 'late'
    received = 100 if not late and day >= 92 else 0
    original = old_stocks[1]
    buy_cost = ((original['offset'] + received) * original['origin_basis'] // original['origin_quantity']
                - original['offset'] * original['origin_basis'] // original['origin_quantity'])
    shift_qty = min(recipe['output_per_worker_day'], old_stocks[15]['quantity'] + received,
                    old_stocks[3002]['quantity'] // profile['utility_supply']['stock_quantity_per_utility_unit'])
    produced = shift_qty if day >= 92 else 0
    q = produced if day == 92 else 0
    wages = 8 * 10 if day == 92 else 0
    goods = shop['shelf_price_per_q'] * produced
    outbound, inbound = proof['assignment']['demand_outcomes']
    trip = proof['partitions'][0]['goods_per_trip']
    freight = ((outbound['mean_travel_seconds'] + inbound['mean_travel_seconds'])
               * proof['fee_policy']['cents_per_travel_second'] + trip - 1) // trip
    tariff = profile['utility_supply']['tariff_per_utility_unit'] * recipe['utility_per_output_q']
    accrued = 80 if day >= 92 else 0
    consumed_basis = old_stocks[15]['basis'] + buy_cost if produced else 0
    margin = goods - produced * tariff - accrued - consumed_basis
    tax = max(0, margin) * rule['rate_basis_points'] // 10000
    paid = tax if day == 93 else 0
    previous = old['town']['state']['tax_cursors'][0]
    original_cap = old['asset_capital']['state']
    service_cost = original_cap['subsequent_expense'] - original_cap['charged_subsequent_expense']
    retained = previous['retained_earnings_cents'] - service_cost + margin - tax
    town = world['town']['state']
    report = town['last_summary']
    equal('settlement day',town['settled_day'],day)
    match('summary',report,day=day, reference_need=100, actual_sales=q, produced=q,
          market_demand=100 if q else 0, unmet_market_demand=100-q if q else 0,
          wages_accrued=wages, labor_basis=wages*q//100, idle_labor_expense=wages-wages*q//100,
          goods_payments=q*shop['shelf_price_per_q'], freight=q*freight, utilities=q*tariff,
          disposal=0,waste=0)
    match('tax coverage',town['tax_cursors'][0],through_day=day,
          cumulative_assessed=previous['cumulative_assessed']+tax,
          last_operation_id=report['operation_id'],retained_earnings_cents=retained)
    match('capital',world['asset_capital']['state'],charged=original_cap['charged'],
          charged_subsequent_expense=original_cap['subsequent_expense'])
    expenses = {1:freight*produced+paid,2:accrued-goods-freight*produced,3:produced*tariff,
                4:buy_cost,7:goods-accrued-paid-buy_cost-produced*tariff}
    cash = balances(base)
    equal('cash',balances(e),{k:v+expenses[k] for k,v in cash.items()})
    quantity = {k:s['quantity'] for k,s in old_stocks.items()}
    quantity[1] -= received
    quantity[15] += received - produced
    quantity[3002] -= 1000*produced
    equal('store quantities',{k:s['quantity'] for k,s in stocks.items()},quantity)
    power = old_stocks[3002]
    power_cost = ((power['offset']+1000*produced)*power['origin_basis']//power['origin_quantity']
                  - power['offset']*power['origin_basis']//power['origin_quantity'])
    for k,s in stocks.items():
        expected = old_stocks[k]['basis'] + {1:-buy_cost,15:buy_cost-consumed_basis,3002:-power_cost}.get(k,0)
        equal(f'stock {k} basis',s['basis'],expected)
    boot = world['boot']
    match('boot',boot,fees=old['boot']['fees'],jobs=old['boot']['jobs'],
          exported_basis=old['boot']['exported_basis']+power_cost,
          exports=[old['boot']['exports'][0]+1000*produced,old['boot']['exports'][1]])
    payroll = [p for p in e['timeline']['payroll'] if p['spec']['id']==25]
    if day >= 92:
        p, = payroll
        match('position',p['spec'],id=25,payer=7,payee=2,hourly_cents=10,ends_at=92*DAY)
        match('payroll',p,work_seconds=28800, accrued=80, billed=80, paid=80,working=False)
    else:
        equal('before new contract',payroll,[])
    sources = [(s['claim_id'],s['source']['details']) for s in e['timeline']['claim_sources']
               if s['source']['kind']=='tax' and s['source']['details']['period']>=91]
    if tax:
        (claim_id,src), = sources
        match('tax source',src,company=7,policy_id=21,period=92,
              assessed=tax,taxable_basis=margin)
        taxclaim, = [c for c in e['timeline']['claims'] if c['id']==claim_id]
        match('tax claim',taxclaim,payer=7,payee=1,due=93*DAY,principal=tax,
              paid=paid,processed=day==93)
    else:
        equal('no tax',sources,[])
    return dict(day=day, sold=q, wages=wages, shift_work_seconds=28800 if day==92 else 0,
                goods=goods if day==92 else 0, freight=q*freight, power_cost=q*tariff,
                raw_basis=consumed_basis if day==92 else 0, service_cost=service_cost if day==91 else 0,
                tax=tax if day==92 else 0, paid_tax=paid, retained=retained, accounts=balances(e),
                stocks={k:[v['quantity'],v['basis']] for k,v in stocks.items()})


def verify_operations(tail, status, engine, late):
    receipts = []
    for row in tail.values():
        for item in filter(None, row['actions']):
            if item['kind']=='timeline' and item['command']['kind']=='advance':
                continue
            receipts.append((row,item))

    def select(kind, command=None):
        return [(r,a.get('command',a)) for r,a in receipts if a['kind']==kind
                and (command is None or a['command']['kind']==command)]

    def only(kind, actor, command=None):
        (row, action), = select(kind,command)
        equal(f'{kind} actor',row['actor'],actor)
        assert 'Ok' in row['outcome'],row
        return row,action

    reserve, reserve_action = only('reserve_capacity',7)
    match('reservation',reserve_action,resource=81,units=2)
    token = reserve['outcome']['Ok']['created_tokens'][0]
    for kind in ('occupy_capacity','release_capacity'):
        _, action = only(kind,7)
        equal(kind+' token',action['token'],token)
    _, hire = only('timeline',0,'renew_equipped_payroll')
    match('linked admission',hire,position=21,id=25,ends_at=92*DAY,token=token)
    purchase = engine['world']['facility_work'].get('production_supply')
    if late:
        equal('own raw, no supply ticket',select('production_supply'),[])
        equal('no supplier purchase',purchase,None)
    else:
        order, action = only('production_supply',7,'order')
        deliver, delivery = only('production_supply',4,'deliver')
        match('order',action,recipe=1,source=1)
        match('delivery',delivery,order=order['operation_id'])
        match('order signature',purchase['ordered'],operation=order['operation_id'])
        match('delivery signature',purchase['received'],operation=deliver['operation_id'])
        match('quote',purchase['quote'],recipe=1,buyer=7,seller=4,destination=15)
        match('supplier lot',purchase['quote']['lot'],stock=1,lot=5,offset=50,
              quantity=100,basis=40,origin_quantity=600000,origin_basis=240000)
    ticket_ids = {x['operation_id'] for x in status['operations']}
    for row,item in receipts:
        if item['kind'] in ('town_transport_settle','production_supply','reserve_capacity',
                            'occupy_capacity','release_capacity') or (
                item['kind']=='timeline' and item['command']['kind']=='renew_equipped_payroll'):
            assert row['operation_id'] in ticket_ids, row['operation_id']


def run(exe, branch, source, folder, relocate, helper, reference):
    folder.mkdir()
    world = helper['clone'](source,folder/'world')
    stages = {}
    days = {}
    for step in ('status',*STEPS):
        if branch=='late' and step in ('order','receive'):
            continue
        def invoke(label, command, rejection=None):
            args = [str(exe),'finite-city',str(world),'next-production',command]
            p = subprocess.run(args,capture_output=True,timeout=600)
            (folder/f'{label}.stdout').write_bytes(p.stdout)
            (folder/f'{label}.stderr').write_bytes(p.stderr)
            helper['save'](folder/f'{label}.process.json',dict(args=args,returncode=p.returncode))
            if rejection:
                assert p.returncode!=0 and any(term in p.stderr for term in rejection), (label,p.returncode,p.stderr)
                return
            equal(label+' exit',(p.returncode,p.stderr[:120]),(0,b''))
            return json.loads(p.stdout)
        def refused(label, command, setup=None):
            nonlocal world
            original = world
            world = helper['clone'](original,folder/(label+'-world'))
            expected = invoke(label+'-prepared',setup) if setup else invoke(label+'-before','status')
            if setup=='reserve-only':
                match('reservation without occupation',expected['equipment'],reserved=2,occupied=0)
            refusal_id = {'unlinked-admission':115053008, 'unoccupied-equipment':115053009,
                          'active-shift-release':115053010}[label]
            invoke(label,command,(f'operation {refusal_id}: Lease'.encode(),))
            actual = invoke(label+'-reopened','status')
            refusal, = [r for r in actual['operations'] if r['operation_id']==refusal_id]
            equal(label+' original rejection',refusal['outcome'],{'Err':'lease'})
            for field in ('accounts','stocks','town','payroll','equipment','clock','members','tax_claims','capital','purchase','batch'):
                equal(label+' '+field,actual[field],expected[field])
            world = original
        if step=='equip' and relocate:
            refused('unlinked-admission','hire-bare')
            refused('unoccupied-equipment','hire','reserve-only')
        status = invoke(step,step)
        stages[step] = status
        if step in ('close-91','sell','close-93'):
            day = {'close-91':91,'sell':92,'close-93':93}[step]
            _, rows, roads, e = helper['archive'](world)
            proof = json.loads((world/f'town-proof-{roads[day]}.json').read_text())
            days[day] = verify_day(day,branch,e,reference[3],proof)
            s = e['world']['town']['state']['last_summary']
            original, = [r for r in rows if r['operation_id']==s['operation_id']]
            equal(f'D{day} settlement ticket',original['outcome']['Ok']['town'],s)
        if step=='work-midpoint' and relocate:
            refused('active-shift-release','release')
        if step in ('work-midpoint','close-midpoint') and relocate:
            world = helper['clone'](world,folder/(step+'-world'))
            equal(step+' cold reopen',invoke(step+'-reopen','status'),status)
        if step in ('order','receive','equip','hire','sell','release','close-93'):
            equal(step+' replay',invoke(step+'-replay',step),status)
    archive = helper['archive'](world)
    g,rows,roads,e = archive
    equal('genesis',g,reference[0])
    equal('original receipt prefix',rows[:len(reference[1])],reference[1])
    equal('original roads',{k:v for k,v in roads.items() if k<=90},reference[2])
    equal('road days',set(roads),set(range(1,94)))
    tail = {r['operation_id']:r for r in rows[len(reference[1]):]}
    equal('incremental operation count',len(tail),len(rows)-len(reference[1]))
    operation_ids = {115053003,115053004,115053005,115053006,115053007}
    if branch=='on-time':
        operation_ids.update((115053001,115053002))
    assert operation_ids <= set(tail)
    row = tail[115053006]
    assert 'Ok' in row['outcome'] and row['actor']==0
    act, = filter(None,row['actions'])
    match('cross-day page',act['command'],kind='advance',target=92*DAY,limit=2)
    verify_operations(tail,stages['close-93'],e,branch=='late')
    for ticket in stages['close-93']['operations']:
        equal('original ticket',tail[ticket['operation_id']],ticket)
    if branch=='on-time':
        for key in ('accounts','stocks'):
            equal('order before delivery '+key,stages['order'][key],stages['close-91'][key])
        match('original source after delivery',stages['receive']['stocks']['1'],
              quantity=599850,basis=239940,offset=150)
        match('received source slice',stages['receive']['stocks']['15'],
              quantity=100,basis=40,lot_id=5,offset=50,origin_quantity=600000,origin_basis=240000)
        for actor,delta in [('4',40),('7',-40)]:
            equal('delivery money '+actor,stages['receive']['accounts'][actor]['cash'],
                  stages['order']['accounts'][actor]['cash']+delta)
    for step in ('equip','hire','start','work-midpoint','sell'):
        match(step+' equipment',stages[step]['equipment'],id=81,capacity=2,occupied=2)
    match('released',stages['release']['equipment'],reserved=0,occupied=0)
    for step, count in (('hire',0), ('start',1), ('work-midpoint',1), ('sell',0)):
        match(step+' registered members at work',stages[step]['members'],active_count=count)
    match('shift opening',stages['start']['payroll'],work_seconds=0,accrued=0,paid=0)
    match('mid shift',stages['work-midpoint']['payroll'],work_seconds=14400,accrued=40,paid=0)
    match('wages before cross-day payment',stages['close-midpoint']['payroll'],
          work_seconds=28800,accrued=80,paid=0)
    equal('mid work cash',stages['work-midpoint']['accounts'],stages['hire']['accounts'])
    equal('mid work stock',stages['work-midpoint']['stocks'],stages['hire']['stocks'])
    equal('open settlement day',stages['close-midpoint']['town']['settled_day'],91)
    before = stages['work-midpoint']['clock']
    during = stages['close-midpoint']['clock']
    assert stages['close-midpoint']['sequence']>stages['work-midpoint']['sequence']
    equal('mid-shift time',before['last_complete'],91*DAY+13*3600)
    match('open close cursor',during,target=92*DAY,last_complete=92*DAY-1)
    assert during['phase'] is not None
    equal('shift start',stages['start']['clock']['last_complete'],91*DAY+9*3600)
    equal('original maintenance retained',e['world']['facility_work']['maintenance']['repair'],
          reference[3]['world']['facility_work']['maintenance']['repair'])
    return days,stages,archive


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('exe',type=Path)
    parser.add_argument('output',type=Path)
    parser.add_argument('--repo',type=Path,default=Path.cwd())
    parser.add_argument('--cities',type=Path)
    args = parser.parse_args()
    if not __debug__:
        parser.error('assertions must be enabled')
    docs = args.repo/'docs/evidence'
    h = runpy.run_path(str(docs/'jprod-commute-20261129/check_commute.py'))
    pins = json.loads((docs/'jprod-third-service-20261129/comparison.json').read_text())['runs']
    args.output.mkdir(parents=True,exist_ok=False)
    results = {}
    cities = args.cities or args.repo/'work/jprod-third/final02'
    for branch in ('on-time','late'):
        source = cities/f'{branch}-same-store/world'
        original = h['archive'](source)
        pin, = [p for p in pins if p['origin']==branch]
        equal('v244 engine',h['fingerprint'](original[3]),pin['engine_sha256'])
        equal('v244 tickets',h['fingerprint'](original[1]),pin['receipts_sha256'])
        equal('v244 roads',h['fingerprint'](original[2]),pin['daily_road_proofs_sha256'])
        equal('v244 receipt count',len(original[1]),pin['sequence'])
        results_for_branch = [run(args.exe.resolve(),branch,source,args.output/f'{branch}-{mode}',
             mode=='relocated',h,original) for mode in ('same-store','relocated')]
        first, second = results_for_branch
        for i,name in enumerate(('daily oracle','stage status','terminal archive')):
            assert first[i]==second[i], f'{branch} {name} recovery mismatch'
        daily, stages, (_,rows,roads,e) = first
        results[branch] = dict(daily=daily,source_sequence=len(original[1]),sequence=len(rows),
            engine_sha256=h['fingerprint'](e),receipts_sha256=h['fingerprint'](rows),
            original_operations=[r['operation_id'] for r in stages['close-93']['operations']],
            road_proofs={k:roads[k] for k in (91,92,93)},
            reopened=['work-midpoint','close-midpoint'],mid_shift=stages['work-midpoint']['payroll'],
            partial_close=stages['close-midpoint']['clock'])
        equal('untouched v244 source',h['archive'](source),original)
        h['save'](args.output/'comparison.json',results)


if __name__=='__main__':
    main()
