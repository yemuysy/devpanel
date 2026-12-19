const {readFileSync}=require('node:fs');
const {runInNewContext}=require('node:vm');
const assert=require('node:assert/strict');
const src=f=>readFileSync('ui/'+f,'utf8');
const {messages, projectMessages, versionMessages}=runInNewContext(src('messages.js')+'\n({messages,projectMessages,versionMessages})');
for(const key of ['wslTimeout','wslDenied','wslUnavailable']){
  assert.ok(projectMessages[key],key);
  for(const i of [0,1])assert.notEqual(projectMessages[key][i],projectMessages.stopped[i],key);
}
for (const dict of [messages,projectMessages,versionMessages]) {
for(const [id,pair] of Object.entries(dict)){
    assert.equal(pair.length,2,id);
    assert.ok(pair.every(s=>s.trim()),id);
    const slots=s=>(s.match(/\{[a-z]+\}/gi)||[]).sort();
    assert.deepEqual(slots(pair[0]),slots(pair[1]),id);
}
}
for(const m of (src('index.html')+src('app.js')+src('settings.js')).matchAll(/(?:data-t="|[^\w]t\(')(\w+)/g)){
    assert.ok(messages[m[1]],m[1]);
}
for (const m of src('projects.js').matchAll(/(?:^|[^\w])(t|btn|simple|section|ask)\('([^']+)'/g)) {
    assert.ok(projectMessages[m[2]],m[2]);
}
for(const m of (src('index.html')+src('settings.js')).matchAll(/(?:data-v="|[^\w]vt\(')(\w+)/g)){
    assert.ok(versionMessages[m[1]],m[1]);
}
for (const [,key] of src('projects.js').matchAll(/(?:\b[A-Z]{1,2}: |[?:] )'(git[A-Z]\w+)'/g)) {
    assert.ok(projectMessages[key],key);
}
console.log(Object.keys(messages).length+Object.keys(projectMessages).length+Object.keys(versionMessages).length,'EN + zh-CN');
