'use strict';
// Exercise the inline page script with controlled fetch replies. No browser or network.
const assert=require('node:assert/strict'), fs=require('node:fs'), vm=require('node:vm');
const html=fs.readFileSync('os/crates/setup/src/page.html','utf8');
const script=html.match(/<script>([\s\S]*?)<\/script>/)[1];
const flush=()=>new Promise(resolve=>setImmediate(resolve));
const idle={phase:'idle',run:0,set_up_completed:false,share_reports:false};
const joining={...idle,phase:'connecting',run:7,lan_ip:'192.0.2.4',mac:'lamp-test'};
const connected={...joining,phase:'connected',set_up_completed:true};
const failed={...joining,phase:'failed',error:'wrong password'};
async function page(start,query='') {
 const queue=[start],calls=[],timers=new Map(),elements={};
 for(const match of html.matchAll(/<[^<>]*\bid="([^"]+)"[^<>]*>([^<]*)/g)){
    elements[match[1]]={hidden:match[0].split('>')[0].includes(' hidden'),value:'',textContent:match[2],
      appendChild(o){if(!this.value)this.value=o.value;},addEventListener(e,h){this[e]=h;}};
 }
 const document={createElement:()=>({}),getElementById:k=>{assert(elements[k],k);return elements[k];}};
 const location={search:query,href:'unset'};
 let id=0, now=0;
 const api={elements,queue,calls,timers,location,advance:n=>now+=n,
    tick: async()=>{assert.equal(timers.size,1);const [key,fn]=timers.entries().next().value;timers.delete(key);await fn();await flush();}};
 vm.runInNewContext(script,{URLSearchParams,Intl,document,AbortController,location,Date:{now:()=>now},
   setTimeout(fn){timers.set(++id,fn);return id;},clearTimeout(i){timers.delete(i);},
   fetch:async(url,opts)=>{calls.push(url);const value=url==='/api/network'?[{ssid:'B',signal:1},{ssid:'A',signal:3}]:queue.shift();
     if(value instanceof Error)throw value;
     assert.notEqual(value,undefined,'Missing response '+url);
     return {json:async()=>({status:1,data:value})};}});
 assert(elements.form.hidden&&elements.progress.hidden&&!elements.checking.hidden);
 await flush();return api;
}
(async()=>{
 assert(!script.includes('after='));
 for (const status of [idle,{...idle,runtime_phase:'recovering'}]){
   const p=await page(status,'?after=8');assert(!p.elements.form.hidden);assert.equal(p.elements.ssid.value,'A');
   assert(!p.elements['form-error'].textContent);assert.equal(p.elements.reports.checked,false);assert.equal(p.timers.size,0);
 }
 for(const status of [connected,{...idle,set_up_completed:true},{...connected,run:0}]){
   const p=await page(status); assert.equal(p.elements['progress-title'].textContent,'Your lamp is set up');
   assert(p.elements.form.hidden&&!p.elements.change.hidden);assert.equal(p.calls.length,1);assert.equal(p.timers.size,0);
 }
 const p=await page(failed);
 assert.equal(p.elements['progress-error'].textContent,'wrong password');assert(!p.elements.again.hidden);
 p.elements.again.click();await flush();assert(!p.elements.form.hidden);p.elements.ssid.value='B';
 p.queue.push(failed,true,{...joining,run:8},{...connected,run:8});
 await p.elements.go.click(); assert.equal(p.elements['progress-error'].textContent,'');
 await p.tick();await p.tick();assert(!p.elements.change.hidden);
 for (const next of [idle,failed,connected]){
   const a=await page(joining);assert.equal(a.elements['progress-title'].textContent,'Your lamp is joining Wi-Fi…');
   assert.equal(a.calls.length,1);a.queue.push(next);await a.tick();
   if(next===idle)assert.match(a.elements['form-error'].textContent,/interrupted/);
   if(next===failed)assert(!a.elements.again.hidden);
   if(next===connected)assert(!a.elements.change.hidden);
   assert.equal(a.timers.size,0);
 }
 const b=await page(Error('offline'));assert(!b.elements.check.hidden&&b.elements.form.hidden);
 b.queue.push(connected);await b.elements.check.click();assert(!b.elements.change.hidden);
 for (const route of ['ip','host']){
   const v=await page({...joining,lan_ip:route==='ip'?joining.lan_ip:''},'?llm_api_key=fiction-only');
   v.advance(5500);v.queue.push(Error('AP down'),true);await v.tick();
   assert.equal(v.location.href,'http://'+(route==='ip'?joining.lan_ip:'lamp-test.local')+'/setup');
 }
 console.log('Page checks passed. Idle, recovery, complete, retry, interruption, unreachable, plain IP and hostname handoffs.');
})().catch(e=>{console.error(e);process.exitCode=1});
