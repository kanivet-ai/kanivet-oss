"""Local integration runner. All resources and credentials are temporary.
Run from frontend-rune. Requires the Darwin envtest binaries in target/controller-tools/envtest."""
from contextlib import ExitStack
from pathlib import Path
import json, os, subprocess as sp, socket, time, sys, tempfile, ssl, threading, http.server

root=Path(__file__).resolve().parents[1]
tools=root/'target/controller-tools/envtest'
if '--stream-load' in sys.argv:
    sys.path.insert(0,str(root/'parity'))
    import stream_load
def port():
    with socket.socket() as s:
        s.bind(('127.0.0.1',0))
        return s.getsockname()[1]

def run(*args, data=None, check=True):
    return sp.run(args, cwd=home, env=env, input=data, text=True, stdout=sp.PIPE, stderr=sp.PIPE, timeout=20, check=check)

def server(*args):
    log=stack.enter_context((root/'target'/(Path(args[0]).name+'.log')).open('w'))
    p=sp.Popen(args, cwd=home, env=env, stdout=log, stderr=log)
    def finish():
        p.terminate()
        try: p.wait(5)
        except sp.TimeoutExpired: p.kill();p.wait()
    stack.callback(finish)
    return p

def kube(*args,obj=None,check=True):
    p=run(tools/'kubectl','--kubeconfig',str(config),'--request-timeout=5s',*args,
          data=json.dumps(obj) if obj else None,check=False)
    if check and p.returncode: raise RuntimeError(p.stderr)
    return p

# The API server and etcd are real. No container runtime runs. Provide only
# kubelet's containerLogs endpoint on loopback, with deterministic log data.
class LogHandler(http.server.BaseHTTPRequestHandler):
    def log_message(self,*a): pass
    def do_GET(self):
        if not self.path.startswith(('/containerLogs/shop/checkout-api/', '/containerLogs/shop/new-canary/')):
            self.send_error(404); return
        service='canary' if '/new-canary/' in self.path else 'checkout'
        self.send_response(200)
        self.send_header('Content-Type','text/plain')
        self.end_headers()
        try:
            if '--stream-load' in sys.argv and 'follow=true' in self.path:
                stream_load.send(self.wfile)
                return
            for i in range(500 if 'follow=true' in self.path else 3):
                # A synthetic marker exercises the native review boundary on a real stream.
                marker=' token=synthetic-fixture-only' if 'kanivet_workspace' in Path(sys.argv[1]).name else ''
                self.wfile.write(f'2026-01-01T12:00:{i%60:02}.123456789Z INFO {service} request {i}{marker}\n'.encode())
                self.wfile.flush()
                time.sleep(.07)
        except OSError: pass

