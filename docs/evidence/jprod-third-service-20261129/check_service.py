"""Verify the third service from two pinned day-90 cities using the public CLI.

Run with EXECUTABLE NEW_OUTPUT [--repo REPOSITORY] [--cities DAY90_DIR].
Retain every invocation and failure without modifying either source world.
"""
import argparse
import json
from pathlib import Path
import runpy
import subprocess

BASE = 115052000


def action(rows, offset, actor, kind):
    row = rows[BASE + offset]
    assert 'Ok' in row['outcome'] and row['actor'] == actor, (offset, row)
    item, = filter(None, row['actions'])
    assert item.get('command', item)['kind'] == kind, (offset, item)
    return item, row['outcome']['Ok']


def quantity(state, stock):
    return state['stocks'][str(stock)]['quantity']


def run_city(exe, source, folder, late, cold, prior, helper):
    folder.mkdir()
    world = helper['clone'](source, folder / 'world')

    def invoke(label, step, reject=None):
        proc = subprocess.run([str(exe), 'finite-city', str(world), 'third-service', step],
                              capture_output=True, timeout=600)
        (folder / f'{label}.stdout').write_bytes(proc.stdout)
        (folder / f'{label}.stderr').write_bytes(proc.stderr)
        helper['save'](folder / f'{label}.process.json', {'step': step, 'code': proc.returncode})
        if reject:
            assert proc.returncode != 0 and reject in proc.stderr, (label, proc.returncode, proc.stderr)
            return
        assert proc.returncode == 0, (label, proc.returncode, proc.stderr[-1200:])
        return json.loads(proc.stdout)

    def step(name, retry=False):
        result = invoke(name, name)
        if retry:
            assert result == invoke(name + '-retry', name), name
        return result

    def reopen(label, expected):
        nonlocal world
        if cold:
            world = helper['clone'](world, folder / (label + '-world'))
            assert invoke(label + '-cold', 'status') == expected, label

    def negative(label, name, expected, rejection):
        nonlocal world
        original = world
        world = helper['clone'](original, folder / (label + '-world'))
        invoke(label, name, reject=rejection)
        after = invoke(label + '-after', 'status')
        for key in ('clock', 'labor', 'accounts', 'stocks', 'maintenance', 'members',
                    'state', 'equipment', 'resource', 'capital', 'purchase'):
            assert after[key] == expected[key], (label, key)
        world = original

    before = step('status')
    for key in ('labor', 'maintenance', 'clock'):
        assert before[key] == prior[key], key
    assert before['sequence'] == prior['sequence'] and before['accounts'] == prior['final_accounts']
    assert quantity(before, 15) == (88 if late else 0)
    assert quantity(before, 1) == (600000 if late else 599975)
    scheduled = step('schedule', retry=True)
    assert scheduled['clock'] >= before['clock']
    assert scheduled['equipment']['capacity'] == 0 and scheduled['resource']['reserved'] == 4
    departed = step('depart')
    trip = departed['state']['followup_trip']
    assert trip['shift'] == BASE + 1 and trip['earliest_arrival'] == trip['starts']
    assert trip['departure']['at'] == departed['clock'] == trip['starts'] - 81
    assert all(trip['route'][k] == prior['state']['trip']['route'][k] for k in
            ('profile_sha256', 'origin', 'destination', 'origin_owner', 'destination_owner',
             'edges', 'members', 'seconds', 'capacity_people'))
    mid = step('road-midpoint')
    assert mid['clock'] == departed['clock'] + 40 and mid['state']['followup_trip']['arrival'] is None
    assert mid['labor'] == before['labor'] and mid['accounts'] == before['accounts']
    assert mid['members']['active_count'] == 1 and mid['resource']['occupied'] == 0
    reopen('road', mid)
    entered = step('enter')
    assert entered['clock'] == trip['earliest_arrival']
    assert entered['state']['followup_trip']['arrival']['operation'] == BASE + 4
    assert entered['resource']['occupied'] == 4 and entered['labor'] == before['labor']
    inspected = step('complete-inspection')
    assert inspected['clock'] == entered['clock'] + (120 if late else 0)
    assert inspected['maintenance']['inspections_completed'] == 3
    assert inspected['maintenance']['suspended'] and inspected['maintenance']['services_completed'] == 2
    assert inspected['labor']['work_seconds'] == before['labor']['work_seconds'] + (120 if late else 0)
    if late:
        reopen('inspection-complete', inspected)
    if not late:
        if cold:
            negative('without-material', 'work-midpoint', inspected, b'115052015: Stock')
        ordered = step('order', retry=True)
        assert ordered['stocks'] == before['stocks'] and ordered['accounts'] == before['accounts']
        ticket = ordered['purchase']['purchase']
        lot = ticket['quote']['incoming']
        assert ticket['quote']['ordinal'] == 3 and ticket['quote']['existing'] is None
        assert ticket['ordered']['operation'] == BASE + 6 and ticket['received'] is None
        assert (lot['lot'], lot['offset'], lot['quantity'], lot['basis']) == (5, 25, 25, 10)
        assert ordered['purchase']['incoming_remaining'] == 0
        reopen('ordered', ordered)
        received = step('receive', retry=True)
        assert quantity(received, 1) == quantity(before, 1) - 25
        for actor, delta in [('4', 10), ('7', -10)]:
            assert received['accounts'][actor]['cash'] == before['accounts'][actor]['cash'] + delta
        assert received['purchase']['incoming_remaining'] == 25
        assert received['purchase']['remaining_basis'] == 10
        assert received['purchase']['purchase']['received']['operation'] == BASE + 7
        reopen('received', received)
    working = step('work-midpoint')
    assert working['clock'] == inspected['clock'] + 1800
    for k, value in [('service_work', 7200), ('service_material', 12), ('services_completed', 2),
                     ('suspended', True)]:
        assert working['maintenance'][k] == value, (k, working['maintenance'])
    assert working['resource']['occupied'] == 4 and working['equipment']['capacity'] == 0
    assert working['labor']['work_seconds'] == inspected['labor']['work_seconds'] + 1800
    assert working['labor']['paid_cents'] == before['labor']['paid_cents']
    if late:
        assert quantity(working, 15) == 76
    else:
        assert working['purchase']['incoming_remaining'] == 13
    reopen('servicing', working)
    if cold:
        negative('restore-during-service', 'restore', working, b'115052016: InvalidOperation')
    finished = step('finish', retry=True)
    assert finished['clock'] == inspected['clock'] + 3600
    assert finished['maintenance']['services_completed'] == finished['maintenance']['inspections_completed'] == 3
    assert finished['maintenance']['suspended'] and finished['resource']['occupied'] == 0
    assert finished['equipment']['capacity'] == 0 and finished['labor']['phase'] == 'stopped'
    wage, material, purchase = (8267, 25, 0) if late else (8000, 10, 10)
    assert finished['labor']['paid_cents'] == finished['labor']['earned_cents'] == 26400
    assert finished['labor']['wage_remainder'] == 0 and finished['labor']['work_seconds'] == 11880
    assert finished['labor']['paid_cents'] - before['labor']['paid_cents'] == wage
    for actor, account in before['accounts'].items():
        delta = {'7': -wage - purchase, '4': purchase, '2': wage}.get(actor, 0)
        assert finished['accounts'][actor]['cash'] == account['cash'] + delta, actor
    assert quantity(finished, 15) == (63 if late else 0)
    assert quantity(finished, 1) == quantity(before, 1) - (0 if late else 25)
    assert finished['capital']['subsequent_expense'] - before['capital']['subsequent_expense'] == wage + material
    if cold:
        negative('use-before-restore', 'use', finished, b'115052017: Capacity')
    restored = step('restore', retry=True)
    assert not restored['maintenance']['due'] and not restored['maintenance']['suspended']
    assert restored['equipment']['capacity'] == 2 and restored['equipment']['occupied'] == 0
    used = step('use', retry=True)
    assert used['equipment']['occupied'] == 2
    released = step('release', retry=True)
    assert released['equipment']['capacity'] == 2 and released['equipment']['occupied'] == 0
    assert released['equipment']['reserved'] == 0 and released['state']['trip'] == prior['state']['trip']
    assert invoke('terminal-cold', 'status') == released
    verified = released, helper['archive'](world)
    if cold and not late:
        world = helper['clone'](folder / 'without-material-world', folder / 'supply-recovery-world')
        for name in ('order', 'receive', 'work-midpoint', 'finish', 'restore', 'use', 'release'):
            recovered = invoke('supply-recovery-' + name, name)
        for key in ('clock', 'labor', 'accounts', 'stocks', 'equipment', 'resource', 'maintenance', 'purchase'):
            assert recovered[key] == released[key], ('recovery after refused start', key)
        assert recovered['capital']['subsequent_expense'] == released['capital']['subsequent_expense']
        _, recovered_rows, _, _ = helper['archive'](world)
        refused, = [r for r in recovered_rows if r['operation_id'] == BASE + 15]
        assert 'Err' in refused['outcome'] and recovered['sequence'] == released['sequence'] + 1
    return verified


