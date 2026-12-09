#!/usr/bin/env python3
"""Independent black-box checks for Trace Lens. No upstream test code imported."""
from collections import Counter
import json, os, random, subprocess, sys, tempfile
from pathlib import Path
exe = Path(sys.argv[1]).resolve()
rng = random.Random(5361037)
results={}
def check(name, fn):
    try:
        fn()
    except (AssertionError, ValueError, KeyError) as ex:
        results[name]=False
        print(f"FAIL {name}: {ex}")
    else:
        results[name]=True
        print(f"PASS {name}")
def run(data, *opts, cwd=None):
    if not isinstance(data, bytes):
        data=b''.join(json.dumps(r).encode()+b'\n' for r in data)
    return subprocess.run([exe,'-',*opts],input=data,capture_output=True,cwd=cwd,timeout=15)
def ev(ts, run='R', span='S', action='read', phase='start', **extra):
    return dict(ts_ms=ts, run=run, span=span, action=action, phase=phase, **extra)
def output(reports):
    assert reports.returncode == 0, (reports.returncode, reports.stderr)
    return json.loads(reports.stdout)
def randomized_cases():
    for _ in range(60):
        rows=[]; expected=[]; counts=Counter()
        for i in range(14):
            rid=f'rid-{i%3}'; span=f'span-{i//3}'; t=i*20+100
            variant=rng.randrange(7)
            starts=[ev(t,rid,span)]
            if variant<3:
                phase=['ok','error','deny'][variant]
                end=ev(t+9,rid,span,phase=phase)
                rows.extend(starts+[end])
                expected.append((rid,span,t,9,phase))
                if phase!='ok':counts['tool_error' if phase=='error' else 'policy_denied']+=1
            if variant==3:
                rows.extend(starts)
                counts['unfinished_span']+=1
            if variant==4:
                rows.append(ev(t,rid,span,phase='deny'))
                counts['policy_denied']+=1
            if variant==5:
                rows.extend(starts+[ev(t+3,rid,span,action='other',phase='ok'),ev(t+5,rid,span,phase='ok')])
                counts['action_mismatch']+=1
                expected.append((rid,span,t,5,'ok'))
            if variant==6:
                rows.append(ev(t,rid,span,phase='ok'))
                counts['orphan_result']+=1
        rng.shuffle(rows)
        obj=output(run(rows))
        assert [x['ts_ms'] for x in obj['events']]==sorted(x['ts_ms'] for x in rows)
        assert [(x['run'],x['span'],x['start_ms'],x['duration_ms'],x['outcome']) for x in obj['spans']]==expected
        assert Counter(x['code'] for x in obj['findings'])==counts
def stable_equal_ts():
    obj=output(run([ev(97,phase='ok'),ev(97),ev(97,phase='ok')]))
    assert [e['phase'] for e in obj['events']]==['ok','start','ok']
    assert obj['spans'][0]['duration_ms']==0
    assert [e['code'] for e in obj['findings']]==['orphan_result']
def render_formats():
    fixture=[ev(399,'R2',phase='ok'),ev(400),ev(405,phase='error',reason_code='test_case'),ev(389,'R2')]
    h=run(fixture,'--format','html')
    assert h.returncode==0 and b'default-src' in h.stdout and b'test_case' in h.stdout
    p=output(run(fixture,'--format','perfetto'))
    assert sorted((e['ts'],e['dur']) for e in p if e['ph']=='X')==[(0,10000),(11000,5000)]
    assert len({e['pid'] for e in p if e['ph']=='X'})==2
def valid_nonunicode_path():
    if os.name!='posix':return
    with tempfile.TemporaryDirectory() as d:
        p=os.fsencode(d)+b'/event-\xff.jsonl'
        with open(p,'wb') as f: f.write(json.dumps(ev(1)).encode())
        test=subprocess.run([os.fsencode(exe),p],capture_output=True)
        assert test.returncode==0, test.returncode
def dangerous_ambiguous_output():
    with tempfile.TemporaryDirectory() as d:
        result=run([ev(1)],'--out','--fail-on-findings',cwd=d)
        assert result.returncode==2 and not list(Path(d).iterdir()), result.returncode
def duplicate_format():
    result=run([ev(1)],'--format','html','--format','json')
    assert result.returncode==2, result.returncode
def byte_budget():
    result=run((b' '*16383+b'\n')*4200+json.dumps(ev(1)).encode())
    assert result.returncode==2, result.returncode
def invalid_schema():
    for bad in [b'',b'\xff',b'{}', b'{"ts_ms":1,"run":"R","span":"S","action":"read","phase":"start","extra":"sample_field"}',json.dumps(ev(-1)).encode(),json.dumps(ev(1,action="spaces here")).encode(),json.dumps(ev(1,phase="unknown")).encode()]:
        res=run(bad)
        assert res.returncode==2 and not res.stdout and b'sample_field' not in res.stderr
for func in [randomized_cases,stable_equal_ts,render_formats,valid_nonunicode_path,dangerous_ambiguous_output,duplicate_format,byte_budget,invalid_schema]:
    check(func.__name__,func)
print(f"{sum(results.values())}/{len(results)} checks passed")
sys.exit(0 if all(results.values()) else 1)
