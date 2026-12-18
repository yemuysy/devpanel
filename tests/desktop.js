// Synthetic inventory. No network or service changes.
let projectCalls = 0;
const projectsFixture = [
  {id:0,name:'atlas',path:'D:/Code/atlas',wsl:false,branch:'main',stack:'Rust · Tauri',count:0,changes:[],log:['a84b82b  Add project switcher']},
  {id:1,name:'northwind',path:'/root/workspace/northwind',wsl:true,branch:'feature/search',stack:'Rust',count:2,changes:[' M src/search.rs','?? tests/query.rs'],log:['4d9f6c0  Index project files','014cf82  Add search tests'],slug:'sample/northwind'},
];
window.__TAURI__={core:{invoke:async(cmd,args)=>{
if(cmd==='project_action'){
  projectCalls++;
  if(args.op==='wsl'){
    const root=args.data.root;
    if(root==='bad')throw 'wslInvalid';
    if(root==='/missing')throw 'wslScan';
    return {rows:projectsFixture,root,added:0,matched:root==='/empty'?0:1};
  }
  if(args.op==='cloud')return {status:'success',version:'v1.2.0'};
  if(args.op!=='list')throw Error('Unexpected project action');
  return projectsFixture;
}
if(cmd==='distributions')return [{name:'Ubuntu',running:true},{name:'Debian',running:false}];
if(args?.kind==='ssh')throw 'timeout';
if(args?.name==='Debian')throw new Error('stopped probe attempted');
return {os:args?.kind==='wsl'?'Linux':'Windows',ports:[
['80','0.0.0.0','422','nginx'],['443','127.0.0.1','542','caddy'],['3306','127.0.0.1','765','mysqld'],
['5432','::','6231','postgres'],['6379','0.0.0.0','1527','redis-server'],['8080','127.0.0.1','4576','node'],
['8443','127.0.0.1','139','caddy'],['9443','::','221','portainer']
],services:[['AppService','Running','App Service'],['DevTest','Stopped','DevTest']],docker:[['gateway','caddy:2','running','Up 1 hour'],['library','postgres:16','running','Up 2 hours'],['cache','redis:7','running','Up 2 hours'],['metrics','grafana/grafana','exited','Exited']],notices:{}};
}}};
const language=location.hash.slice(1,3);
localStorage.setItem('lang',language);localStorage.removeItem('workspace');
addEventListener('load',async()=>{
const wait=()=>new Promise(r=>setTimeout(r,90));
const check=(a,k)=>{if(!a)throw new Error(k)};
try{
await wait();
check(document.querySelectorAll('#rows tr').length===8,'row count');
check(document.querySelector('.toolbar').scrollWidth<=document.querySelector('.toolbar').clientWidth,'toolbar width');
columns.firstChild.firstChild.click(); check(rows.firstChild.firstChild.innerText==='9443','sort'); collapse.click(); check(sidebar.hidden,'sidebar'); collapse.click(); document.querySelectorAll('#tabs button')[1].click();
$('filter').value='devtest';$('filter').dispatchEvent(new Event('input'));
$('lang').value=language==='zh'?'en':'zh';$('lang').dispatchEvent(new Event('change'));
check($('rows').children.length===1 && $('rows').innerText.includes('DevTest'),'filter');
check(localStorage.getItem('lang')=== $('lang').value,'save lang');
$('lang').value=language;$('lang').dispatchEvent(new Event('change'));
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
document.querySelectorAll('#tabs button')[2].click()
document.querySelector('#rows .op').click()
check($('operation').open&&$('opTitle').textContent.includes('Ubuntu'),'container')
$('opCancel').click()
if(!location.hash.includes('docker')){document.querySelectorAll('.host')[0].click();await wait()}
check(projectCalls===0, 'project loading must be lazy');
$('projectTab').click();await wait();
check(projectCalls===1&&$('project-nav').children.length===2,'project list');
$('project-item1').click();
$('project-search').value='north';
$('project-search').dispatchEvent(new Event('input'));
const action=(k)=>document.querySelector('[data-key='+k+']');
action('cloud').click();await wait();
check($('project-view').innerText.includes('v1.2.0'),'cloud');
action('forget').click();
check($('project-modal').open && document.activeElement===action('cancel'),'safe focus');
action('cancel').click();await wait();
check(projectCalls===2 && !$('project-modal').open,'cancel forget');
action('ubuntuTarget').click();await wait();
check(!$('environment').hidden&&$('name').innerText==='Ubuntu','linked host');
$('projectTab').click();await wait();
check($('project-search').value==='north'&&$('project-item1').getAttribute('aria-current')==='true','return state');
check($('project-view').innerText.includes('feature/search')&&projectCalls===2,'cached project');
check($('project-view').scrollWidth<=$('project-view').clientWidth&&document.body.scrollWidth<=innerWidth,'project width');
check(localStorage.getItem('workspace')==='projects','workspace selection');
$('project-search').value='';$('project-search').dispatchEvent(new Event('input'));
if(action('wsl')){
  const field=()=>$('project-wslRoot');
  const storage='project.wslRoot';
  localStorage.removeItem(storage);
  action('wsl').click();
  check(document.activeElement===field() && field().value==='/root/workspace','WSL default');
  field().value='/cancel';action('cancel').click();
  check(!localStorage.getItem(storage)&&projectCalls===2,'cancel import');
  action('wsl').click();
  const dialog=$('project-modal');
  check(dialog.scrollWidth<=dialog.clientWidth && dialog.getBoundingClientRect().bottom<innerHeight,'modal layout');
  for(const invalid of ['bad','/missing']){
    field().value=invalid;action('wslImport').click();await wait();
    check(dialog.open && field().value===invalid && $('project-wslStatus').innerText && !localStorage.getItem(storage),'invalid path');
  }
  field().value='/empty';
  field().dispatchEvent(new KeyboardEvent('keydown',{key:'Enter'}));await wait();
  check(!dialog.open && localStorage.getItem(storage)==='/empty' && $('project-notice').innerText===projectMessages.wslEmpty[language==='zh'?0:1],'empty');
  action('wsl').click();
  const custom='/home/开发 目录/team repos';
  field().value=custom;action('wslImport').click();await wait();
  check(!dialog.open && $('project-notice').innerText===projectMessages.wslKnown[language==='zh'?0:1],'deduplicate');
  action('wsl').click();
  check(field().value===custom,'remember path');
  if(!location.hash.includes('import')){
    action('cancel').click();
    $('project-item1').click();
    action('cloud').click();await wait();
  }
}
if(!location.hash.includes('projects')){
 $('envTab').click();await wait();
 if(location.hash.includes('docker')) document.querySelectorAll('#tabs button')[2].click();
 else {document.querySelectorAll('.host')[0].click();await wait()}
}
check($('versionButton').getBoundingClientRect().bottom<=innerHeight,'footer');
check($('lang').getBoundingClientRect().top>0,'language control');
document.body.dataset.qa='pass';
}catch(e){document.body.dataset.qa=String(e)}
});
