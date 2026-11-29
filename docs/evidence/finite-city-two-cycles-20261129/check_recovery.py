"""Run both full-city decisions continuously and through twelve real process interruptions."""
import argparse
import hashlib
import json
import signal
import subprocess
import time
from pathlib import Path

DAY = 86400
FIRST_DUE = 30 * DAY + 61200
SECOND_DUE = FIRST_DUE + 30 * DAY

def digest(data):
    return hashlib.sha256(data).hexdigest()

def canonical(value):
    return json.dumps(value, ensure_ascii=False, sort_keys=True, separators=(',', ':')).encode()

def save(path, data):
    path.write_text(json.dumps(data, ensure_ascii=False, indent=2) + '\n')

def live_root(world):
    pointer = json.loads((world / 'CURRENT.json').read_bytes())
    raw = (world / f"root-{pointer['slot']}.json").read_bytes()
    return json.loads(raw) if digest(raw) == pointer['root_sha256'] else None

def archive(world):
    root = live_root(world)
    assert root and root['wal_end'] == 0, 'expected a completed CLI checkpoint'
    reference = root['checkpoint']
    originals, roads = {}, {}
    engine = None
    while reference:
        generation = reference['generation']
        index_bytes = (world / f'checkpoint-index-{generation}.json').read_bytes()
        assert digest(index_bytes) == reference['sha256']
        index = json.loads(index_bytes)
        data = (world / f'checkpoint-{generation}.json').read_bytes()
        assert digest(data) == index['data_sha256']
        checkpoint = json.loads(data)
        assert checkpoint['previous'] == index['previous']
        assert checkpoint['genesis_sha256'] == root['genesis_sha256']
        if engine is None:
            engine = json.loads(bytes(checkpoint['engine']))
        batch = checkpoint['receipts']
        assert index['operations'] == [row['operation_id'] for row in batch]
        start = checkpoint['sequence'] - len(batch) + 1
        for sequence, row in enumerate(batch, start):
            assert sequence not in originals
            originals[sequence] = row
            for action in filter(None, row['actions']):
                if action['kind'] == 'town_transport_settle':
                    sha = bytes(action['proof_sha256']).hex()
                    assert digest((world / f'town-proof-{sha}.json').read_bytes()) == sha
                    day = action['service_day']
                    assert day not in roads and row['outcome']['Ok']['town']['day'] == day
                    roads[day] = sha
        reference = checkpoint['previous']
    assert set(originals) == set(range(1, root['sequence'] + 1))
    assert len({r['operation_id'] for r in originals.values()}) == len(originals)
    assert set(roads) == set(range(1, 62))
    return root['genesis_sha256'], [originals[i] for i in sorted(originals)], roads, engine

def cli(exe, world, command, name, expected_error=False):
    result = subprocess.run([exe, 'finite-city', world, command], capture_output=True, timeout=240)
    (world.parent / (name + '.stdout')).write_bytes(result.stdout)
    (world.parent / (name + '.stderr')).write_bytes(result.stderr)
    if expected_error:
        assert result.returncode != 0 and 'conflict' in json.loads(result.stderr)['error']
    else:
        assert result.returncode == 0, (command, result.stderr)
        return json.loads(result.stdout)

def cut(exe, world, command, label, at):
    with (world.parent / (label + '-cut.stdout')).open('wb') as out, (world.parent / (label + '-cut.stderr')).open('wb') as err:
        process = subprocess.Popen([exe, 'finite-city', world, command], stdout=out, stderr=err)
        deadline = time.monotonic() + 240
        try:
            while process.poll() is None and time.monotonic() < deadline:
                try:
                    root = live_root(world)
                except FileNotFoundError:
                    root = None
                if root and root['sequence'] >= at:
                    process.kill()
                    assert process.wait(timeout=15) == -signal.SIGKILL
                    return process.pid, root['sequence']
                time.sleep(0.0005)
            raise AssertionError((label, 'missed interruption', at, process.poll()))
        finally:
            if process.poll() is None:
                process.kill()
                process.wait()

def fields(engine):
    world = engine['world']
    return {
        'payroll_and_timeline_claims': engine['timeline'],
        'facility_work_and_wages': world['facility_work']['state'],
        'members_and_qualifications': [world['member_activity'], world['payroll_members'], world['qualification']],
        'inventories_and_lot_costs': world['stocks'],
        'accounts_and_protected_funds': world['accounts'],
        'boot_and_fees': world['boot'],
        'capital_costs_and_depreciation': world['asset_capital'],
        'town_sales_transport_and_tax': world['town'],
        'equipment_and_orders': world['facility_work']['maintenance'],
        'venue_capacity_and_leases': [world['venue'], engine['resources'], engine['leases']],
    }

