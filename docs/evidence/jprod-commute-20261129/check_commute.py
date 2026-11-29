"""Compare two retained day-61 cities, four dated shifts, and eight formal CLI journeys.

Usage: python3 check_commute.py EXECUTABLE NEW_OUTPUT [--cities SOURCE] [--repo REPO]
Each command exits normally. The relocated runs reopen an exact copy mid-journey and mid-work.
"""
import argparse
import hashlib
import json
import subprocess
from pathlib import Path

DAY = 86400
START = 90 * DAY + 61200 + 600
END = START + 360
ROLES = [('gate', 2, 11), ('home', 1, 11), ('site', 7, 12)]
PROFILE = '8090d05932314bad9d4c5554f86682daa9ec97d1973032ad0c4fb8789868b617'


def digest(raw):
    return hashlib.sha256(raw).hexdigest()


def fingerprint(obj):
    return digest(json.dumps(obj, ensure_ascii=False, sort_keys=True, separators=(',', ':')).encode())


def save(path, data):
    path.write_text(json.dumps(data, indent=2, ensure_ascii=False) + '\n')


def checked(path, expected):
    raw = path.read_bytes()
    assert digest(raw) == expected, path
    return json.loads(raw)


def archive(path):
    pointer = json.loads((path / 'CURRENT.json').read_bytes())
    root = checked(path / f"root-{pointer['slot']}.json", pointer['root_sha256'])
    assert root['wal_end'] == 0, path
    ref = root['checkpoint']
    rows, proofs, engine = {}, {}, None
    while ref:
        generation = ref['generation']
        index = checked(path / f'checkpoint-index-{generation}.json', ref['sha256'])
        body = checked(path / f'checkpoint-{generation}.json', index['data_sha256'])
        assert index['previous'] == body['previous'] and root['genesis_sha256'] == body['genesis_sha256']
        if engine is None:
            engine = json.loads(bytes(body['engine']))
        batch = body['receipts']
        assert index['operations'] == [r['operation_id'] for r in batch]
        for i, row in enumerate(batch, body['sequence'] - len(batch) + 1):
            assert i not in rows
            rows[i] = row
            for action in filter(None, row['actions']):
                if action['kind'] == 'town_transport_settle':
                    day = action['service_day']
                    sha = bytes(action['proof_sha256']).hex()
                    proof = checked(path / f'town-proof-{sha}.json', sha)
                    assert proof['service_day'] == day and day not in proofs
                    proofs[day] = sha
        ref = body['previous']
    assert set(rows) == set(range(1, root['sequence'] + 1))
    return root['genesis_sha256'], [rows[i] for i in sorted(rows)], proofs, engine


def clone(source, dest):
    subprocess.run(["cp", "-Rc", source, dest], check=True)
    return dest


def command(exe, world, folder, label, *args, reject=False):
    args = [str(x) for x in args]
    process = subprocess.run([str(exe), 'finite-city', str(world), 'commute', *args],
                             timeout=600, capture_output=True)
    (folder / f'{label}.stdout').write_bytes(process.stdout)
    (folder / f'{label}.stderr').write_bytes(process.stderr)
    save(folder / f'{label}.process.json', dict(args=args, code=process.returncode))
    if reject:
        assert process.returncode != 0 and any(reason in process.stderr for reason in
            (b'Unauthorized', b'InvalidOperation', b'Resource')), (args, process.stderr)
        return
    assert process.returncode == 0, (args, process.stderr[-2000:])
    return json.loads(process.stdout)


def rejects(exe, source, folder):
    folder.mkdir()
    world = clone(source, folder / 'world')
    baseline = command(exe, world, folder, 'initial', 'status')
    for i, (role, account, gate) in enumerate([('gate', 1, 11), ('home', 2, 11),
                                               ('site', 2, 12), ('site', 7, 11), ('home', 1, 11)]):
        command(exe, world, folder, f'rejected-{i}', 'register', role, account, gate,
                115059001 + i, reject=True)
        after = command(exe, world, folder, f'after-{i}', 'status')
        for field in ('state', 'labor', 'accounts', 'resource', 'maintenance', 'clock'):
            assert after[field] == baseline[field], ('rejection changed', field)


