"""Measure resident set and CPU of each entire offline renderer process tree on macOS."""
import json,os,subprocess as sp,statistics,time
from pathlib import Path
out=Path('target/perf')
out.mkdir(parents=True,exist_ok=True)
binary=os.environ.get('KANIVET_NATIVE_BIN','target/release/kanivet-workspace')
electron=os.environ.get('ELECTRON_BIN','../frontend/node_modules/.bin/electron')
steps=[dict(t=1.3,type='click',key='log-search'),
       *(dict(t=round(1.33+i*.1,2),type='type',text=c) for i,c in enumerate('connection')),
       dict(t=2.98,type='click',key='only')]
(out/'load.json').write_text(json.dumps(steps))

from process_stats import snapshot

def run(build,scene,index):
    stem=out/f'{build}-{scene}-{index}'
    cmd=[electron,'--force-color-profile=srgb','--num-raster-threads=1','parity/load.cjs',scene] if build=='electron' else [
         binary,'--scene','stress' if scene=='stress' else 'logs-dark','--realtime','--size','1440x900',
         '--scale','1','--script',out/'load.json','--at','4.8','--tree',stem.with_suffix('.json'),'--snap',stem.with_suffix('.png')]
    samples=[]
    cpu={}
    start=time.monotonic()
    with stem.with_suffix('.log').open('w') as log:
        proc=sp.Popen(cmd,stdout=log,stderr=sp.STDOUT,env={**os.environ,'RUNE_CPU_FIRST':'only','KANIVET_WORKSPACE_DEMO':'1'})
        try:
            while proc.poll() is None:
                rows=snapshot(proc.pid)
                elapsed=time.monotonic()-start
                if elapsed>25: raise TimeoutError(stem)
                if rows:
                    samples.append([round(elapsed,3),round(sum(v[0] for v in rows.values())/1024,2),len(rows)])
                    for pid,(_,secs) in rows.items():cpu[pid]=max(cpu.get(pid,0),secs)
                time.sleep(.12)
        finally:
            if proc.poll() is None:proc.terminate();proc.wait()
    log=stem.with_suffix('.log').read_text()
    if proc.returncode:raise RuntimeError(log[-800:])
    if build=='electron':
        labels=json.loads(next(l[8:] for l in log.splitlines() if l.startswith('MEASURE ')))['filtered']
    else:
        labels=[e.get('text','') for e in json.loads(stem.with_suffix('.json').read_text())['elements'] if e.get('key') in ('log-row-count','log-hit-count') or e.get('text','').endswith(' items')]
    expected=['10000 items','12500 of 50000 lines','12500 matches'] if scene=='stress' else ['13 items','2 of 8 lines','2 matches']
    assert [s.replace(',','') for s in labels]==expected, (build,scene,labels)
    summary=dict(build=build,scene=scene,run=index,labels=labels,peakMiB=max(s[1] for s in samples),
        medianMiB=statistics.median(s[1] for s in samples if 2.0<=s[0]<=4.4),
        cpuSeconds=round(sum(cpu.values()),3),elapsed=round(time.monotonic()-start,3))
    print(summary,flush=True)
    return dict(**summary,samples=samples)

records=[]
for n in range(int(os.environ.get("REPEATS","5"))):
    for scene in ['small','stress']:
        for build in (['native','electron'] if n%2==0 else ['electron','native']):
            records.append(run(build,scene,n))
            (out/'processes.json').write_text(json.dumps(records,indent=2)+'\n')