def verify_receipts(rows, late):
    crew, _ = action(rows, 1, 0, 'confirm_electrical_crew')
    assert crew['command']['members'] == {'start': 0, 'end': 4}
    assert crew['command']['contract_id'] == 22 and crew['command']['result'] == 'Pass'
    accepted, receipt = action(rows, 2, 7, 'accept')
    token = receipt['created_tokens'][0]['number']
    departed, _ = action(rows, 3, 2, 'depart')
    assert departed['command']['shift'] == accepted['use_id'] == BASE + 1
    entered, _ = action(rows, 4, 0, 'enter')
    exited, _ = action(rows, 9, 0, 'safe_exit')
    assert entered['command']['token_number'] == exited['command']['token_number'] == token
    assert entered['use_id'] == exited['use_id'] == BASE + 1
    resumed, _ = action(rows, 5 if late else 8, 0, 'resume')
    assert resumed['command']['use_id'] == BASE + 1
    if late:
        assert not any(BASE + n in rows for n in (6, 7))
    else:
        order, _ = action(rows, 6, 7, 'order_service_material')
        assert order['command']['source_stock'] == 1 and len(order['command']['quote_sha256']) == 32
        delivery, _ = action(rows, 7, 4, 'receive_service_material')
        assert delivery['command']['order_operation'] == BASE + 6
    pay, _ = action(rows, 10, 7, 'pay')
    assert pay['command']['contract_id'] == 22 and pay['command']['cents'] == (8267 if late else 8000)
    restored, _ = action(rows, 11, 7, 'restore')
    assert restored['command']['contract_id'] == 22
    reserved, receipt = action(rows, 12, 2, 'reserve_capacity')
    assert reserved['resource'] == 81 and reserved['units'] == 2
    for n, kind in [(13, 'occupy_capacity'), (14, 'release_capacity')]:
        tick, _ = action(rows, n, 2, kind)
        assert tick['token'] == receipt['created_tokens'][0]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('exe', type=Path)
    parser.add_argument('output', type=Path)
    parser.add_argument('--repo', type=Path, default=Path.cwd())
    parser.add_argument('--cities', type=Path)
    args = parser.parse_args()
    if not __debug__:
        parser.error('Python assertions must be enabled')
    exe = args.exe.resolve(strict=True)
    previous = args.repo / 'docs/evidence/jprod-commute-20261129'
    helper = runpy.run_path(str(previous / 'check_commute.py'))
    fingerprint = helper['fingerprint']
    refs = json.loads((previous / 'comparison.json').read_bytes())['runs']
    cities = args.cities or args.repo / 'work/jprod-commute/final01'
    args.output.mkdir(parents=True, exist_ok=False)
    summary = {'exe_sha256': helper['digest'](exe.read_bytes()), 'runs': []}
    for choice in ('on-time', 'late'):
        prior, = [r for r in refs if r['origin'] == r['departure'] == choice]
        source = cities / f'{choice}-{choice}-same-store/world'
        genesis, prefix, roads, base = helper['archive'](source)
        assert len(prefix) == prior['sequence'] and genesis == prior['genesis']
        assert fingerprint(base) == prior['engine_sha256'] and fingerprint(prefix) == prior['receipts_sha256']
        assert fingerprint(roads) == prior['daily_road_proofs_sha256']
        late = choice == 'late'
        result, cold = [run_city(exe, source, args.output / f'{choice}-{name}', late, relocate, prior, helper)
                        for name, relocate in [('same-store', False), ('relocated', True)]]
        assert result == cold, ('cold replay divergence', choice)
        status, (end_genesis, rows, end_roads, engine) = result
        assert end_genesis == genesis and roads == end_roads and rows[:len(prefix)] == prefix
        assert len(rows) == status['sequence']
        tail = {r['operation_id']: r for r in rows[len(prefix):]}
        assert len(tail) == len(rows) - len(prefix)
        verify_receipts(tail, late)
        w = engine['world']
        assert w['town']['state'] == base['world']['town']['state']
        actual = {r['value']['id']: r['value']['cash'] for r in w['accounts']['slots'] if r['value']}
        assert actual == {int(k): v['cash'] for k, v in status['accounts'].items()}
        quantities = {r['value']['id']: r['value']['quantity'] for r in w['stocks']['slots'] if r['value']}
        assert all(quantities[k] == quantity(status, k) for k in (1, 15))
        repair = w['facility_work']['maintenance']['repair']
        old_repair = base['world']['facility_work']['maintenance']['repair']
        assert repair.get('purchase') == old_repair.get('purchase')
        assert repair['material_cost'] - old_repair['material_cost'] == (25 if late else 10)
        if late:
            assert repair.get('third_purchase') is None
        else:
            assert repair['third_purchase'] == status['purchase']['purchase']
            assert status['purchase']['incoming_remaining'] == status['purchase']['remaining_basis'] == 0
        capital = w['asset_capital']['state']
        assert capital['subsequent_expense'] == status['capital']['subsequent_expense']
        assert capital['charged_subsequent_expense'] == base['world']['asset_capital']['state']['charged_subsequent_expense']
        summary['runs'].append(dict(origin=choice, original_engine_sha256=fingerprint(base),
            original_receipts_sha256=fingerprint(prefix), sequence=len(rows), receipts_sha256=fingerprint(rows),
            engine_sha256=fingerprint(engine), daily_road_proofs_sha256=fingerprint(roads),
            labor=status['labor'], maintenance=status['maintenance'], equipment=status['equipment'],
            supplier_stock=quantities[1], owner_stock=quantities[15], accounts=actual, capital=capital,
            original_operations=[BASE + n for n in range(1,15) if BASE+n in tail],
            recovered_after_material_refusal=not late,
            checkpoints=['road','inspection-complete','servicing'] if late else ['road','ordered','received','servicing']))
        helper['save'](args.output / 'comparison.json', summary)


if __name__ == '__main__':
    main()
