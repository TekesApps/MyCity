"""Verify demand-refill from the accepted D93 or D95 archives through the next tax day.

Usage: python3 check_demand.py EXECUTABLE NEW_OUTPUT [--cities SOURCE] [--repo REPO]
Each scenario starts from a fresh clone of the pinned source world.
"""
from dataclasses import dataclass
import argparse
import json
import runpy
import subprocess
from pathlib import Path

DAY = 86400
MARKET_BASE = 21030000

@dataclass(frozen=True)
class Cycle:
    day: int
    order: int
    position: int
    evidence: str
    cities: str

    @property
    def close(self):
        return f'close-{self.day + 2}'


CYCLES = {
    93: Cycle(93, 115054001, 26, 'jprod-next-production-20261129', 'work/jprod-next/final02'),
    95: Cycle(95, 115055001, 27, 'jprod-demand-refill-20261130', 'work/jprod-demand/final01'),
}


def equal(label, value, expected):
    if value != expected:
        raise AssertionError(f'{label}: {value!r} != {expected!r}')


def match(label, obj, **fields):
    for name, expected in fields.items():
        equal(f'{label}.{name}', obj[name], expected)


def indexed(engine, table):
    return {s['value']['id']: s['value'] for s in engine['world'][table]['slots'] if s['value']}


def slice_basis(stock, take):
    offset, basis, quantity = (stock[k] for k in ('offset', 'origin_basis', 'origin_quantity'))
    return (offset + take) * basis // quantity - offset * basis // quantity


