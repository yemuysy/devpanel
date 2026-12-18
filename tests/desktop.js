// Synthetic inventory. No network or service changes.
window.__TAURI__={core:{invoke:async(cmd,args)=>{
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
localStorage.setItem('lang',language);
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
document.body.dataset.qa='pass';
}catch(e){document.body.dataset.qa=String(e)}
});
