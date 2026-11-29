"""Read the published head of each original continuous city, without opening a writable Store."""
import hashlib
import json
from pathlib import Path

repo = Path(__file__).resolve().parents[3]
cities = repo / "work/finite-city-21-cycles/replay-release01/cities"


def checked(path, digest):
    data = path.read_bytes()
    if hashlib.sha256(data).hexdigest() != digest:
        raise ValueError(f"content hash mismatch for {path}")
    return json.loads(data)


def snapshot(branch):
    folder = cities / branch / "continuous/world"
    pointer = json.loads((folder / "CURRENT.json").read_bytes())
    root = checked(folder / f"root-{pointer['slot']}.json", pointer['root_sha256'])
    ref = root['checkpoint']
    gen = ref['generation']
    index = checked(folder / f'checkpoint-index-{gen}.json', ref['sha256'])
    checkpoint = checked(folder / f'checkpoint-{gen}.json', index['data_sha256'])
    assert root['wal_end'] == 0 and checkpoint['sequence'] == root['sequence'] == 1588
    assert checkpoint['genesis_sha256'] == root['genesis_sha256']
    engine = json.loads(bytes(checkpoint['engine']))
    world = engine['world']
    town = world['town']
    digest = bytes(town['profile']['transport_allocation_sha256']).hex()
    allocation = checked(folder / f'town-allocation-{digest}.json', digest)
    service = world['service_needs']['delivery']
    work = world['facility_work']['state']
    proof_hash = bytes(town['state']['last_transport']['issued_proof_sha256']).hex()
    proof = checked(folder / f'town-proof-{proof_hash}.json', proof_hash)
    return dict(root_sha256=pointer['root_sha256'], checkpoint_sha256=index['data_sha256'],
                genesis_sha256=root['genesis_sha256'], sequence=root['sequence'],
                clock=engine['timeline']['progress'], housing_units=world['housing']['state']['units'],
                venues=world['venue']['opening']['venues'], employment=work['opening']['contracts'],
                effective_shift_end=work['service_shift_end'], record=work['records'][0]['stopped'],
                work_phase=work['records'][0]['phase'], police_routes=service['opening']['routes'],
                police_crews=service['opening']['crews'], police_entrances=service['opening']['graph']['entrances'],
                police_edge_state=service['edge_open'], market_hash=digest, quote=town['profile']['delivery'],
                market_entrances=allocation['opening']['entrances'], market_demand=allocation['opening']['demands'],
                market_partitions=allocation['partitions'], road_policy=allocation['demand_repeat_policy'],
                market_day=town['state']['last_summary'], market_proof=proof,
                catalog=root.get('spatial_transport_catalog_sha256'), permissions=engine.get('spatial_permissions'))


print(json.dumps({branch: snapshot(branch) for branch in ('on-time','late')}, indent=2))