def prepare(exe, source, folder):
    folder.mkdir()
    world = clone(source, folder / 'world')

    def run(label, *args):
        return command(exe, world, folder, label, *args)

    baseline = run('initial', 'status')
    assert baseline['clock'] == 61 * DAY and baseline['sequence'] == 1588
    for i, (role, actor, gate) in enumerate(ROLES):
        status = run(role, 'register', role, actor, gate, 115050001 + i)
        signatures = status['state']['signatures']
        assert [row['actor'] for row in signatures if row] == [r[1] for r in ROLES[:i+1]]
        assert [row['operation'] for row in signatures if row] == list(range(115050001,115050002+i))
    s = status['state']
    assert [s[k] for k in ('unit','lease','household','venue','home_entrance','work_entrance')] == [71,901,7,1591,11,12]
    assert bytes(s['profile_sha256']).hex() == PROFILE
    scheduled = run('schedule', 'schedule')
    assert scheduled['maintenance']['suspended']
    return world, scheduled


def journey(exe, source, folder, choice, relocated, scheduled):
    folder.mkdir()
    world = clone(source, folder / 'world')

    def run(label, *args):
        return command(exe, world, folder, label, *args)

    assert run('scheduled', 'status') == scheduled
    departed = run('departure', f'depart-{choice}')
    trip = departed['state']['trip']
    route = trip['route']
    arrival = START + (120 if choice == 'late' else 0)
    assert (trip['starts'],trip['ends'],trip['earliest_arrival']) == (START, END, arrival)
    assert trip['departure']['at'] == arrival - 81 and trip['departure']['actor'] == 2
    assert trip['arrival'] is None and trip['missed'] is None
    assert bytes(route['profile_sha256']).hex() == PROFILE and len(bytes(route['input_fingerprint'])) == 32
    assert [route[k] for k in ('origin','destination','origin_owner','destination_owner','edges','capacity_people','seconds')] == [11,12,2,7,[21,24],4,81]
    assert route['members'] == {'start':0,'end':4}
    mid = run('road-middle','midpoint')
    assert mid['clock'] == trip['departure']['at'] + 40 and mid['state']['trip']['arrival'] is None
    assert mid['labor'] == scheduled['labor'] and mid['resource']['occupied'] == 0
    assert mid['members']['active_count'] == 1 and mid['accounts'] == scheduled['accounts']
    if relocated:
        negative = clone(world, folder / 'early-entrance-world')
        command(exe, negative, folder, 'early-entrance', 'enter-now', reject=True)
        unchanged = command(exe, negative, folder, 'after-early-entrance', 'status')
        for field in ('state','labor','resource','members','accounts','clock'):
            assert unchanged[field] == mid[field], ('premature entrance changed',field)
        missed_world = clone(world, folder / 'missed-shift-world')
        missed = command(exe, missed_world, folder, 'missed', 'miss-shift')
        assert missed['state']['trip']['arrival'] is None and missed['state']['trip']['missed']['at'] == END
        assert missed['members']['active_count'] == 0 and missed['resource']['reserved'] == missed['resource']['occupied'] == 0
        assert missed['labor'] == scheduled['labor'] and missed['accounts'] == scheduled['accounts']
        assert missed['maintenance']['suspended'] and missed['maintenance']['due']
        assert missed == command(exe, missed_world, folder, 'missed-retry', 'miss-shift')
        world = clone(world, folder / 'road-reopen-world')
        assert run('cold-road','status') == mid
    entered = run('enter','enter')
    assert entered['clock'] == arrival and entered['state']['trip']['arrival']['at'] == arrival
    assert entered['resource']['occupied'] == 4 and entered['labor']['phase'] == 'active'
    workmid = run('work-middle','work-midpoint')
    assert workmid['clock'] == arrival + 120
    assert workmid['labor']['work_seconds'] - scheduled['labor']['work_seconds'] == 120
    if relocated:
        world = clone(world, folder / 'work-reopen-world')
        assert run('cold-work','status') == workmid
    final = run('finish','finish')
    assert run('cold-final','status') == final
    worked, wage = (240,533) if choice == 'late' else (360,800)
    assert run('finish-retry','finish') == final
    assert final['clock'] == END and final['resource']['occupied'] == 0
    assert final['members']['active_count'] == 0
    maintain = final['maintenance']
    assert maintain['suspended'] and maintain['due'] and maintain['services_completed'] == 2
    assert maintain['inspections_completed'] == (2 if choice == 'late' else 3)
    assert maintain['inspection_work'] == (960 if choice == 'late' else 0)
    assert final['labor']['wage_remainder'] == (1200 if choice == 'late' else 0)
    assert final['labor']['id'] == 22 and final['labor']['phase'] == 'stopped'
    assert final['labor']['work_seconds'] - scheduled['labor']['work_seconds'] == worked
    for key in ('earned_cents','paid_cents'):
        assert final['labor'][key] - scheduled['labor'][key] == wage, key
    for actor, delta in [('2',wage),('7',-wage)]:
        assert final['accounts'][actor]['cash'] - scheduled['accounts'][actor]['cash'] == delta
    return final, archive(world)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('executable', type=Path)
    parser.add_argument('output', type=Path)
    parser.add_argument('--repo', type=Path, default=Path.cwd())
    parser.add_argument('--cities', type=Path)
    if not __debug__:
        parser.error("verification requires Python assertions; run without -O")
    args = parser.parse_args()
    exe, out = args.executable.resolve(strict=True), args.output.resolve()
    cities = args.cities or args.repo / 'work/finite-city-21-cycles/replay-release01/cities'
    retained = args.repo / 'docs/evidence/finite-city-two-cycles-20261129/comparison.json'
    refs = {item['choice']:item for item in json.loads(retained.read_bytes())['branches']}
    out.mkdir(parents=True, exist_ok=False)
    results = {'exe_sha256':digest(exe.read_bytes()), 'runs':[]}
    for origin in ('on-time','late'):
        source = cities / origin / 'continuous/world'
        genesis, original_rows, original_roads, original_engine = archive(source)
        assert len(original_rows) == 1588 and set(original_roads) == set(range(1,62))
        assert fingerprint(original_rows) == refs[origin]['all_receipts_sha256']
        assert fingerprint(original_engine) == refs[origin]['identical_engine_sha256']
        rejects(exe, source, out / f'{origin}-rejections')
        signed_world, scheduled = prepare(exe, source, out / f'{origin}-scheduled')
        for choice in ('on-time','late'):
            results_for_path = []
            for label in ('same-store','relocated'):
                results_for_path.append(journey(exe, signed_world, out / f'{origin}-{choice}-{label}',
                                                choice, label=='relocated', scheduled))
            (status, a), (reopened_status, b) = results_for_path
            assert a == b and status == reopened_status
            g, rows, roads, engine = a
            assert g == genesis and rows[:len(original_rows)] == original_rows
            assert set(roads) == set(range(1,91)) and original_roads.items() <= roads.items()
            assert len(rows) == status['sequence']
            operations = {r['operation_id']:r for r in rows[len(original_rows):]}
            for i,(role,actor,gate) in enumerate(ROLES):
                signed = operations[115050001+i]
                assert 'Ok' in signed['outcome'] and signed['actor'] == actor
                action, = [x for x in signed['actions'] if x is not None]
                assert action['kind'] == 'commute' and action['command']['kind'] == 'register'
                assert action['command']['entrance'] == gate
                assert action['command']['authority'] == ['home_gate','residence','workplace'][i]
                assert action['command']['asset'] == (1591 if role=='site' else 71)
            assert engine['world']['housing']['state']['units'][0]['lease_id'] == 901
            results['runs'].append(dict(origin=origin, departure=choice, sequence=len(rows),
                genesis=g, original_engine_sha256=fingerprint(original_engine),
                original_receipts_sha256=fingerprint(original_rows), receipts_sha256=fingerprint(rows),
                engine_sha256=fingerprint(engine), daily_road_proofs_sha256=fingerprint(roads),
                daily_road_proofs=len(roads), clock=status['clock'], labor=status['labor'],
                maintenance=status['maintenance'], state=status['state'],
                starting_labor=scheduled['labor'], starting_accounts=scheduled['accounts'],
                final_accounts=status['accounts'], checked_paths=['same-store','relocated'],
                checkpoints=['road +40s','work +120s'], missed_shift_tested=True))
            save(out / 'comparison.json',results)


if __name__ == '__main__':
    main()
