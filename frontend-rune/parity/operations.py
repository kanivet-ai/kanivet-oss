"""Replay offline native panels with no backend. Save the tree and frame for review."""
from pathlib import Path
import json
import os
import subprocess

out=Path('target/operations')
out.mkdir(exist_ok=True)
binary=os.environ.get('KANIVET_NATIVE_BIN','target/Kanivet Workspace.app/Contents/MacOS/kanivet-workspace')
paired=json.loads(Path('parity/paired.json').read_text())
cases={name:([step[0] for step in v['steps']],v['required']) for name,v in paired.items()}
cases.update({
    'gitops':(['GitOps'],'gitops-search'),
    'gitops-detail':(['GitOps','gitops-open-Kustomization/shop/checkout'],'gitops-back'),
    'gitops-review':(['GitOps','gitops-open-Kustomization/shop/checkout','gitops-reconcile-Kustomization/shop/checkout'],'gitops-cancel'),
    'cnpg':(['PostgreSQL clusters'],'pg-open-shop/orders'),
    'cnpg-detail':(['PostgreSQL clusters','pg-open-shop/orders'],'pg-back'),
    'cnpg-review':(['PostgreSQL clusters','pg-backup-shop/orders'],'pg-cancel'),
    'inspect-namespace':(['inspect-namespace'],'inspect-back'),
    'inspect-node':(['inspect-node'],'reload-link'),
    'image':(['metadata','inspect-group-metrics','inspect-image-proxy'],'image-overview'),
    'image-layers':(['metadata','inspect-group-metrics','inspect-image-proxy','image-layers'],'image-layer-0'),
    'image-preview':(['metadata','inspect-group-metrics','inspect-image-proxy','image-layers','image-layer-0','image-entry-0'],'copy-image-file'),
    'access':(['Access'],'report-risks'),
    'finops':(['FinOps'],'report-nodes'),
    'rightsizing':(['Rightsizing'],'sizing-balanced'),
    'cluster-settings':(['Cluster settings'],'save-settings'),
    'spaces':(['spaces'],'new-space'),
    'appearance':(['toggle-controls','appearance'],'system'),
    'metrics':(['more','metrics'],'memory'),
    'forward':(['more','open-forward'],'start-forward'),
    'overview':(['overview'],'panel-refresh'),
    'catalog':(['Custom Resources'],'api-core/v1-pods'),
    'objects':(['Custom Resources','api-core/v1-pods'],'object-0'),
    'events':(['Events'],'panel-filter'),
    'certificates':(['Certificates','report-row-0'],'panel-filter'),
    'argo':(['Apps Overview'],'argo-search'),
    'argo-detail':(['Apps Overview','argo-open-argocd/checkout'],'argo-tab-Resources'),
    'helm-editor':(['Helm Releases','report-row-0','helm-edit'],'helm-preview'),
    'helm-list':(['Helm Releases'],'report-row-0'),
    'helm':(['Helm Releases','report-row-0'],'report-values'),
    'issues':(['issues','report-row-0'],'panel-filter'),
})
for compact,size in [(False,'1440x900'),(True,'900x560')]:
    for name,(keys,required) in cases.items():
        key=name+('-compact' if compact else '')
        script=out/(key+'-script.json')
        actions=[]
        t=.25
        if name.startswith(('argo','helm','cnpg','gitops')) or name in ['events','certificates','catalog','objects','access','finops','rightsizing','cluster-settings']:
            actions=[dict(t=.1,type='click',key='tree-search'),dict(t=.25,type='type',text=keys[0][:5])]
            t=1.35
        actions.extend(dict(t=t+i*.25,type='click',key=k) for i,k in enumerate(keys))
        if compact and name.startswith('image'):
            for action in actions[2:]:
                action['t']+=.3
            actions.insert(2,dict(t=.7,type='wheel',x=685,y=455,dy=-160))
        script.write_text(json.dumps(actions))
        tree=out/(key+'.json')
        picker=paired.get(name,{}).get('scene')=='picker'
        sidebar=paired.get(name,{}).get('scene')=='pods'
        scene=('picker' if picker else 'pods' if sidebar else 'detail') + ('-light' if compact else '-dark')
        process=subprocess.run([binary,'--scene',scene,
            '--size',size,'--scale','2','--script',script,'--at','2.45',
            '--tree',tree,'--snap',out/(key+'.png')],env={**os.environ,'RUNE_CPU_FIRST':'only','KANIVET_WORKSPACE_DEMO':'1'},capture_output=True)
        if process.returncode:
            print(process.stderr.decode()[-530:])
            process.check_returncode()
        items={e['key']:e for e in json.loads(tree.read_text())['elements'] if e.get('key')}
        if name=='topology':
            assert {k for k in items if k.startswith('node-')}=={'node-0','node-1','node-2'}, key
        if name=='add-sso':
            url, region, login = [items[item]['rect'] for item in ('portal-url','portal-region','login-portal')]
            assert url[1] < region[1] < login[1] and url[2]==region[2]==login[2], (key,url,region,login)
        if name in ('aws-folded','aws-collapse-selected'):
            assert 'source-aws-demo-east' not in items
            assert items['discover']['fill'].endswith('ff')==(name=='aws-collapse-selected')
        elif required.startswith('source-'):
            selected=name in ('aws-selected','aws-all','gcp','azure')
            assert items['discover']['fill'].endswith('ff')==selected, (key, 'discover state')
            assert items[required]['fill'].endswith('1f' if compact else '2e')==selected, (key, 'source selection')
        if name.startswith(('image','inspect-')):
            assert required in items, (key, required, list(items)[-14:])
            assert 'close-detail' in items and 'sidebar-count-pods' in items, key
            if name.startswith('inspect-'):
                assert 'inspect-namespace' not in items and 'inspect-node' not in items, key
            else:
                assert 'image-platform' in items and 'image-files' in items, key
            print('Passed',key,size,required)
            continue
        if name in ('metadata-closed','labels-open','metrics-closed','permissions-open','containers-closed','containers-open'):
            assert required in items and 'inspector' in items, (key, required)
            assert ('inspect-namespace' in items)==(name in ('labels-open','metrics-closed')), key
            assert ('labels-0' in items)==(name=='labels-open'), key
            assert ('retry-metrics' in items)==(name in ('labels-open','metadata-closed')), key
            assert ('service-account-link' in items)==(name=='permissions-open'), key
            assert ('container-api' in items)==(name!='containers-closed'), key
            print('Passed',key,size,required)
            continue
        if sidebar:
            assert required in items
            assert ('sidebar-count-pods' in items)==(name not in ('folded','resources-closed','insights-closed'))
            if name in ('resources-closed','insights-closed'):
                assert 'workloads' not in items
                assert ('Changes' in items)==(name=='resources-closed')
            print('Passed',key,size,required)
            continue
        close='cancel' if picker else 'panel-close'
        assert required in items and close in items,(key,required,list(items)[-16:])
        x,y,w,h=items['picker' if picker else 'workspace-panel']['rect']
        for control in [required,close]:
            a,b,c,d=items[control]['rect']
            assert a>=x and b>=y and a+c<=x+w+.01 and b+d<=y+h+.01,(name,control,'clipped',a,b,c,d)
        print('Passed',key,size,required)
