'use strict';
const $=id=>document.getElementById(id);
const icons={
  sidebar:'M3 4h18v16H3zM10 4v16M6 8h1m-1 4h1',
  logo:'M4 6l5 6-5 6m8 0h8M17 6h1',terminal:'M4 6l6 6-6 6m9 0h7',
  device:'M3 4h18v13H3zM8 21h8m-4-4v4',plus:'M12 5v14M5 12h14',
  settings:'M9 3h6l.5 3 2 1 3-.4 2 5-2.5 1.8v2l1.5 2.5-4 3.5-2.6-1.7-1.8.4L11 22l-5-2 .4-3-1.5-1.8-2.9-.8v-5l3-.8L6.5 7 6 4.7zM16 12a4 4 0 1 1-8 0 4 4 0 1 1 8 0',
  globe:'M22 12a10 10 0 1 1-20 0 10 10 0 1 1 20 0M2 12h20M12 2q-9 10 0 20 9-10 0-20',
  refresh:'M20 11A8 8 0 1 0 18 18M20 5v6h-6',search:'M17 10a7 7 0 1 1-14 0 7 7 0 1 1 14 0m-2 5 6 6',
  ports:'M9 2h6v5H9zM5 17h5v5H5zM15 17h5v5h-5zM12 7v5M7 17v-5h10v5',
  services:'M3 4h18v6H3zM3 14h18v6H3zM7 7h1m-1 10h1',
  docker:'M12 2 2 7.5V17l10 5 10-5V7.5zM2 7.5l10 5 10-5m-10 5V22M7 5l10 5',
  layers:'M12 3 2 8l10 5 10-5zM2 12l10 5 10-5M2 16l10 5 10-5',
  trash:'M3 6h18M9 6V3h6v3m4 0-1 15H6L5 6m5 4v7m4-7v7'
};
function icon(e,name){
  const ns='http://www.w3.org/2000/svg';
  const svg=document.createElementNS(ns,'svg'),path=document.createElementNS(ns,'path');
  svg.setAttribute('viewBox','0 0 24 24');svg.setAttribute('aria-hidden','true');
  path.setAttribute('d',icons[name]);svg.append(path);e.replaceChildren(svg);return e;
}
function el(tag,txt,cls){const n=document.createElement(tag);if(txt!==undefined)n.textContent=txt;if(cls)n.className=cls;return n}
const invoke=(cmd,args={})=>window.__TAURI__.core.invoke(cmd,args);
const kinds=['ports','services','docker'];
const headings={ports:['port','address','process','pid'],services:['service','state','note'],docker:['container','image','state','note']};
const settingsWindow=location.search==='?settings';
const isMac=/Macintosh|Mac OS X/i.test(navigator.userAgent);
const readPreference=key=>{try{return localStorage.getItem(key)||''}catch{return ''}};
let pref=readPreference('lang')||'auto';
let sequence=Date.now()*1000;
const tickets=new Map();
function cancelRead(name){
  const ticket=tickets.get(name);
  if(ticket===undefined)return;
  tickets.delete(name);
  invoke('cancel_read',{name,ticket}).catch(()=>{});
}
async function read(name,cmd,args={}){
  cancelRead(name);
  const ticket=++sequence;
  tickets.set(name,ticket);
  try{
    const result=await invoke(cmd,{...args,ticket});
    if(tickets.get(name)!==ticket)throw 'cancelled';
    return result;
  }finally{if(tickets.get(name)===ticket)tickets.delete(name)}
}

