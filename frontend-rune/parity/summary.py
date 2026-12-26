"""Combine five burst runs, retaining raw data and nearest-rank percentiles."""
import json, math, re, statistics, sys
from pathlib import Path
out=Path('target/perf')
data={}
def measures(v):
    return {'median':round(statistics.median(v),3),'p95':round(sorted(v)[math.ceil(len(v)*.95)-1],3),'n':len(v)}
for stage in ['before','after']:
    if stage=='before' and not Path('target/bench-before-1.log').exists():continue
    runs=[]
    for n in range(1,6):
        lines=Path(f'target/bench-{stage}-{n}.log').read_text().splitlines()
        assert any('1 passed; 0 failed' in l for l in lines)
        runs.append(json.loads(next(l[10:] for l in lines if l.startswith('BENCHMARK '))))
    stats={k:measures([t for run in runs for t in run[k]]) for k in runs[0]}
    assert all(v['n']==250 for v in stats.values())
    stats['total']=measures([sum(sum(v) for v in run.values()) for run in runs])
    data[stage]=dict(stats=stats,raw=runs)
    print(stage,stats)
if '--processes' in sys.argv:
    data['host']=Path('target/perf-host.txt').read_text().splitlines()
    records=json.loads((out/'processes.json').read_text())
    for r in records:
        if r['build']=='native':
            log=(out/f"native-{r['scene']}-{r['run']}.log").read_text()
            r['frameP95']=float(re.search(r'frame cpu mean .*?p95 ([0-9.]+)',log)[1])
            r['overBudget'],r['frames']=map(int,re.search(r'over budget (\d+) of (\d+)',log).groups())
    data['processes']=records
    data['medians']={}
    for scene in ['small','stress']:
        for build in ['native','electron']:
            group=[r for r in records if r['scene']==scene and r['build']==build]
            med={k:round(statistics.median(r[k] for r in group),3) for k in ['peakMiB','medianMiB','cpuSeconds','elapsed']}
            if build=='native':
                med['frameP95']=statistics.median(r['frameP95'] for r in group)
                med.update({k:sum(r[k] for r in group) for k in ['overBudget','frames']})
            data['medians'][scene+'-'+build]=med
            print(scene,build,len(group),med)
(out/'performance.json').write_text(json.dumps(data,indent=2)+chr(10))
