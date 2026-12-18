const {readFileSync}=require('node:fs');
const {runInNewContext}=require('node:vm');
const assert=require('node:assert/strict');
const src=f=>readFileSync('ui/'+f,'utf8');
const {messages, projectMessages}=runInNewContext(src('messages.js')+'\n({messages,projectMessages})');
for (const dict of [messages,projectMessages]) {
for(const [id,pair] of Object.entries(dict)){
    assert.equal(pair.length,2,id);
    assert.ok(pair.every(s=>s.trim()),id);
    const slots=s=>(s.match(/\{[a-z]+\}/gi)||[]).sort();
    assert.deepEqual(slots(pair[0]),slots(pair[1]),id);
}
}
for(const m of (src('index.html')+src('app.js')).matchAll(/(?:data-t="|[^\w]t\(')(\w+)/g)){
    assert.ok(messages[m[1]],m[1]);
}
for (const m of src('projects.js').matchAll(/(?:^|[^\w])(t|btn|simple|section|ask)\('([^']+)'/g)) {
    assert.ok(projectMessages[m[2]],m[2]);
}
console.log(Object.keys(messages).length+Object.keys(projectMessages).length,'EN + zh-CN');
