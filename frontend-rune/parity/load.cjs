// The same offline React components, cluster, queries and visible log messages
// as the two Rune scenes. Stay isolated from the installed application.
const {app, BrowserWindow,nativeTheme}=require("electron");
const fs=require("node:fs"),path=require("node:path");
const out=path.resolve('target/perf');
fs.mkdirSync(out,{recursive:true});
app.setPath('userData',fs.mkdtempSync(path.join(out,'offline-')));
app.disableHardwareAcceleration();
app.commandLine.appendSwitch('force-device-scale-factor','1');
app.whenReady().then(async()=>{
 if(process.versions.electron!=='28.3.3')throw Error('Use Electron 28.3.3');
 nativeTheme.themeSource='dark';
 const w=new BrowserWindow({width:1440,height:900,show:false,frame:false,webPreferences:{
    backgroundThrottling:false,nodeIntegration:false,sandbox:true,contextIsolation:true}});
 const wc=w.webContents;
 wc.session.webRequest.onBeforeRequest((d,cb)=>cb({cancel:!d.url.startsWith('file:')&&!d.url.startsWith('blob:')&&!d.url.startsWith('data:')}));
 const stress=process.argv.includes("stress");
 await wc.loadFile(path.resolve("target/reference/build/index.html"),{query:{scene:'logs',theme:'dark',stress:stress?'1':'0'}});
 const sleep=ms=>new Promise(r=>setTimeout(r,ms));
 await sleep(1300);
 await wc.executeJavaScript("document.fonts.ready.then(()=>true)");
 const inspect=()=>wc.executeJavaScript(`[...document.querySelectorAll('.item-count,.lv-status-lines,.lv-status-matches')].map(e=>e.textContent)`);
 const start=await inspect();
 await wc.executeJavaScript("document.querySelector('.lv-search input').focus()");
 for (const c of "connection") {await wc.insertText(c);await sleep(100)}
 await sleep(650);
 const hits=await inspect();
 await wc.executeJavaScript("document.querySelector('[title=\"Show only matching lines\"]').click()");
 await sleep(1200);
 const filtered=await inspect();
 console.log("MEASURE "+JSON.stringify({start,hits,filtered}));
 await sleep(650);
 app.exit(0);
}).catch(e=>{console.error(e);app.exit(1)});