def exercise(exe, folder, choice):
    cmd = 'run-' + choice
    ref, replay = folder/'continuous'/'world', folder/'interrupted'/'world'
    ref.parent.mkdir(parents=True)
    replay.parent.mkdir()
    # The reference holds one Store and one OS process from genesis to day 61.
    final = cli(exe, ref, cmd, 'full-run')
    assert final['town_day'] == 61 and final['phase'] == 'cycle-closed'
    assert final == cli(exe, ref, 'status', 'final-reopen')
    genesis, rows, roads, engine = archive(ref)
    index = {r['operation_id']: i for i, r in enumerate(rows, 1)}
    cuts = []
    for cycle, work_op, release_op, batch in [(1,21050004,21060009,21040001),(2,21080007,21080013,21070004)]:
        for activity, target in [('refill',index[batch]),('repair',index[work_op]+1),('settlement',index[release_op]+2)]:
            name = f'cycle-{cycle}-{activity}'
            pid, seen = cut(exe, replay, cmd, name, target)
            partial = cli(exe, replay, 'status', name+'-cold')
            seq, at = partial['sequence'], partial['game_seconds']
            assert seen <= seq < final['sequence']
            if activity == 'refill':
                assert partial['generator']['phase'] == 'Running' and partial['generator']['completed'] == cycle, (name, seq, at)
                assert partial['generator']['cost'] > 0
            elif activity == 'repair':
                assert partial['maintenance']['suspended'] and partial['resources']['81']['capacity'] == 0
                assert partial['labor']['phase']=='active' and (cycle-1)*3960 < partial['labor']['work_seconds'] < cycle*3960, (name, seq, partial['labor'])
            else:
                start = FIRST_DUE + 4561 if cycle == 1 else SECOND_DUE + 3960
                day = 31 if cycle == 1 else 61
                assert start < at <= day*DAY and partial['town_day']==day-1 and seq<index[21030000+day], (name,seq,at)
            cuts.append({'cut':name,'pid':pid,'exit':-9,'observed_sequence':seen,'recovered_sequence':seq,'clock':at,'state_hash':partial['state_hash']})
            save(folder/'cuts.json',cuts)
            if len(cuts)==1:
                other='run-late' if choice=='on-time' else 'run-on-time'
                cli(exe,replay,other,'conflicting-decision',True)
                assert cli(exe,replay,'status','after-conflict')==partial
    recovered = cli(exe, replay, cmd, 'finish')
    assert recovered == final and cli(exe,replay,cmd,'retry') == final
    genesis2, rows2, roads2, engine2 = archive(replay)
    assert genesis2 == genesis and roads2 == roads and len(rows2) == len(rows)
    for i,(before,after) in enumerate(zip(rows,rows2),1):
        assert before == after, ('original receipt at sequence', i, before['operation_id'])
    checks={}
    for key, before in fields(engine).items():
        after=fields(engine2)[key]
        assert before == after, key
        checks[key]=digest(canonical(before))
    assert engine == engine2
    evidence={'choice':choice,'genesis':genesis,'day':61,'hash':final['state_hash'],'sequence':final['sequence'],
              'identical_original_receipts':len(rows),'all_receipts_sha256':digest(canonical(rows)),
              'identical_daily_road_proofs':len(roads),'road_proofs_sha256':digest(canonical(roads)),
              'identical_engine_sha256':digest(canonical(engine)),'compared_fields_sha256':checks,'interruptions':cuts}
    save(folder/'comparison.json',evidence)
    return evidence

if __name__ == '__main__':
    parser=argparse.ArgumentParser()
    parser.add_argument('executable',type=Path)
    parser.add_argument('output',type=Path)
    args=parser.parse_args()
    args.output.mkdir()
    reports=[exercise(args.executable.resolve(),args.output/c,c) for c in ('on-time','late')]
    assert reports[0]['genesis']==reports[1]['genesis'] and reports[0]['hash']!=reports[1]['hash']
    save(args.output/'comparison.json',{'program_sha256':digest(args.executable.read_bytes()),'branches':reports})
    print([(r['choice'],r['identical_original_receipts'],len(r['interruptions'])) for r in reports])
