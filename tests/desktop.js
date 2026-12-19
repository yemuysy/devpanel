// Synthetic inventory. No network or service changes.
let projectCalls = 0;
let listingError = false, projectError = '', ubuntuReads = 0;
let delayed = true;
const cancelled = [], pending = [];
const fileChanges = [
  {code:' M', path:'.gitignore'},
  {code:'??', path:'crates/'},
  {code:'R ', from:'docs/项目说明.md', path:'docs/项目指南 2.md'},
  {code:'UU', path:'src/search.rs'},
  {code:'AM', path:'tests/query.rs'},
  {code:'C ', from:'old -> test.css', path:'new -> test.css'},
  {code:' D', path:'archive/retired.md'},
  {code:' T', path:'readme'},
  {code:'??', path:'<img src=x>   a\nb\tc'},
  {code:' M', path:'very-long-path/'+'x'.repeat(280)+'.md'},
  ...['AA','DD','AU','UD','UA','DU'].map((code,i)=>({code,path:'merge/sample-'+i+'.txt'})),
];
const projectsFixture = [
  {id:0,name:'atlas',path:'D:/Code/atlas',wsl:false,branch:'main',stack:'Rust · Tauri',count:0,changes:[],log:['a84b82b  Add project switcher']},
  {id:1,name:'northwind',path:'/home/atlas/code/northwind',wsl:true,branch:'feature/search',stack:'Rust',count:fileChanges.length,changes:fileChanges,log:['4d9f6c0  Index project files','014cf82  Add search tests'],slug:'sample/northwind'},
];
const entries=()=>projectsFixture.map(({id,path,wsl,name})=>({id,path,wsl,name}));
window.__TAURI__={core:{invoke:async(cmd,args)=>{
if(cmd==='release_info'){if(args.check)throw 'network';return {windows:true,version:'0.3.6'};}
if(cmd==='cancel_read'){cancelled.push(args.name);return;}
if(cmd==='project_action'){
  if(args.op==='summary'||args.op==='detail'){
    const {log,changes,...row}=projectsFixture[args.data.id];
    if (row.wsl && projectError) return {...row, error:projectError};
    if(delayed) {
      await new Promise(resolve=>pending.push(resolve));
      row.branch='stale';
    }
    return args.op==='summary'?row:{...row,log,changes};
  }
  if(args.op==='validateRoot'){if(args.data.root==='bad')throw 'wslInvalid';return args.data.root;}
  projectCalls++;
  if(args.op==='wsl'){
    const root=args.data.root;
    if(root==='bad')throw 'wslInvalid';
    if(root==='/missing')throw 'wslScan';
    return {rows:entries(),root,added:0,matched:root==='/empty'?0:1};
  }
  if(args.op==='cloud')return {status:'success',version:'v1.2.0'};
  if(args.op!=='list')throw Error('Unexpected project action');
  return entries();
}
if(cmd==='distributions'){
  if(listingError)throw 'denied';
  return [{name:'Ubuntu',running:true},{name:'Debian',running:false}];
}
if(cmd==='inventory' && args.name==='Ubuntu')ubuntuReads++;
if(args?.kind==='ssh')throw 'timeout';
if(args?.name==='Debian')throw new Error('stopped probe attempted');
return {os:args?.kind==='wsl'?'Linux':'Windows',ports:[
['80','0.0.0.0','422','nginx'],['443','127.0.0.1','542','caddy'],['3306','127.0.0.1','765','mysqld'],
['5432','::','6231','postgres'],['6379','0.0.0.0','1527','redis-server'],['8080','127.0.0.1','4576','node'],
['8443','127.0.0.1','139','caddy'],['9443','::','221','portainer']
],services:[['AppService','Running','App Service'],['DevTest','Stopped','DevTest']],docker:[['gateway','caddy:2','running','Up 1 hour'],['library','postgres:16','running','Up 2 hours'],['cache','redis:7','running','Up 2 hours'],['metrics','grafana/grafana','exited','Exited']],notices:{}};
}}};
const language=location.hash.slice(1,3);
localStorage.removeItem('lang');localStorage.removeItem('workspace');
addEventListener('load',async()=>{
const wait=()=>new Promise(r=>setTimeout(r,90));
const check=(a,k)=>{if(!a)throw new Error(k)};
try{
await wait();
check(document.querySelectorAll('#rows tr').length===8,'row count');
check(document.querySelector('.toolbar').scrollWidth<=document.querySelector('.toolbar').clientWidth,'toolbar width');
columns.firstChild.firstChild.click(); check(rows.firstChild.firstChild.innerText==='9443','sort'); collapse.click(); check(sidebar.hidden,'sidebar'); collapse.click(); document.querySelectorAll('#tabs button')[1].click();
$('filter').value='devtest';$('filter').dispatchEvent(new Event('input'));
$('settingsEntry').click();
check($('settings').open && document.activeElement===$('lang'),'Settings focus');
const initialDone=$('settingsClose').getBoundingClientRect().top;
check($('lang').value==='auto' && document.documentElement.lang===(language==='zh'?'zh-CN':'en'),'system language');
$('lang').value=language;$('lang').dispatchEvent(new Event('change'));
const stored=Storage.prototype.setItem;
Storage.prototype.setItem=()=>{throw new DOMException('Fixture','SecurityError')};
$('lang').value='auto';$('lang').dispatchEvent(new Event('change'));
Storage.prototype.setItem=stored;
check($('lang').value===language && !$('retrySave').hidden && localStorage.getItem('lang')===language,'failed write keeps language');
$('retrySave').click();
check($('lang').value==='auto' && localStorage.getItem('lang')==='auto','retry save');
if (!$('importDefault').hidden) {
  const doneTop=$('settingsClose').getBoundingClientRect().top;
  check(Math.abs(initialDone-doneTop)<1,'Done stays still after saving');
  $('root').value='bad';$('root').dispatchEvent(new Event('change'));await wait();
  check(Math.abs(doneTop-$('settingsClose').getBoundingClientRect().top)<1,'stable Done button during validation');
  check($('root').getAttribute('aria-invalid')==='true','invalid default path');
  $('root').value='';$('root').dispatchEvent(new Event('change'));await wait();
}
$('check').click();await wait();
check($('releaseResult').className==='error','offline update');

$('lang').value=language==='zh'?'en':'zh';$('lang').dispatchEvent(new Event('change'));
check($('rows').children.length===1 && $('rows').innerText.includes('DevTest'),'filter');
check(localStorage.getItem('lang')=== $('lang').value,'save lang');
$('lang').value=language;$('lang').dispatchEvent(new Event('change'));
$('settingsClose').click();await wait();
document.querySelectorAll('.host')[2].click();await wait();
check($('empty').innerText.includes(t('stoppedHint')),'stop guard');
$('add').click();$('target').value='bad host';$('save').requestSubmit();
check($('validation').innerText===t('invalid'),'invalid');
$('target').value='testbox';$('save').requestSubmit();await wait();
check($('empty').innerText.includes(t('timeout')),'timeout');
$('remove').click();await wait();
check($('rows').children.length===8,'return');
$('poll').click();check($('poll').checked,'poll')
document.querySelector('#rows .op').click()
check($('operation').open&&$('opTitle').textContent.includes('5432'),'health')
$('opCancel').click()
document.querySelectorAll('.host')[1].click();await wait()
check(!$('poll').checked,'host switch')
const readsBeforeFailure=ubuntuReads;
listingError=true;
$('refresh').click();await wait();
check($('status').innerText===t('unavailable')&&ubuntuReads===readsBeforeFailure,'failed listing skips inventory');
listingError=false;
$('refresh').click();await wait();
check(document.querySelector('#hosts .selected')?.title==='Ubuntu'&&ubuntuReads===readsBeforeFailure+1,'same Ubuntu recovers on first refresh');
document.querySelectorAll('#tabs button')[2].click()
document.querySelector('#rows .op').click()
check($('operation').open&&$('opTitle').textContent.includes('Ubuntu'),'container')
$('opCancel').click()
if(!location.hash.includes('docker')){document.querySelectorAll('.host')[0].click();await wait()}
check(projectCalls===0, 'project loading must be lazy');
$('projectTab').click();await wait();
check(projectCalls===1&&$('project-nav').children.length===2,'project list before details');
const action=(k)=>document.querySelector('[data-key='+k+']');
action('stop').click();
check(cancelled.includes('detail')&&cancelled.includes('summary'),'stop active probes');
cancelled.length=0;
action('list').click();await wait();
$('envTab').click();
check(cancelled.includes('detail')&&cancelled.includes('summary'),'leave projects');
delayed=false;
$('projectTab').click();await wait();
pending.splice(0).forEach(resolve=>resolve());await wait();
check($('project-view').innerText.includes('main')&&!$('project-nav').innerText.includes('stale'),'ignore stale project reads');
$('project-item1').click();await wait();
const changeRows = () => Array.from(document.querySelectorAll('#project-view .changeRow'));
const gitLabels = () => changeRows().map(row => row.querySelector('.gitStatus').textContent);
const expectChanges = lang => {
  const labels = gitLabels(), info = id => projectMessages[id][lang === 'zh' ? 0 : 1];
  check(labels.length===fileChanges.length, 'Git record count');
  check(labels[0]===info('gitModified') && labels[1]===info('gitUntracked'), 'readable Git labels');
  check(labels[2].includes(info('gitRenamed')) && labels[2].includes(info('gitStaged').split(' · ')[0]), 'staged rename');
  check(labels[3].includes(info('gitConflict')) && labels[3].includes(info('gitBothModified')), 'unmerged');
  check(labels[4].includes(info('gitAdded')) && labels[4].includes(info('gitModified')), 'two Git states');
  check(labels[5].includes(info('gitCopied')) && labels[6]===info('gitDeleted') && labels[7]===info('gitType'), 'copy deletion type');
  check(labels.slice(-6).every(v=>v.includes(info('gitConflict'))), 'all conflict pairs');
  for (const [i,change] of fileChanges.entries()) {
    const row=changeRows()[i], paths=row.querySelectorAll('bdi');
    check(paths[paths.length-1].textContent===change.path && (!change.from || paths[0].textContent===change.from),'literal path '+i);
    check(!row.querySelector('img') && row.scrollWidth<=row.clientWidth,'safe file row '+i);
  }
};
expectChanges(language);
$('settingsEntry').click();
$('lang').value=language==='zh'?'en':'zh';$('lang').dispatchEvent(new Event('change'));
expectChanges($('lang').value);
$('lang').value=language;$('lang').dispatchEvent(new Event('change'));
$('settingsClose').click();expectChanges(language);
$('project-search').value='north';
$('project-search').dispatchEvent(new Event('input'));
action('cloud').click();await wait();
check($('project-view').innerText.includes('v1.2.0'),'cloud');
action('forget').click();
check($('project-modal').open && document.activeElement===action('cancel'),'safe focus');
action('cancel').click();await wait();
check(projectCalls===3 && !$('project-modal').open,'cancel forget');
action('ubuntuTarget').click();await wait();
check(!$('environment').hidden&&$('name').innerText==='Ubuntu','linked host');
$('projectTab').click();await wait();
check($('project-search').value==='north'&&$('project-item1').getAttribute('aria-current')==='true','return state');
check($('project-view').innerText.includes('feature/search')&&projectCalls===3,'cached project');
check($('project-view').scrollWidth<=$('project-view').clientWidth&&document.body.scrollWidth<=innerWidth,'project width');
check(localStorage.getItem('workspace')==='projects','workspace selection');
$('project-search').value='';$('project-search').dispatchEvent(new Event('input'));
if(action('wsl')){
  const field=()=>$('project-wslRoot');
  const storage='project.wslRoot';
  localStorage.removeItem(storage);
  action('wsl').click();
  check(document.activeElement===field() && field().value==='','WSL default');
  field().value='/cancel';field().dispatchEvent(new Event('input'));
  const beforeIME = projectCalls;
  field().dispatchEvent(new Event('compositionstart'));
  field().dispatchEvent(new KeyboardEvent('keydown',{key:'Enter'}));
  field().dispatchEvent(new Event('compositionend'));
  for(const flags of [{isComposing:true},{repeat:true},{keyCode:229}]){
    field().dispatchEvent(new KeyboardEvent('keydown',{key:'Enter',...flags}));
  }
  const handled = new KeyboardEvent('keydown',{key:'Enter',cancelable:true});
  handled.preventDefault();field().dispatchEvent(handled);
  await wait();
  check($('project-modal').open && projectCalls===beforeIME && !localStorage.getItem(storage),'IME leaves import pending');
  action('cancel').click();
  check(!localStorage.getItem(storage)&&projectCalls===3,'cancel import');
  action('wsl').click();
  const dialog=$('project-modal');
  check(dialog.scrollWidth<=dialog.clientWidth && dialog.getBoundingClientRect().bottom<innerHeight,'modal layout');
  for(const invalid of ['bad','/missing']){
    field().value=invalid;field().dispatchEvent(new Event('input'));action('wslImport').click();await wait();
    check(dialog.open && field().value===invalid && $('project-wslStatus').innerText && !localStorage.getItem(storage),'invalid path');
  }
  field().value='/empty';
  field().dispatchEvent(new KeyboardEvent('keydown',{key:'Enter'}));await wait();
  check(!dialog.open && localStorage.getItem(storage)==='/empty' && $('project-notice').innerText===projectMessages.wslEmpty[language==='zh'?0:1],'empty');
  action('wsl').click();
  const custom='/home/开发 目录/team repos';
  field().value='/one-off';action('wslImport').click();await wait();
  check(!dialog.open && localStorage.getItem(storage)==='/empty','single import');
  action('wsl').click();
  field().value=custom;document.querySelector('#project-modal input[type=checkbox]').checked=true;action('wslImport').click();await wait();
  check(!dialog.open && $('project-notice').innerText===projectMessages.wslKnown[language==='zh'?0:1],'deduplicate');
  action('wsl').click();
  check(field().value===custom,'remember path');
  action('cancel').click();
  for (const error of ['wslTimeout','wslDenied','wslUnavailable','stopped']) {
    projectError=error;
    action('list').click();await wait();
    const message=projectMessages[error][language==='zh'?0:1];
    check($('project-view').innerText.includes(message)&&$('project-item1').innerText.includes(message),'WSL project '+error);
  }
  projectError='';
  action('list').click();await wait();
  check($('project-view').innerText.includes('feature/search'),'project retry');
  action('wsl').click();
  if(!location.hash.includes('import')){
    action('cancel').click();
    $('project-item1').click();await wait();
    action('cloud').click();await wait();
  }
}
if(!location.hash.includes('projects')){
 $('envTab').click();await wait();
 if(location.hash.includes('docker')) document.querySelectorAll('#tabs button')[2].click();
 else {document.querySelectorAll('.host')[0].click();await wait()}
}
check($('settingsEntry').getBoundingClientRect().bottom<=innerHeight,'footer');
if(location.hash.includes('settings')) $('settingsEntry').click();
document.body.dataset.qa='pass';
}catch(e){document.body.dataset.qa=String(e)}
});
