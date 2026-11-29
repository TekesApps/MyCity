"""Resume a v237 day37 city and account for its second service using the public CLI."""
import argparse, json, subprocess
from pathlib import Path
parser=argparse.ArgumentParser()
parser.add_argument('exe',type=Path);parser.add_argument('origin',type=Path);parser.add_argument('dest',type=Path)
a=parser.parse_args();a.dest.mkdir()
subprocess.run(['cp','-Rc',a.origin/'world',a.dest/'world'],check=True)
ordinal=0
def call(cmd,expect=None):
 global ordinal
 ordinal+=1
 p=subprocess.run([a.exe,'finite-city',a.dest/'world',cmd],capture_output=True)
 prefix=a.dest/f'{ordinal:02}-{cmd}'
 prefix.with_suffix('.stdout').write_bytes(p.stdout);prefix.with_suffix('.stderr').write_bytes(p.stderr)
 if expect is None:
  assert p.returncode==0,(cmd,p.stderr[-1200:]);return json.loads(p.stdout)
 assert p.returncode!=0 and expect in p.stderr.decode(),(cmd,p.returncode,p.stderr[-1200:])
def snapshot(cmd):
 v=call(cmd)
 assert call('status')==v
 assert call(cmd)==v
 return v
def cash(v,acct):return v['accounts'][str(acct)]['cash']
def stock(v,stock):return v['stocks'][str(stock)]['quantity']
old=json.loads((a.origin/'08-end.stdout').read_bytes());base=call('status');assert base['state_hash']==old['state_hash'] and base['sequence']==old['sequence']
q=stock(base,15); need=max(0,25-q); price=(need*2)//5
out=snapshot('second-outage')
assert out['town_day']==60 and out['game_seconds']==60*86400+61200
assert out['maintenance']['due'] and out['maintenance']['suspended'] and out['resources']['81']['capacity']==0
assert out['maintenance']['inspections_completed']==out['maintenance']['services_completed']==1
assert out['labor']['work_seconds']==3960 and out['labor']['paid_cents']==8800 and stock(out,15)==q
call('second-start','Unauthorized')
assert call('status')['state_hash']==out['state_hash']
staff=snapshot('second-crew')
assert staff['maintenance']['crew_assessment_operation'] and staff['resources']['1592']['occupied']==4
assert staff['labor']==out['labor']
if need:
 call('second-start','Stock')
 assert call('status')['state_hash']==staff['state_hash']
 order=snapshot('second-order')
 assert stock(order,15)==0 and stock(order,1)==stock(out,1) and cash(order,7)==cash(out,7)
 assert order['material_purchase']['existing_remaining']==q and order['material_purchase']['incoming_remaining']==0
 supply=snapshot('second-receive')
 assert stock(supply,1)==stock(out,1)-need and cash(supply,4)==cash(out,4)+price and cash(supply,7)==cash(out,7)-price
 assert supply['material_purchase']['existing_remaining']==q and supply['material_purchase']['incoming_remaining']==need
else:
 call('second-order','out of order')
partial=snapshot('second-start')
assert partial['phase']=='second-servicing' and partial['maintenance']['suspended']
assert partial['labor']['work_seconds']==6121 and partial['labor']['earned_cents']==13602 and partial['labor']['paid_cents']==8800
assert partial['maintenance']['inspections_completed']==2 and partial['maintenance']['service_material']==12
done=snapshot('second-finish')
assert done['labor']['work_seconds']==7920 and done['labor']['earned_cents']==done['labor']['paid_cents']==17600
assert done['maintenance']['inspections_completed']==done['maintenance']['services_completed']==2
assert not done['maintenance']['suspended'] and not done['maintenance']['due']
assert done['resources']['81']['capacity']==2 and done['resources']['81']['occupied']==0 and done['resources']['1592']['occupied']==0
assert done['capital']['subsequent_expense']-base['capital']['subsequent_expense']==8800+min(q,25)+price
assert cash(done,7)==cash(out,7)-price-8800 and cash(done,2)==cash(out,2)+8800
assert stock(done,15)==max(q-25,0)
end=snapshot('close-cycle')
assert end['town_day']==61 and end['capital']['charged_subsequent_expense']==done['capital']['subsequent_expense']
assert end['tax']['retained_earnings_cents']==out['tax']['retained_earnings_cents']-(8800+min(q,25)+price)
assert sum(row['cash'] for row in end['accounts'].values())==3100000
result=dict(origin_hash=base['state_hash'],end_hash=end['state_hash'],sequence=end['sequence'],quantity_at37=q,newly_bought=need,purchase_cost=price,expense=8800+min(q,25)+price,earned=end['labor']['earned_cents'],maintenance=end['maintenance'],tax=end['tax'])
(a.dest/'result.json').write_text(json.dumps(result,indent=2)+'\n')
print(result,flush=True)