with ExitStack() as stack:
    home=Path(stack.enter_context(tempfile.TemporaryDirectory(prefix='kanivet-it-',dir=root/'target')))
    (home/'.kube').mkdir()
    config=home/'.kube/config'
    env={'PATH':os.environ['PATH'],'HOME':str(home),'KUBECONFIG':str(config),'NO_PROXY':'127.0.0.1,localhost','LANG':'en_US.UTF-8'}
    ep,peer,ap=port(),port(),port()
    etcd=f'http://127.0.0.1:{ep}'
    server(tools/'etcd','--data-dir=etcd-data','--listen-client-urls='+etcd,'--advertise-client-urls='+etcd,
           f'--listen-peer-urls=http://127.0.0.1:{peer}', '--log-level=error')
    run('openssl','req','-x509','-newkey','rsa:2048','-nodes','-days','1','-subj','/CN=test-ca','-keyout','ca.key','-out','ca.pem')
    for name,cn in [('client','/CN=local-test/O=system:masters'),('server','/CN=localhost')]:
        run('openssl','req','-new','-newkey','rsa:2048','-nodes','-subj',cn,'-keyout',name+'.key','-out',name+'.csr')
        (home/'ext').write_text('subjectAltName=IP:127.0.0.1,DNS:localhost\n')
        run('openssl','x509','-req','-in',name+'.csr','-CA','ca.pem','-CAkey','ca.key','-CAcreateserial','-days','1','-extfile','ext','-out',name+'.pem')
    logs=http.server.ThreadingHTTPServer(('127.0.0.1',0),LogHandler)
    tls=ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
    tls.load_cert_chain(home/'server.pem',home/'server.key')
    logs.socket=tls.wrap_socket(logs.socket,server_side=True)
    threading.Thread(target=logs.serve_forever,daemon=True).start()
    stack.callback(logs.server_close)
    stack.callback(logs.shutdown)
    api=server(tools/'kube-apiserver','--etcd-servers='+etcd,'--advertise-address=127.0.0.1',
        '--bind-address=127.0.0.1',f'--secure-port={ap}','--service-cluster-ip-range=10.42.0.0/16',
        '--authorization-mode=Node,RBAC','--service-account-issuer=https://localhost',
        '--service-account-signing-key-file=server.key','--service-account-key-file=server.pem',
        '--tls-cert-file=server.pem','--tls-private-key-file=server.key','--client-ca-file=ca.pem',
        '--kubelet-certificate-authority=ca.pem','--kubelet-preferred-address-types=Hostname,InternalIP',
        '--disable-admission-plugins=ServiceAccount','--anonymous-auth=false')
    config.write_text('''apiVersion: v1
kind: Config
clusters:
- name: local
  cluster:
    server: https://127.0.0.1:%s
    certificate-authority: ../ca.pem
users:
- name: local
  user:
    client-certificate: ../client.pem
    client-key: ../client.key
contexts:
- name: kanivet-test
  context: {cluster: local, user: local}
current-context: kanivet-test
'''%ap)
    for i in range(80):
        if api.poll() is not None: raise RuntimeError('See target/kube-apiserver.log')
        if kube('get','--raw=/readyz',check=False).returncode==0: break
        time.sleep(.25)
    else: raise RuntimeError('Control plane did not become ready')
    kube('create','namespace','shop')
    kube('create','-f','-',obj=dict(apiVersion='v1',kind='Node',metadata={'name':'local-node'}))
    kube('patch','node','local-node','--subresource=status','--type=merge','-p',json.dumps({'status':{
        'addresses':[{'type':'Hostname','address':'localhost'},{'type':'InternalIP','address':'127.0.0.1'}],
        'daemonEndpoints':{'kubeletEndpoint':{'Port':logs.server_port}}}}))
    def create_pod(name):
        p=json.loads(kube('create','-f','-','-o','json',obj=dict(apiVersion='v1',kind='Pod',metadata={'namespace':'shop','name':name},
              spec={'nodeName':'local-node','containers':[{'name':'api','image':'example.invalid/checkout:v2'}]})).stdout)
        return p['metadata']['uid']
    for kind in ('Deployment','StatefulSet','DaemonSet','ReplicaSet'):
        labels={'app':kind.lower()}
        spec=dict(selector={'matchLabels':labels},template={'metadata':{'labels':labels},
            'spec':{'containers':[{'name':'app','image':'example.invalid/fixture:1'}]}})
        if kind=='StatefulSet': spec['serviceName']='checkout'
        kube('create','-f','-',obj=dict(apiVersion='apps/v1',kind=kind,
            metadata={'namespace':'shop','name':'fixture'},spec=spec))
        status={'numberReady':1,'desiredNumberScheduled':1} if kind=='DaemonSet' else {'readyReplicas':1,'replicas':1}
        kube('patch',kind.lower(),'fixture','-n','shop','--subresource=status','--type=merge','-p',json.dumps({'status':status}))
    kube('create','-f','-',obj=dict(apiVersion='v1',kind='Service',metadata={'namespace':'shop','name':'fixture'},
        spec={'ports':[{'port':80}]}))
    metadata={'namespace':'shop','name':'fixture'}
    job={'template':{'spec':{'restartPolicy':'Never','containers':[{'name':'app','image':'example.invalid/fixture:1'}]}}}
    backend={'service':{'name':'fixture','port':{'number':80}}}
    for api,kind,spec in [
        ('batch/v1','Job',job),
        ('batch/v1','CronJob',{'schedule':'*/5 * * * *','suspend':True,'jobTemplate':{'spec':job}}),
        ('v1','PersistentVolumeClaim',{'accessModes':['ReadWriteOnce'],'storageClassName':'standard',
                                       'resources':{'requests':{'storage':'8Gi'}}}),
        ('networking.k8s.io/v1','Ingress',{'ingressClassName':'nginx','rules':[
            {'host':'shop.example.invalid','http':{'paths':[{'path':'/','pathType':'Prefix','backend':backend}]}}]}),
    ]:
        kube('create','-f','-',obj=dict(apiVersion=api,kind=kind,metadata=metadata,spec=spec))
    kube('create','-f','-',obj=dict(apiVersion='v1',kind='ConfigMap',metadata=metadata,data={'app.conf':'demo-value'}))
    uid=create_pod('checkout-api')
    kube('patch','pod','checkout-api','-n','shop','--subresource=status','--type=merge','-p',json.dumps({'status':{'phase':'Running',
        'podIP':'10.0.0.22','containerStatuses':[{'name':'api','ready':True,'restartCount':2,'image':'example.invalid/checkout:v2',
        'imageID':'docker://fake','state':{'running':{}}}]}}))
    kube('create','-f','-',obj=dict(apiVersion='v1',kind='Event',metadata={'namespace':'shop','name':'checkout-started'},
        involvedObject=dict(apiVersion='v1',kind='Pod',name='checkout-api',namespace='shop',uid=uid),
        type='Normal',reason='Started',message='Started container api',source={'component':'kubelet'},count=1,
        firstTimestamp='2026-01-01T12:00:00Z',lastTimestamp='2026-01-01T12:00:00Z'))
    if 'kanivet_workspace' in Path(sys.argv[1]).name:
        import base64,gzip
        # A public, locally generated certificate. No private key goes into the cluster.
        kube('create','-f','-',obj=dict(apiVersion='v1',kind='Secret',type='kubernetes.io/tls',
            metadata={'name':'test-certificate','namespace':'shop'},
            stringData={'tls.crt':(home/'server.pem').read_text(),'tls.key':'fixture-only'}))
        # A self-contained v3 chart. Its only managed resource needs no controller.
        template = """apiVersion: v1
kind: ConfigMap
metadata:
  name: demo
  namespace: shop
  labels:
    app.kubernetes.io/managed-by: Helm
  annotations:
    meta.helm.sh/release-name: demo
    meta.helm.sh/release-namespace: shop
data:
  replicas: "{{ .Values.replicas }}"
"""
        kube('create','-f','-',obj=dict(apiVersion='v1',kind='ConfigMap',
            metadata={'name':'demo','namespace':'shop','labels':{'app.kubernetes.io/managed-by':'Helm'},
                      'annotations':{'meta.helm.sh/release-name':'demo','meta.helm.sh/release-namespace':'shop'}},
            data={'replicas':'2'}))
        for revision in (1,2):
            status='deployed' if revision==2 else 'superseded'
            now=time.strftime('%Y-%m-%dT%H:%M:%SZ',time.gmtime())
            release=dict(name='demo',namespace='shop',version=revision,
                chart={'metadata':{'name':'shop-chart','version':'1.0.0','appVersion':'1.0','apiVersion':'v2'},
                       'values':{'replicas':1,'defaultColor':'blue'},
                       'templates':[{'name':'templates/demo.yaml','data':base64.b64encode(template.encode()).decode()}]},
                info={'status':status,'first_deployed':now,'last_deployed':now,'description':'Test release'},
                config={'replicas':revision},manifest=template.replace('{{ .Values.replicas }}',str(revision)))
            encoded=base64.b64encode(gzip.compress(json.dumps(release).encode())).decode()
            kube('create','-f','-',obj=dict(apiVersion='v1',kind='Secret',type='helm.sh/release.v1',
                 metadata={'name':f'sh.helm.release.v1.demo.v{revision}','namespace':'shop',
                 'labels':{'owner':'helm','name':'demo','version':str(revision),'status':status}},
                 stringData={'release':encoded}))
        kube('create','-f','-',obj=dict(apiVersion='apiextensions.k8s.io/v1',kind='CustomResourceDefinition',
            metadata={'name':'policies.preview.example.org'},spec={
            'group':'preview.example.org','names':{'kind':'PreviewPolicy','plural':'policies','singular':'policy'},
            'scope':'Namespaced','versions':[{'name':'v1alpha1','served':True,'storage':True,
            'schema':{'openAPIV3Schema':{'type':'object'}}}]}))
        kube('wait','--for=condition=Established','crd/policies.preview.example.org','--timeout=12s')
        kube('create','-f','-',obj=dict(apiVersion='preview.example.org/v1alpha1',kind='PreviewPolicy',
             metadata={'name':'preview-rule','namespace':'shop'}))
        # Application status fixtures only. No Argo controller, credentials or repository.
        kube('create','-f','-',obj=dict(apiVersion='apiextensions.k8s.io/v1',kind='CustomResourceDefinition',
            metadata={'name':'applications.argoproj.io'},spec={
            'group':'argoproj.io','names':{'kind':'Application','plural':'applications','singular':'application'},
            'scope':'Namespaced','versions':[{'name':'v1alpha1','served':True,'storage':True,
            'schema':{'openAPIV3Schema':{'type':'object','x-kubernetes-preserve-unknown-fields':True}}}]}))
        kube('wait','--for=condition=Established','crd/applications.argoproj.io','--timeout=12s')
        for app,health,sync in [('store-app','Degraded','OutOfSync'),('metrics-app','Healthy','Synced')]:
            kube('create','-f','-',obj=dict(apiVersion='argoproj.io/v1alpha1',kind='Application',
                metadata={'name':app,'namespace':'shop'},
                spec={'project':app,'source':{'repoURL':f'https://example.invalid/{app}.git','path':'deploy','targetRevision':'main'},
                      'destination':{'namespace':'shop','name':'in-cluster'}},
                status={'sync':{'status':sync,'revision':'abcd1234'},'health':{'status':health},
                        'resources':[{'kind':'ConfigMap','name':'fixture','namespace':'shop','status':sync,'health':{'status':health}}],
                        'history':[{'id':1,'revision':'old'},{'id':2,'revision':'abcd1234'}]}))
        # Flux status fixtures only. No Git host, source controller or reconciler.
        for flux_group,flux_kind,plural in [('source','GitRepository','gitrepositories'),
                                            ('kustomize','Kustomization','kustomizations')]:
            group=flux_group+'.toolkit.fluxcd.io'
            crd=plural+'.'+group
            kube('create','-f','-',obj=dict(apiVersion='apiextensions.k8s.io/v1',kind='CustomResourceDefinition',
                metadata={'name':crd},spec={
                'group':group,'scope':'Namespaced',
                'names':{'kind':flux_kind,'plural':plural,'singular':flux_kind.lower()},
                'versions':[{'name':'v1','served':True,'storage':True,
                'schema':{'openAPIV3Schema':{'type':'object','x-kubernetes-preserve-unknown-fields':True}}}]}))
            kube('wait','--for=condition=Established','crd/'+crd,'--timeout=12s')
        kube('create','-f','-',obj=dict(apiVersion='source.toolkit.fluxcd.io/v1',kind='GitRepository',
            metadata={'name':'repo','namespace':'shop'},spec={'url':'https://example.invalid/fixture.git'},
            status={'conditions':[{'type':'Ready','status':'True','reason':'Succeeded'}]}))
        kube('create','-f','-',obj=dict(apiVersion='kustomize.toolkit.fluxcd.io/v1',kind='Kustomization',
            metadata={'name':'checkout','namespace':'shop'},
            spec={'sourceRef':{'name':'repo','kind':'GitRepository','namespace':'shop'},'path':'./shop'},
            status={'conditions':[{'type':'Ready','status':'False','reason':'ReconciliationFailed'}],
                    'inventory':{'entries':[{'id':'shop_fixture__ConfigMap','v':'v1'}]}}))
        # Isolated PostgreSQL resources. No operator, storage driver or backup provider runs.
        pg_api='postgresql.cnpg.io/v1'
        for pg_kind,plural in [('Cluster','clusters'),('Backup','backups'),
                               ('ScheduledBackup','scheduledbackups'),('Pooler','poolers')]:
            crd=plural+'.postgresql.cnpg.io'
            kube('create','-f','-',obj=dict(apiVersion='apiextensions.k8s.io/v1',kind='CustomResourceDefinition',
                metadata={'name':crd},spec={
                'group':'postgresql.cnpg.io','scope':'Namespaced',
                'names':{'kind':pg_kind,'plural':plural,'singular':pg_kind.lower()},
                'versions':[{'name':'v1','served':True,'storage':True,
                'schema':{'openAPIV3Schema':{'type':'object','x-kubernetes-preserve-unknown-fields':True}}}]}))
        kube('wait','--for=condition=Established','crd/clusters.postgresql.cnpg.io',
             'crd/backups.postgresql.cnpg.io','crd/scheduledbackups.postgresql.cnpg.io',
             'crd/poolers.postgresql.cnpg.io','--timeout=12s')
        for pg_name,n in [('orders',2),('ledger',1)]:
            spec={'instances':2,'storage':{'size':'10Gi'}}
            if pg_name=='orders':
                spec['backup']={'volumeSnapshot':{}}
            kube('create','-f','-',obj=dict(apiVersion=pg_api,kind='Cluster',
                metadata={'namespace':'shop','name':pg_name},spec=spec,
                status={'readyInstances':n,'currentPrimary':pg_name+'-1','timelineID':3,
                        'phase':'Cluster in healthy state','instanceNames':[pg_name+'-1',pg_name+'-2']}))
        for pg_kind,pg_name,pg_spec in [
                ('ScheduledBackup','nightly',{'schedule':'0 0 2 * * *'}),
                ('Pooler','orders-pool',{'instances':2,'type':'rw','pgbouncer':{'poolMode':'transaction'}})]:
            kube('create','-f','-',obj=dict(apiVersion=pg_api,kind=pg_kind,metadata={'name':pg_name,'namespace':'shop'},
                spec={'cluster':{'name':'orders'},**pg_spec}))
        echo=server(root/'target/workspace/fixture-kubelet')
        for _ in range(60):
            if (home/'kubelet-port').exists():break
            if echo.poll() is not None:raise RuntimeError('Test kubelet stopped')
            time.sleep(.05)
        echoport=int((home/'kubelet-port').read_text())
        kube('create','namespace','ports')
        kube('create','-f','-',obj=dict(apiVersion='v1',kind='Node',metadata={'name':'echo-node'}))
        kube('patch','node','echo-node','--subresource=status','--type=merge','-p',json.dumps({'status':{
            'addresses':[{'type':'Hostname','address':'localhost'},{'type':'InternalIP','address':'127.0.0.1'}],
            'daemonEndpoints':{'kubeletEndpoint':{'Port':echoport}}}}))
        kube('create','-f','-',obj=dict(apiVersion='v1',kind='Pod',metadata={'name':'echo','namespace':'ports','labels':{'app':'echo'}},
            spec={'nodeName':'echo-node','containers':[{'name':'app','image':'example.invalid/fixture:1','ports':[{'containerPort':8080,'name':'web'}]}]}))
        kube('patch','pod','echo','-n','ports','--subresource=status','--type=merge','-p',json.dumps({'status':{
            'phase':'Running','conditions':[{'type':'Ready','status':'True'}]}}))
        kube('create','-f','-',obj=dict(apiVersion='v1',kind='Service',metadata={'namespace':'ports','name':'echo'},
            spec={'selector':{'app':'echo'},'ports':[{'port':80,'targetPort':'web'}]}))
    print('Isolated control plane ready.',flush=True)
    if '--app' in sys.argv:
        binary=Path(sys.argv[sys.argv.index('--app')+1]).resolve()
        workspace=binary.name=='kanivet-workspace'
        if workspace:
            # Distinct context names share this throwaway API only.
            kube('config','set-context','kanivet-secondary','--cluster=local','--user=local')
        script=root/('parity' if workspace else 'tests')/'session.json'
        target=root/'target'/('parity' if workspace else '')
        target.mkdir(exist_ok=True)
        env.pop('KANIVET_WORKSPACE_DEMO',None)
        env['RUNE_CPU_FIRST']='only'
        if '--stream-load' in sys.argv:
            assert workspace
            stream_load.exercise(binary,env,home,root)
            raise SystemExit(0)
        sp.run([binary, '--realtime','--script',script,'--at','5.6',
            '--scale','1','--tree',target/'session.json','--snap',target/'session.png'],
            cwd=home,env=env,check=True,timeout=25)
        tree=json.loads((target/'session.json').read_text())
        texts={e.get('text','') for e in tree['elements']}
        suffix = ' matches' if workspace else ' hits'
        assert 'Live' in texts and any(t.endswith(suffix) and not t.startswith('0 ') for t in texts), sorted(texts)[:50]
        print('Packaged CPU session passed')
        if workspace:
            saved=home/'.kanivet-workspace-actions/layout-v1.json'
            snap=json.loads(saved.read_text())['session']
            assert snap['active']=='kanivet-test' and snap['tabs'][0]['streams'][0]['uid']==uid
            assert 'CHECKOUT' not in saved.read_text() and 'connection timeout' not in saved.read_text()
            # A second OS process in the very same isolated HOME, without clicks.
            sp.run([binary,'--realtime','--at','3.5','--scale','1','--tree',target/'reopened.json',
                    '--snap',target/'reopened.png'],cwd=home,env=env,check=True,timeout=20)
            reopened=json.loads((target/'reopened.json').read_text())['elements']
            keys={e['key']:e for e in reopened if e.get('key')}
            assert 'picker' not in keys and 'dock' in keys and 'inspector' in keys
            assert keys['log-search'].get('text','')=='' and keys['tab-0']['label']=='kanivet-test'
            assert 'Live' in [e.get('text') for e in reopened] and any('checkout' in e.get('text','').lower() and 'log-' in e['path'] for e in reopened)
            print('Automatic workspace and stream restore passed in a fresh packaged process')
            # Retain this session and build an independent workspace in a second context.
            steps=[
                (1.7,'click','pin-list'),(1.95,'click','resource-search'),(2.2,'type','checkout'),
                (2.7,'click','split-v'),(3.0,'click','deployments'),
                (4.1,'click','new-tab'),(4.5,'click','choice-kanivet-secondary'),
                (5.7,'click','resource-search'),(5.9,'type','second-filter'),(6.6,'click','tab-0')]
            script=target/'multi.json'
            script.write_text(json.dumps([{'t':t,'type':kind,('key' if kind=='click' else 'text'):text}
                                           for t,kind,text in steps]))
            def launch(name,duration,script=None):
                path=target/(name+'.json')
                cmd=[binary,'--realtime','--at',str(duration),'--scale','1','--tree',path,'--snap',path.with_suffix('.png')]
                if script:cmd.extend(['--script',script])
                sp.run(cmd,cwd=home,env=env,check=True,timeout=30)
                return {e['key']:e for e in json.loads(path.read_text())['elements'] if e.get('key')}
            launch('parked',8.4,script)
            def validate_multi():
                snap=json.loads(saved.read_text())['session']
                assert snap['active']=='kanivet-test' and [t['cluster'] for t in snap['tabs']]==['kanivet-test','kanivet-secondary'],snap
                west,east=snap['tabs']
                assert west['streams'][0]['uid']==uid and len(west['leaves'])==2,west
                tabs={t['kind']:t for l in west['leaves'] for t in l['tabs']}
                assert set(tabs)=={'pods','deployments'} and tabs['pods']['pinned'],tabs
                assert tabs['pods']['query']=='checkout' and tabs['pods']['selected'][1]==uid,tabs
                assert east['leaves'][0]['tabs'][0]['query']=='second-filter',east
            validate_multi()
            multi=launch('restored-panes',3.5)
            assert multi['tab-1']['label']=='kanivet-secondary' and 'dock' in multi
            assert 'res-shop/checkout-api' in multi and any(k.endswith('res-shop/fixture') for k in multi)
            assert any(k.startswith('divider-') for k in multi)
            validate_multi()
            print('Two contexts, pinned pod, split Deployment watch, distinct filters and log stream survived a new packaged process')
    elif '--probe' in sys.argv:
        proc=sp.Popen([tools/'kubectl','logs','-n','shop','checkout-api','-f'],env=env,cwd=home,stdout=sp.PIPE,stderr=sp.STDOUT)
        try: print('First log:',proc.stdout.readline().decode().strip())
        finally: proc.terminate();proc.wait()
    else:
        def change():
            # A change after the first snapshot exercises the watch stream.
            while not (home/'watching').exists(): time.sleep(.1)
            create_pod('new-canary')
            if 'kanivet_workspace' in Path(sys.argv[1]).name:
                # Provide the metrics.k8s.io read API only after proving the empty-provider state.
                while not (home/'enable-metrics').exists():time.sleep(.025)
                for plural,kind,scope in [('nodes','NodeMetrics','Cluster'),('pods','PodMetrics','Namespaced')]:
                    name=plural+'.metrics.k8s.io'
                    kube('create','-f','-',obj=dict(apiVersion='apiextensions.k8s.io/v1',kind='CustomResourceDefinition',
                         metadata={'name':name,'annotations':{'api-approved.kubernetes.io':'unapproved, temporary local fixture'}},
                         spec={'group':'metrics.k8s.io','names':{'kind':kind,'plural':plural,'singular':kind.lower()},
                               'scope':scope,'versions':[{'name':'v1beta1','served':True,'storage':True,
                               'schema':{'openAPIV3Schema':{'type':'object','x-kubernetes-preserve-unknown-fields':True}}}]}))
                    kube('wait','--for=condition=Established','crd/'+name,'--timeout=12s')
                kube('create','-f','-',obj=dict(apiVersion='metrics.k8s.io/v1beta1',kind='PodMetrics',
                     metadata={'name':'checkout-api','namespace':'shop'},timestamp=time.strftime('%Y-%m-%dT%H:%M:%SZ',time.gmtime()),
                     containers=[{'name':'api','usage':{'cpu':'123m','memory':'64Mi'}}]))
                (home/'metrics-ready').touch()
                while not (home/'replace-selected').exists(): time.sleep(.1)
                kube('delete','pod','checkout-api','-n','shop','--grace-period=0','--force')
                create_pod('checkout-api')
                while not (home/'change-cm').exists(): time.sleep(.025)
                kube('patch','configmap','fixture','-n','shop','--type=merge','-p',json.dumps({'data':{'app.conf':'concurrent-write'}}))
                (home/'changed-cm').touch()
                while not (home/'change-bulk').exists(): time.sleep(.025)
                kube('patch','configmap','fixture','-n','shop','--type=merge','-p',json.dumps({'data':{'updated':'yes'}}))
                (home/'changed-bulk').touch()
                while not (home/'verify-bulk').exists(): time.sleep(.025)
                for name in ('from-rune','fixture'):
                    data=kube('get','configmap',name,'-n','shop','-o','json')
                    assert 'kanivet.io/force-refreshed-at' not in json.loads(data.stdout)['metadata'].get('annotations',{})
                (home/'verified-bulk').touch()
                while not (home/'seed-bulk').exists(): time.sleep(.025)
                for name in ('bulk-one','bulk-two'):
                    kube('create','-f','-',obj=dict(apiVersion='v1',kind='ConfigMap',
                        metadata=dict(namespace='shop',name=name,finalizers=['test.invalid/fixture'])))
        threading.Thread(target=change,daemon=True).start()
        env['KANIVET_INTEGRATION']='1'
        if 'kanivet_workspace' in Path(sys.argv[1]).name:
            # The service also checks both absolute paths and version strings.
            agents=home/'fake-agents'
            agents.mkdir()
            env['PATH']=str(agents)+os.pathsep+env['PATH']
            peer=agents/'hc'
            peer.write_bytes((root/'tests'/'space_peer.py').read_bytes())
            peer.chmod(0o700)
            for name in ('codex','claude'):
                agent=agents/name
                agent.write_text("""#!/bin/sh
set -eu
[ -z "${KANIVET_SESSION_SECRET:-}" ] || exit 5
if [ "$1" = "--version" ];then echo kanivet-fixture-agent; exit 0;fi
[ "$1" = "exec" ] || exit 6
case "$*" in *wait-for-cancel*) exec sleep 15;; esac
echo '{"type":"thread.started","thread_id":"12345678-2222-4444-9999-0123456789ab"}'
echo '{"type":"item.completed","item":{"type":"agent_message","text":"Local fixture response"}}'
echo '{"type":"turn.completed","usage":{}}'
""")
                agent.chmod(0o700)
        sp.run([Path(sys.argv[1]).resolve(),'--ignored','--exact','integration::live','--nocapture'],env=env,cwd=home,timeout=140,check=True)