def business_day(day, q, original, archive, world_path, cycle):
    _, rows, roads, engine = archive
    sale_day = cycle.day + 1
    tax_day = sale_day + 1
    old = original[3]['world']
    town = engine['world']['town']['state']
    profile = old['town']['profile']
    recipe, = profile['recipes']
    shop, = profile['shops']
    household, = profile['households']
    rule, = profile['tax_rules']
    util = profile['utility_supply']
    stocks = indexed(original[3], 'stocks')
    basis = slice_basis(stocks[1], q)
    electricity = q * recipe['utility_per_output_q']
    power_slice = electricity * util['stock_quantity_per_utility_unit']
    power_basis = slice_basis(stocks[3002], power_slice)
    utilities = electricity * util['tariff_per_utility_unit']
    goods = q * shop['shelf_price_per_q']
    proof = json.loads((world_path / f'town-proof-{roads[sale_day]}.json').read_bytes())
    out, back = proof['assignment']['demand_outcomes']
    trip = proof['partitions'][0]['goods_per_trip']
    fee = (out['mean_travel_seconds'] + back['mean_travel_seconds']) * proof['fee_policy']['cents_per_travel_second']
    freight = q * ((fee + trip - 1) // trip)
    wage = 80 if q else 0
    labor_basis = wage * q // recipe['output_per_worker_day']
    margin = goods - basis - utilities - wage
    tax = margin * rule['rate_basis_points'] // 10000
    paid = tax if day == tax_day else 0
    need = household['households'] * household['need_per_household']
    match('settlement', town, settled_day=day)
    summary = town['last_summary']
    sale = day == sale_day
    match('current daily summary', summary, day=day, operation_id=21030000+day,
          reference_need=need, market_demand=need if sale and q else 0,
          unmet_market_demand=need-q if sale and q else 0,
          actual_sales=q if sale else 0, produced=q if sale else 0,
          wages_accrued=wage if sale else 0, labor_basis=labor_basis if sale else 0,
          idle_labor_expense=wage-labor_basis if sale else 0, goods_payments=goods if sale else 0,
          freight=freight if sale else 0, utilities=utilities if sale else 0, disposal=0, waste=0)
    ticket, = [r for r in rows if r['operation_id'] == summary['operation_id']]
    equal('settlement original', ticket['outcome']['Ok']['town'], summary)
    previous, = old['town']['state']['tax_cursors']
    current, = town['tax_cursors']
    match('tax cursor', current, through_day=day, last_operation_id=summary['operation_id'],
          cumulative_assessed=previous['cumulative_assessed']+tax,
          retained_earnings_cents=previous['retained_earnings_cents']+margin-tax)
    sources = [s for s in engine['timeline']['claim_sources'] if s['source']['kind']=='tax'
               and s['source']['details']['period'] > cycle.day]
    if q:
        source, = sources
        match('tax source', source['source']['details'], period=sale_day, policy_id=21, company=7,
              settlement_operation_id=MARKET_BASE+sale_day, taxable_basis=margin, assessed=tax)
        claim, = [c for c in engine['timeline']['claims'] if c['id']==source['claim_id']]
        match('tax claim', claim, payer=7, payee=1, principal=tax, due=tax_day*DAY, paid=paid, processed=day==tax_day)
    else:
        equal('no tax claim', sources, [])
    deltas = {1: freight+paid, 2: wage-goods-freight, 3: utilities, 4: basis, 7: margin-paid}
    accounts = {k: a['cash'] for k, a in indexed(engine, 'accounts').items()}
    equal('cash', accounts, {k: a['cash']+deltas[k] for k,a in indexed(original[3], 'accounts').items()})
    inventory = {k: [s['quantity'], s['basis']] for k,s in indexed(engine, 'stocks').items()}
    expected = {k: [s['quantity'], s['basis']] for k,s in stocks.items()}
    expected[1] = [stocks[1]['quantity']-q, stocks[1]['basis']-basis]
    expected[3002] = [stocks[3002]['quantity']-power_slice, stocks[3002]['basis']-power_basis]
    equal('complete stock balances', inventory, expected)
    boot = old['boot']
    match('electricity source', engine['world']['boot'], fees=boot['fees'], jobs=boot['jobs'],
          exported_basis=boot['exported_basis']+power_basis,
          exports=[boot['exports'][0]+power_slice, boot['exports'][1]])
    capital = dict(old['asset_capital']['state'], charge_operation=summary['operation_id'],
                   charged_at=day*DAY, last_change_operation=summary['operation_id'])
    equal('capital costs and charge cursor', engine['world']['asset_capital']['state'], capital)
    equal('original repair', engine['world']['facility_work']['maintenance']['repair'],
          old['facility_work']['maintenance']['repair'])
    terms = [p for p in engine['timeline']['payroll'] if p['spec']['id']==cycle.position]
    if q:
        p, = terms
        match('new term', p['spec'], payer=7, payee=2, hourly_cents=10, ends_at=sale_day*DAY)
        match('paid final shift', p, work_seconds=28800, accrued=80, billed=80, paid=80, working=False)
    else:
        equal('no new term', terms, [])
    return dict(summary=summary, accounts=accounts, stocks=inventory, raw_basis=basis if sale else 0,
                tax=tax if sale else 0, tax_paid=paid, retained=current['retained_earnings_cents'])


def check_steps(stages, q, archive, original, cycle):
    final = stages[cycle.close]
    purchase = original[3]['world']['facility_work'].get('production_supply')
    equal('opening purchase', stages['status']['purchase'], purchase)
    _, rows, roads, engine = archive
    equal('genesis', archive[0], original[0])
    equal('original receipt prefix', rows[:len(original[1])], original[1])
    equal('original road proofs', {k:v for k,v in roads.items() if k<=cycle.day}, original[2])
    equal('all road proofs', set(roads), set(range(1,cycle.day+3)))
    tail = rows[len(original[1]):]
    by_id = {r['operation_id']:r for r in rows}
    equal('distinct operations', len(by_id), len(rows))
    expected = {MARKET_BASE+cycle.day+1, MARKET_BASE+cycle.day+2}
    if q:
        expected.update(cycle.order+i for i in (0,1,2,3,4,6))
    new_business = {}
    for row in tail:
        actions = [a for a in row['actions'] if a]
        if actions and all(a['kind']=='timeline' and a['command']['kind']=='advance' for a in actions):
            continue
        assert 'Ok' in row['outcome'], row
        act, = actions
        new_business[row['operation_id']] = (row['actor'],act)
    equal('business receipts', set(new_business), expected)
    exposed = final['operations']
    assert expected <= {r['operation_id'] for r in exposed}
    for r in exposed:
        equal('visible original', r, by_id[r['operation_id']])
    if not q:
        equal('no-op decision', stages['order'], stages['status'])
        for status in stages.values():
            equal('previous purchase', status['purchase'], purchase)
            match('idle equipment', status['equipment'], id=81, capacity=2, reserved=0, occupied=0)
            equal('no refill shift', status['payroll'], None)
            match('no refill member on duty', status['members'], active_count=0)
        equal('retained purchase', engine['world']['facility_work'].get('production_supply'), purchase)
        return
    start, order, delivery = (stages[k] for k in ('status','order','receive'))
    for key in ('accounts','stocks','clock','equipment','members','payroll','town'):
        equal('no prepayment or movement '+key, order[key], start[key])
    for i,owner,kind in ((0,7,'production_supply'),(1,4,'production_supply'),(2,7,'reserve_capacity'),
                         (3,7,'occupy_capacity'),(4,0,'timeline'),(6,7,'release_capacity')):
        actor, act = new_business[cycle.order+i]
        equal('receipt actor and kind', (actor,act['kind']), (owner,kind))
    action = lambda i: new_business[cycle.order+i][1]
    match('original order', action(0)['command'], kind='order_quantity', recipe=1, source=1, output=q)
    match('original delivery', action(1)['command'], kind='deliver', order=cycle.order)
    pending = order['purchase']
    match('pending order', pending['ordered'], operation=cycle.order)
    equal('receipt pending', pending['received'], None)
    quote = pending['quote']
    match('quoted purchase', quote, recipe=1, buyer=7, seller=4, destination=15, requested_output=q)
    source = start['stocks']['1']
    basis = slice_basis(source, q)
    if cycle.day == 95:
        # Use the next slice of the supplier's batch; preserve both earlier signatures.
        prior = purchase['quote']['lot']
        match('earlier order', by_id[purchase['ordered']['operation']]['actions'][0]['command'],
              kind='order_quantity', output=37)
        match('earlier delivery', by_id[purchase['received']['operation']]['actions'][0]['command'],
              kind='deliver', order=purchase['ordered']['operation'])
        match('consecutive lot slices', quote['lot'], lot=prior['lot'],
              offset=prior['offset']+prior['quantity'], origin_basis=prior['origin_basis'])
    match('lot quote', quote['lot'], stock=1, lot=source['lot_id'], offset=source['offset'], quantity=q,
          basis=basis, origin_quantity=source['origin_quantity'], origin_basis=source['origin_basis'])
    delivered = delivery['purchase']
    match('received purchase', delivered, quote=quote, ordered=pending['ordered'])
    match('supplier signature', delivered['received'], operation=cycle.order+1)
    equal('archived purchase', engine['world']['facility_work']['production_supply'], delivered)
    for k, account in delivery['accounts'].items():
        equal('delivery cash '+k, account['cash'], start['accounts'][k]['cash']+{'4':basis,'7':-basis}.get(k,0))
    for k,s in delivery['stocks'].items():
        old = start['stocks'][k]
        if k=='15':
            match('delivered source slice', s, quantity=q, basis=basis, offset=source['offset'],
                  lot_id=source['lot_id'], origin_quantity=source['origin_quantity'], origin_basis=source['origin_basis'])
        elif k=='1':
            match('source remainder', s, quantity=old['quantity']-q, basis=old['basis']-basis, offset=old['offset']+q)
        else:
            equal('unrelated delivery stock '+k, s, old)
    match('reservation',action(2), resource=81, units=2)
    token, = filter(None, by_id[cycle.order+2]['outcome']['Ok']['created_tokens'])
    match('occupation', action(3), token=token)
    match('renewed equipped position', action(4)['command'], kind='renew_equipped_payroll',
          position=21, id=cycle.position, ends_at=(cycle.day+1)*DAY, token=token)
    match('release', action(6), token=token)
    for name in ('equip','hire','start','work-midpoint','sell'):
        match('equipment '+name, stages[name]['equipment'], id=81, capacity=2, reserved=0, occupied=2)
    for name in ('release',cycle.close):
        match('released '+name, stages[name]['equipment'], reserved=0, occupied=0)
    for name,hour in (('start',9),('work-midpoint',13)):
        step = stages[name]
        match('time '+name,step['clock'],last_complete=cycle.day*DAY+hour*3600)
        match('member '+name,step['members'],active_count=1)
        equal('batch term '+name, step['batch']['payroll'], cycle.position)
        match('batch lease '+name,step['batch']['equipment_lease'],occupied=True,resource=81,units=2,token=token['number'])
        match('shift '+name,step['payroll'],work_seconds=(hour-9)*3600,accrued=(hour-9)*10,paid=0,working=True)
        equal('working stock '+name,step['stocks'],delivery['stocks'])
        equal('working accounts '+name,step['accounts'],delivery['accounts'])
    match('work ended',stages['sell']['members'],active_count=0)


def run(exe, folder, source, original, signal, checkpoints, helper, cycle):
    q = signal['outcome']['Ok']['town']['unmet_market_demand']
    folder.mkdir()
    world = helper['clone'](source,folder/'world')
    def invoke(label, step):
        args = [str(exe),'finite-city',str(world),'demand-refill']
        if cycle.day != 93:
            args.append(str(cycle.day))
        args.append(step)
        result = subprocess.run(args,capture_output=True,timeout=600)
        (folder/f'{label}.stdout').write_bytes(result.stdout)
        (folder/f'{label}.stderr').write_bytes(result.stderr)
        helper['save'](folder/f'{label}.process.json',dict(args=args,returncode=result.returncode))
        equal(label+' exit',(result.returncode,result.stderr[:500]),(0,b''))
        return json.loads(result.stdout)
    stages, days = {}, {}
    steps = ['status', 'order']
    if q:
        steps += ['receive','equip','hire','start','work-midpoint']
    steps.append('sell')
    if q:
        steps.append('release')
    for step in [*steps,cycle.close]:
        status = invoke(step,step)
        stages[step] = status
        equal('original sales signal '+step, status['signal'], signal)
        if step in ('order','receive','equip','hire','sell','release',cycle.close):
            equal(step+' replay',invoke(step+'-replay',step),status)
        if step in checkpoints:
            world = helper['clone'](world,folder/(step+'-world'))
            equal(step+' relocated reopen',invoke(step+'-reopen','status'),status)
        if step in ('sell',cycle.close):
            day = cycle.day + (1 if step=='sell' else 2)
            archive = helper['archive'](world)
            days[day] = business_day(day,q,original,archive,world,cycle)
    check_steps(stages,q,archive,original,cycle)
    return stages,days,archive


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('exe',type=Path)
    p.add_argument('output',type=Path)
    p.add_argument('--repo',type=Path,default=Path.cwd())
    p.add_argument('--cities',type=Path)
    p.add_argument('--opening-day', type=int, choices=CYCLES, default=93)
    args = p.parse_args()
    cycle = CYCLES[args.opening_day]
    source_day = cycle.day - 1
    if not __debug__:
        p.error('assertions must be enabled')
    docs = args.repo/'docs/evidence'
    helper = runpy.run_path(str(docs/'jprod-commute-20261129/check_commute.py'))
    pins = json.loads((docs/cycle.evidence/'comparison.json').read_bytes())
    args.output.mkdir(parents=True,exist_ok=False)
    results = {}
    cities = args.cities or args.repo/cycle.cities
    for branch,q in (('on-time',0),('late',37 if cycle.day==93 else 63)):
        source = cities/f'{branch}-same-store/world'
        original = helper['archive'](source)
        pin = pins[branch]
        equal('source engine',helper['fingerprint'](original[3]),pin['engine_sha256'])
        equal('source receipts',helper['fingerprint'](original[1]),pin['receipts_sha256'])
        equal('source sequence',len(original[1]),pin['sequence'])
        equal('source road days',set(original[2]),set(range(1,cycle.day+1)))
        for k,v in pin['road_proofs'].items():
            equal('source road '+k,original[2][int(k)],v)
        signal, = [r for r in original[1] if r['operation_id']==MARKET_BASE+source_day]
        previous_demand = 0 if cycle.day==95 and branch=='on-time' else 100
        match('original market source',signal['outcome']['Ok']['town'],day=source_day,
              market_demand=previous_demand, actual_sales=previous_demand-q, unmet_market_demand=q)
        modes = {'same-store':(), 'relocated-order':('order',)}
        if q:
            modes['relocated-work'] = ('work-midpoint',)
        for mode,checkpoints in modes.items():
            result = run(args.exe.resolve(),args.output/f'{branch}-{mode}',source,original,signal,checkpoints,helper,cycle)
            if mode=='same-store':
                first = result
            else:
                for index,label in enumerate(('stage receipts and status','daily ledger','complete archive')):
                    assert first[index]==result[index], f'{branch} {mode} {label} differs'
        stages,days,(_,rows,roads,engine) = first
        results[branch] = dict(source_sequence=len(original[1]),sequence=len(rows),signal=signal['operation_id'],
            historical_unmet=q, daily=days,engine_sha256=helper['fingerprint'](engine),
            receipts_sha256=helper['fingerprint'](rows),road_proofs={k:roads[k] for k in (cycle.day+1,cycle.day+2)},
            original_operations=[r['operation_id'] for r in stages[cycle.close]['operations']],
            recovery={m:list(c) for m,c in modes.items()})
        if q:
            results[branch]['pending_order'] = stages['order']['purchase']
            mid = stages['work-midpoint']
            results[branch]['mid_shift'] = dict(at=mid['clock']['last_complete'], payroll=mid['payroll'],
                                                 lease=mid['batch']['equipment_lease'],
                                                 member_count=mid['members']['active_count'])
        equal('immutable source archive',helper['archive'](source),original)
        helper['save'](args.output/'comparison.json',results)


if __name__=='__main__':
    main()
