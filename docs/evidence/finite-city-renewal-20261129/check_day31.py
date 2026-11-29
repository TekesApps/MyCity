"""Exercise both decisions against a cloned, published day-31 city using only the CLI."""
from pathlib import Path
import argparse, hashlib, json, subprocess
parser = argparse.ArgumentParser()
parser.add_argument('executable', type=Path)
parser.add_argument('day31', type=Path, help='folder containing world/ and published status stdout')
parser.add_argument('output', type=Path)
args = parser.parse_args()
args.output.mkdir()
def run(city, command, label, ok=True):
    p = subprocess.run([args.executable,'finite-city',city/'world',command],capture_output=True)
    (city/(label+'.stdout')).write_bytes(p.stdout)
    (city/(label+'.stderr')).write_bytes(p.stderr)
    assert (p.returncode==0)==ok, (command,p.stderr[-1500:])
    return json.loads(p.stdout if ok else p.stderr)

old = json.loads(next(f for f in sorted(args.day31.glob('*-status.stdout'),reverse=True) if f.stat().st_size).read_bytes())
results = {}
for choice,other in [('on-time','late'),('late','on-time')]:
    city=args.output/choice
    city.mkdir()
    subprocess.run(['cp','-Rc',args.day31/'world',city/'world'],check=True)
    start=run(city,'status','01-upgrade')
    assert all(start[k]==v for k,v in old.items() if k!='next_commands'), [k for k,v in old.items() if start.get(k)!=v]
    run(city,'operate','02-premature',False)
    assert run(city,'status','03-after-rejection')==start
    wip=run(city,'renew-'+choice,'04-wip')
    assert wip['phase']=='cycle2-refilling' and wip['generator']['completed']==2 and wip['generator']['cost']>0
    assert run(city,'status','05-reopen-wip')==wip
    run(city,'renew-'+other,'06-conflict',False)
    assert run(city,'renew-'+choice,'07-replay-start')==wip
    end=run(city,'operate','08-end')
    assert run(city,'status','09-reopen-end')==end
    assert run(city,'operate','10-repeat-end')==end
    assert end['phase']=='cycle2-operated' and end['town_day']==37
    assert end['renewal']==choice and end['generator']['completed']==3
    assert end['generator']['phase']=='Idle' and end['boot_fees']-start['boot_fees']==300
    term=end['renewed_payroll']
    shifts=6 if choice=='on-time' else 5
    assert term['started']==(37-shifts)*86400 and term['spec']['ends_at']==37*86400
    assert term['spec']['id']==23 and term['spec']['payer']==7 and term['spec']['payee']==2
    assert term['work_seconds']==shifts*28800 and term['accrued']==term['billed']==term['paid']==shifts*80 and term['remainder']==0 and not term['working']
    assert {k:v for k,v in end['payroll'].items() if k!='last_accrual'}=={k:v for k,v in old['payroll'].items() if k!='last_accrual'}
    raw=start['stocks']['15']['quantity']; power=start['stocks']['3002']['quantity']//1000
    sales=min(raw,600) if choice=='on-time' else min(raw,100+min(400,power))
    assert raw-end['stocks']['15']['quantity']==sales
    assert end['stocks']['3002']['quantity']==(power+400-sales)*1000
    assert end['boot_exports'][0]-start['boot_exports'][0]==sales*1000
    assert sum(a['cash'] for a in end['accounts'].values())==3100000
    assert end['cycle2_market']['32']['actual_sales']==(100 if choice=='on-time' else 0)
    assert end['cycle2_market']['36']['actual_sales']==(100 if choice=='on-time' else min(100,max(0,power-300)))
    assert end['cycle2_market']['37']['actual_sales']==(min(100,max(0,raw-500)) if choice=='on-time' else 100)
    # Each unit earns ten cents. Original raw basis and metered power each cost one.
    # Wages include idle time. The opening tax rule assesses half of positive daily margin.
    margin=sales*8-term['accrued']
    assessed=margin//2
    today=end['cycle2_market']['37']['actual_sales']
    assert end['tax']['cumulative_assessed']==start['tax']['cumulative_assessed']+assessed
    assert end['tax']['retained_earnings_cents']==start['tax']['retained_earnings_cents']+margin-assessed
    taxes_paid=assessed-(today*8-80)//2
    assert end['accounts']['7']['cash']==start['accounts']['7']['cash']+9*sales-term['paid']-taxes_paid
    assert end['accounts']['1']['cash']==start['accounts']['1']['cash']+7*sales+taxes_paid
    assert end['accounts']['2']['cash']==start['accounts']['2']['cash']+term['paid']-17*sales
    results[choice]=dict(day31_hash=start['state_hash'],day37_hash=end['state_hash'],sales=sales,work_seconds=term['work_seconds'],paid=term['paid'],stocks={k:[x['quantity'],x['basis']] for k,x in end['stocks'].items()},company_cash=end['accounts']['7']['cash'],tax=end['tax'],wip=wip['generator'],sequence=end['sequence'])
    print(choice, results[choice], flush=True)
a,b=results.values()
assert a['day31_hash']==b['day31_hash'] and a['tax']['cumulative_assessed']>b['tax']['cumulative_assessed'] and a['company_cash']!=b['company_cash']
(args.output/'comparisons.json').write_text(json.dumps(results,indent=2)+'\n')