let saved=[];
try{saved=JSON.parse(localStorage.getItem('remotes')||'[]').filter(valid)}catch{}
const local={kind:'local',name:''};
const remote=saved.map(name=>({kind:'ssh',name}));
let distros=[],current=local,tab='ports',wslError=false,wslTick=0;
const isWin=/Windows/i.test(navigator.userAgent);
const zh=()=>pref==='zh'||(pref==='auto'&&navigator.language.toLowerCase().startsWith('zh'));
const t=key=>messages[key]?.[zh()?0:1]??key;
function valid(s){return typeof s==='string'&&s.length<=255&&/^[a-z0-9][a-z0-9._-]*(@[a-z0-9][a-z0-9._-]*)?$/i.test(s)}
function savePrefs(){
  try{localStorage.setItem('remotes',JSON.stringify(remote.map(h=>h.name)))}
  catch{alert(t('storeError'))}
}
function osName(){
  const sys=current.data?.os?.toLowerCase();
  return sys?t(sys):current.kind==='wsl'?'WSL':current.kind==='ssh'?'SSH':isWin?'Windows':navigator.userAgent.includes('Mac')?'macOS':'Linux';
}
function renderNav(){
  const list=$('hosts');list.replaceChildren();
  function host(h,art){
    const btn=el('button',undefined,'host'+(h===current?' selected':''));
    const title=h.name||t('localShort');btn.title=title;btn.setAttribute('aria-pressed',String(h===current));
    const online=h.kind==='wsl'?h.running:h.data&&!h.err;
    const dot=el('b',undefined,'dot'+(h.err&&h.err!=='stopped'?' bad':online?' on':''));
    dot.title=h.kind==='wsl'?t(h.running?'running':'stopped'):h.err?t(h.err):'';
    if(dot.title)btn.setAttribute('aria-label',title+' · '+dot.title);
    dot.textContent=online?'●':h.err&&h.err!=='stopped'?'!':'○';
    btn.append(icon(el('i'),art),el('span',title),dot);
    btn.onclick=()=>select(h);list.append(btn);
  }
  list.append(el('h3',t('device')));host(local,'device');
  if(isWin){
    list.append(el('h3','WSL'));
    if(!distros.length)list.append(el('p',t(wslError?'wslerr':'wsloff')));
    distros.forEach(h=>host(h,'terminal'));
  }
  list.append(el('h3',t('remote')));
  if(!remote.length)list.append(el('p',t('sshEmpty')));
  remote.forEach(h=>host(h,'services'));
}
let sortIndex=0, direction=1;
function choose(k){tab=k;sortIndex=0;direction=1;$('filter').value='';render();$('tabs').querySelector('.active').focus()}
function render(){
  document.documentElement.lang=zh()?'zh-CN':'en';
  document.querySelectorAll('[data-t]').forEach(n=>n.textContent=t(n.dataset.t));
  $('filter').placeholder=t('search');$('filter').setAttribute('aria-label',t('search'));
  $('lang').value=pref;
  renderNav();
  const h=current, data=h.data;
  $('name').textContent=h.name||t('local');$('name').title=$('name').textContent;
  $('platform').textContent=(h.kind==='local'?'':h.kind.toUpperCase()+' · ')+osName();
  $('refresh').disabled=!!h.busy;$('terminal').hidden=h.kind!=='wsl';$('remove').hidden=h.kind!=='ssh';
  $('terminal').disabled=!!h.starting;
  $('status').className=h.busy?'':h.err?'err':data?'ok':'';
  $('status').textContent=h.busy?t('loading'):h.err?t(h.err):data?t('updated').replace('{time}',h.time)+'   ·   '+t($('poll').checked?'poll':'manual'):t('notLoaded');
  $('collapse').title=t($('sidebar').hidden?'show':'hide');
  $('collapse').setAttribute('aria-label',$('collapse').title);
  $('tabs').replaceChildren();
  kinds.forEach(k=>{
    const btn=el('button',t(k),k===tab?'active':'');btn.setAttribute('aria-pressed',String(k===tab));
    if(data&&!data.notices[k])btn.append(el('small',data[k].length));
    btn.onclick=()=>choose(k);$('tabs').append(btn)
  });
  renderRows();
}
function operation(h,items,code){
 if(h.kind==='ssh')return
 const section=tab
 const db=section==='ports'&&items[0]==='5432'&&/^postgres/i.test(items[2])
 const service=section==='services'&&h.data.os!=='Darwin'&&/^(postgresql(-x64-[0-9]{1,3})?|mysql(80|84)?|mariadb|redis(-server)?|nginx|caddy|mongodb?)$/i.test(items[0])
 if(!db&&!service&&section!=='docker')return
 const action=db?'health':['running','active'].includes(code)?'stop':['stopped','inactive','exited','created','failed'].includes(code)?'start':''
 if(!action)return
 const button=el('button',t(action),'op')
 button.onclick=()=>{
 const target=(h.name||t('local'))+' · '+t(section)+' · '+items[0]
 $('opTitle').textContent=t(action)+' · '+target
 $('opNote').textContent=t(db?'dbNote':section==='docker'?'dockerNote':'serviceNote')
 $('opOk').textContent=t(action)
 $('opCancel').onclick=()=>$('operation').close()
 $('opOk').onclick=async()=>{
 $('operation').close()
 if(h!==current||h.busy)return
 h.busy=true;render()
 let outcome=db?'dbReady':'accepted'
 try{await invoke('operate',{kind:h.kind,name:h.name,section,item:items[0],action})}
 catch(e){outcome=Object.hasOwn(messages,String(e))?String(e):'unavailable'}
 finally{h.busy=false}
 if(h!==current)return
 if(showingProjects||document.hidden)h.interrupted=true
 else await refresh(h)
 if(h===current){$('feedback').textContent=target+' · '+t(outcome);$('feedback').hidden=false}
 }
 $('operation').showModal();$('opCancel').focus()
 }
 return button
}
let pollTimer;
function schedulePoll(){
  clearTimeout(pollTimer);
  if(settingsWindow||showingProjects||document.hidden||!$('poll').checked||current.err)return;
  pollTimer=setTimeout(()=>{
    if(!current.busy&&!current.starting&&!document.querySelector('dialog[open]')&&!$('filter').value&&!document.activeElement?.matches('.op'))refresh();
    else schedulePoll();
  },30000);
}
$('poll').onchange=()=>{render();schedulePoll()};

