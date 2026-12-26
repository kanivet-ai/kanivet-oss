"""Run the signed CPU client against the disposable control plane under sustained input."""
import json,re,subprocess as sp,time
from process_stats import snapshot

sent=0
subscriptions=0
def send(w):
    global sent,subscriptions
    subscriptions+=1
    started=time.monotonic()
    for first in range(0,70000,50):
        lines=[]
        for i in range(first,first+50):
            kind='WARN slowrequest' if i%5==4 else 'INFO ok'
            lines.append(f'2026-01-01T12:{i//60000:02d}:{i//1000%60:02d}.{i%1000:03d}000000Z {kind} checkout request={i}\n')
        w.write(''.join(lines).encode())
        w.flush()
        sent+=len(lines)
        time.sleep(max(0,started+(first+50)/1000-time.monotonic()))
    # Keep the watch open until after the final capture.
    time.sleep(12)

def exercise(binary,env,home,root):
    output=root/'target/perf'
    output.mkdir(exist_ok=True,parents=True)
    steps=json.loads((root/'parity/session.json').read_text())
    steps[-1]['text']='slowrequest'
    for t,key in [(6,'only'),(8,'pin-list'),(9,'split-v'),(10,'deployments'),(18,'pause'),(26,'pause'),(40,'only'),(48,'only'),(72,'follow')]:
        steps.append(dict(t=t,type='click',key=key))
    script=output/'stream.json'
    script.write_text(json.dumps(steps))
    tree=output/'stream-tree.json'
    log=output/'stream.log'
    with log.open('w') as f:
        start=time.monotonic()
        proc=sp.Popen([binary,'--realtime','--script',script,'--at','78','--scale','1',
                         '--tree',tree,'--snap',output/'stream.png'],cwd=home,env=env,stdout=f,stderr=f)
        samples=[]
        cpu={}
        try:
            while proc.poll() is None:
                rows=snapshot(proc.pid)
                elapsed=time.monotonic()-start
                if elapsed>106:raise TimeoutError('stream load')
                if rows:
                    samples.append([round(elapsed,3),round(sum(v[0] for v in rows.values())/1024,2),len(rows),sent])
                    for pid,(_,secs) in rows.items():cpu[pid]=max(cpu.get(pid,0),secs)
                time.sleep(.25)
        finally:
            if proc.poll() is None:
                proc.terminate()
                proc.wait(timeout=10)
        assert proc.returncode==0,log.read_text()[-500:]
    layout=json.loads(tree.read_text())['elements']
    keys={e['key']:e for e in layout if e.get('key')}
    get=lambda key:keys[key]['text'].replace(',','')
    print('Stream sent',sent,'subscriptions',subscriptions,get('log-row-count'),get('log-hit-count'),flush=True)
    assert subscriptions==1 and sent==70000
    shown,retained=map(int,re.fullmatch(r'(\d+) of (\d+) lines',get('log-row-count')).groups())
    assert 45000<=retained<=50000 and shown==(retained+4)//5
    assert get('log-hit-count')==f'{shown} matches'
    assert 'log-paused' not in keys and any(k.endswith('res-shop/fixture') for k in keys)
    assert any('request=69999' in e.get('text','') for e in layout), 'Missing final log message'
    content=log.read_text()
    late,frames=map(int,re.search(r'over budget (\d+) of (\d+)',content).groups())
    p95=float(re.search(r'frame cpu mean .*?p95 ([0-9.]+)',content)[1])
    summary=dict(sent=sent,retained=retained,matched=shown,subscriptions=subscriptions,
                 latest=69999,peakMiB=max(s[1] for s in samples),cpuSeconds=round(sum(cpu.values()),3),
                 p95=p95,overBudget=late,frames=frames,elapsed=round(time.monotonic()-start,2))
    print('Packaged stream passed',summary)
    (output/'stream-results.json').write_text(json.dumps(dict(**summary,samples=samples,script=steps),indent=2)+'\n')
