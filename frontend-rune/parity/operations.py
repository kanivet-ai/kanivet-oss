"""Replay offline native panels with no backend. Save the tree and frame for review."""
from pathlib import Path
import json
import os
import subprocess

out=Path('target/operations')
out.mkdir(exist_ok=True)
binary=os.environ.get('KANIVET_NATIVE_BIN','target/Kanivet Workspace.app/Contents/MacOS/kanivet-workspace')
cases={
    'editor':(['edit'],'yaml-save'),
    'actions':(['more'],'metrics'),
    'metrics':(['more','metrics'],'memory'),
    'forward':(['more','open-forward'],'start-forward'),
    'chat':(['ask'],'question'),
    'overview':(['overview'],'panel-refresh'),
    'topology':(['topology'],'zoom-in'),
    'catalog':(['Custom Resources'],'api-core/v1-pods'),
    'objects':(['Custom Resources','api-core/v1-pods'],'object-0'),
    'events':(['Events'],'panel-filter'),
    'certificates':(['Certificates','report-row-0'],'panel-filter'),
    'helm':(['Helm Releases','report-row-0'],'report-values'),
    'issues':(['issues','report-row-0'],'panel-filter'),
}
for compact,size in [(False,'1440x900'),(True,'900x560')]:
    for name,(keys,required) in cases.items():
        key=name+('-compact' if compact else '')
        script=out/(key+'-script.json')
        actions=[]
        t=.25
        if name in ['events','certificates','helm','catalog','objects']:
            actions=[dict(t=.1,type='click',key='tree-search'),dict(t=.25,type='type',text=keys[0][:5])]
            t=1.35
        actions.extend(dict(t=t+i*.25,type='click',key=k) for i,k in enumerate(keys))
        script.write_text(json.dumps(actions))
        tree=out/(key+'.json')
        process=subprocess.run([binary,'--scene','detail-light' if compact else 'detail-dark',
            '--size',size,'--scale','1','--script',script,'--at','2.45',
            '--tree',tree,'--snap',out/(key+'.png')],env={**os.environ,'RUNE_CPU_FIRST':'only','KANIVET_WORKSPACE_DEMO':'1'},capture_output=True)
        if process.returncode:
            print(process.stderr.decode()[-530:])
            process.check_returncode()
        items={e['key']:e for e in json.loads(tree.read_text())['elements'] if e.get('key')}
        assert required in items and 'panel-close' in items,(key,required,list(items)[-16:])
        x,y,w,h=items['workspace-panel']['rect']
        for control in [required,'panel-close']:
            a,b,c,d=items[control]['rect']
            assert a>=x and b>=y and a+c<=x+w+.01 and b+d<=y+h+.01,(name,control,'clipped',a,b,c,d)
        print('Passed',key,size,required)