function renderRows(){
  const h=current, d=h.data, key=$('filter').value.trim().toLowerCase();
  const issue=h.busy?'loading':h.err||d?.notices[tab];
  const list=issue?[]:d?.[tab]||[];
  $('scroll').scrollTop=0;
  $('columns').parentElement.parentElement.className=tab;
  const cellAt=(row,i)=>row[tab==='ports'?[0,1,3,2][i]:i];
  const collator=new Intl.Collator(zh()?'zh':'en',{numeric:true,sensitivity:'base'});
  $('columns').replaceChildren(...headings[tab].map((k,i)=>{
    const th=el('th'),b=el('button',t(k)+(sortIndex===i?(direction===1?'  ↑':'  ↓'):''));
    if(i===sortIndex)th.setAttribute('aria-sort',direction===1?'ascending':'descending');
    b.onclick=()=>{direction=sortIndex===i?-direction:1;sortIndex=i;renderRows();$('columns').children[i].firstChild.focus()};
    th.append(b);return th;
  }));
  const ordered=list.slice().sort((a,b)=>direction*collator.compare(cellAt(a,sortIndex),cellAt(b,sortIndex)));
  const fragment=document.createDocumentFragment();
  let count=0;
  for(const row of ordered){
    const items=tab==='ports'?[row[0],row[1],row[3],row[2]]:row;
    const state=tab==='services'?1:tab==='docker'?2:-1;
    const code=items[state]?.toLowerCase();
    const human=Object.hasOwn(messages,code)?t(code):items[state];
    if(key&&!([...items,human].join(' ').toLowerCase().includes(key)))continue;
    count++;
    const tr=el('tr');
    items.forEach((s,i)=>{
      const cell=el('td');cell.title=s;
      if(i===state){
        const color=['active','running'].includes(code)?' good':['dead','failed','restarting'].includes(code)?' bad':'';
        cell.append(el('span',human,'badge'+color));
      }else cell.textContent=s;
      tr.append(cell);
    });
    const op=operation(h,items,code)
    if(op)tr.children[tab==='ports'?2:0].prepend(op)
    fragment.append(tr);
  }
  $('rows').replaceChildren(fragment);
  $('empty').hidden=count>0;
  $('empty').querySelector('h2').textContent=t(issue||(key?'noResults':'empty'));
  const help=issue==='stopped'?'stoppedHint':issue==='hostKey'?'keyHelp':issue==='loading'||issue==='boot'?'':issue?
    (!h.err&&tab==='docker'?'dockerHelp':!h.err&&issue==='missing'?(tab==='ports'?'toolsPorts':'toolsServices'):'retry'):key?'filterHint':'';
  $('empty').querySelector('p').textContent=help?t(help):'';
  $('result').textContent=issue?'—':t('count').replace('{n}',count).replace('{total}',list.length);
  $('scope').textContent=t('visible');
}
async function updateWSL(){
  if(!isWin)return;
  const tick=++wslTick;
  try{
    const rows=await read('distributions','distributions');
    if(tick!==wslTick)return;
    wslError=false;
    distros=rows.map(({name,running})=>{
      // A failed listing clears distros. Retain the selected host and its in-flight read.
      const h=current.kind==='wsl'&&current.name===name
        ? current : distros.find(d=>d.name===name)||{kind:'wsl',name};
      h.running=running;
      if(!running){h.err='stopped';h.data=null;}
      else if(h.err==='stopped')h.err=null;
      return h;
    });
    if(current.kind==='wsl'&&!distros.includes(current)){current.err='missing';current.data=null;current.running=false}
  }catch(e){if(tick!==wslTick||e==='cancelled')return;wslError=true;distros=[];if(current.kind==='wsl'){current.err='unavailable';current.running=false;current.data=null}}
  renderNav();
}
function stopEnvironment(){
  clearTimeout(pollTimer);
  ++wslTick;
  cancelRead('inventory');
  cancelRead('distributions');
  if(current.reading){
    current.reading=false;
    current.busy=false;
    current.interrupted=true;
  }
}
async function refresh(h=current){
  if(h.busy||showingProjects||document.hidden||settingsWindow)return;
  const token=++sequence;
  h.reading=token;h.busy=true;h.err=null;h.interrupted=false;
  if(h===current)render();
  try{
    if(h.kind==='wsl'){
      await updateWSL();
      if(h.reading!==token)return;
      if(!h.running){h.err=h.err||'stopped';return;}
    }
    if(h.kind==='local')void updateWSL();
    const data=await read('inventory','inventory',{kind:h.kind,name:h.name});
    if(h.reading===token){h.data=data;h.time=new Date().toTimeString().slice(0,8)}
  }catch(e){
    if(h.reading!==token)return;
    h.err=Object.hasOwn(messages,String(e))?String(e):'unavailable';
    if(h.err==='stopped')h.running=false
  }finally{
    if(h.reading===token){
      h.busy=false;h.reading=false;
      if(current===h){render();schedulePoll();}else renderNav()
    }
  }
}
function select(h){
  stopEnvironment();
  $('feedback').hidden=true;$('poll').checked=false
  current=h;sortIndex=0;direction=1;$('filter').value='';tab='ports';
  if(h.busy)render();else void refresh(h);
}
$('filter').oninput=renderRows;
$('refresh').onclick=()=>refresh();
$('add').onclick=()=>{$('validation').textContent='';$('target').value='';$('dialog').showModal();$('target').focus()};
$('cancel').onclick=()=>$('dialog').close();
$('save').onsubmit=e=>{
  e.preventDefault();
  const name=$('target').value.trim();
  if(!valid(name)){$('validation').textContent=t('invalid');return}
  let h=remote.find(r=>r.name===name);
  if(!h){h={kind:'ssh',name};remote.push(h);savePrefs()}
  $('dialog').close();select(h);
};
$('remove').onclick=()=>{
  const i=remote.indexOf(current);
  if(i>=0){remote.splice(i,1);savePrefs();select(local)}
};
$('terminal').onclick=async()=>{
  const h=current;if(h.starting)return;h.starting=true;render();
  try{await invoke('terminal',{name:h.name});h.err='boot';h.data=null;setTimeout(()=>{if(!showingProjects&&!document.hidden){if(h===current)refresh(h);else void updateWSL()}},4300)}
  catch{h.err='unavailable'}
  finally{h.starting=false;if(h===current)render()}
};
$('collapse').onclick=()=>{
  $('sidebar').hidden=!$('sidebar').hidden;
  $('collapse').setAttribute('aria-expanded',String(!$('sidebar').hidden));
  render();
};
document.addEventListener('keydown',e=>{
  if(e.defaultPrevented||e.isComposing||e.keyCode===229||e.repeat)return;
  if(document.querySelector('dialog[open]')||!(e.metaKey||e.ctrlKey)||e.altKey)return;
  const k=e.key.toLowerCase();
  if(e.shiftKey && (k==='p'||k==='e')){
    e.preventDefault();switchPage(k==='p');return
  }
  if(showingProjects){
    if(k==='f'){e.preventDefault();projectPane.search()}
    if(k==='r'){e.preventDefault();projectPane.reload()}
    return
  }
  if(k==='f'){e.preventDefault();$('filter').focus();$('filter').select()}
  if(k==='r'){e.preventDefault();refresh()}
  if(k==='b'){e.preventDefault();$('collapse').click()}
  if(['1','2','3'].includes(k)){e.preventDefault();choose(kinds[Number(k)-1])}
});
document.querySelectorAll('[data-icon]').forEach(e=>icon(e,e.dataset.icon));
let showingProjects = false;
let environmentStarted = false;
function switchPage(projects, load = true) {
  if (showingProjects === projects && (projects || environmentStarted) && load) return;
  if(projects)stopEnvironment();else if(showingProjects)projectPane.hide();
  showingProjects = projects;
  $('sidebar').hidden = false;
  $('collapse').setAttribute('aria-expanded','true');
  $('envTab').setAttribute('aria-pressed',String(!projects));
  $('projectTab').setAttribute('aria-pressed',String(projects));
  $('environment').hidden = projects;
  for (const id of ['hosts','add','opt']) $(id).hidden = projects;
  $('projectSidebar').hidden = !projects;
  $('projectPanel').hidden = !projects;
  try { localStorage.setItem('workspace',projects?'projects':'environment') }
  catch { $('status').textContent = t('storeError') }
  if (projects) projectPane.show();
  else if (load && (!environmentStarted||current.interrupted)) { environmentStarted=true;refresh() }
  else schedulePoll();
}
async function openProjectEnvironment(wsl) {
  switchPage(false,false);
  environmentStarted=true;
  if (!wsl) {select(local);return}
  await updateWSL();
  if (showingProjects||document.hidden) return;
  const ubuntu = distros.find(h=>h.name==='Ubuntu');
  if (ubuntu) select(ubuntu);
  else {
    $('feedback').textContent=t(wslError?'wslerr':'missing');
    $('feedback').hidden=false;
  }
}
$('envTab').onclick=()=>switchPage(false);
$('projectTab').onclick=()=>switchPage(true);
render();
if(!settingsWindow){
  switchPage(readPreference('workspace')==='projects');
  document.addEventListener('visibilitychange',()=>{
    if(document.hidden){stopEnvironment();projectPane.hide()}
    else if(showingProjects)projectPane.show();
    else if(current.interrupted||(!current.data&&!current.err))refresh();
    else schedulePoll();
  });
  addEventListener('pagehide',()=>{stopEnvironment();projectPane.hide()});
}
