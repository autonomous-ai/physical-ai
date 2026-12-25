// Run with SETUP_BIN pointing at the phone-setup example and Playwright on NODE_PATH.
// Browser profiles, synthetic network + account link, isolated lamp files per play.
const { webkit, chromium, devices } = require('playwright');
const fs = require('node:fs'), { spawn } = require('node:child_process');
const { once } = require('node:events');
const delay = ms => new Promise(resolve => setTimeout(resolve, ms));
const kind = n => ['iPhone','Android','password','power','join','face'][Math.floor((n-1)/20)];
const fixtures = ['America/New_York','Asia/Tokyo','Europe/Paris','Europe/London'];
const root = fs.mkdtempSync('/tmp/phone-plays-');
console.error(root);

async function play(n,browsers) {
  const iphone = n <= 20 || (n > 40 && n%2===1);
  const profile = (iphone ? ['iPhone 13','iPhone 13 Mini','iPhone SE','iPhone 14 Pro Max'] :
    ['Pixel 5','Pixel 7','Galaxy S9+','Galaxy S8'])[Math.floor((n-1)/2)%4];
  const dir = root+'/'+n;
  fs.mkdirSync(dir,{mode:0o700});
  let server, port = 0, page;
  const path = s => dir+'/etc/'+s;
  const read = s => fs.readFileSync(path(s),'utf8').trim();
  const result = {n,kind:kind(n),profile,steps:[],issues:[]};
  const issue = msg => result.issues.push(msg);
  async function start() {
    server=spawn(process.env.SETUP_BIN,[dir,String(n),String(port)],{stdio:['ignore','pipe','inherit']});
    const first=await Promise.race([once(server.stdout,'data'),once(server,'exit').then(()=>{throw Error('server exited early')})]);
    port=Number(first[0].toString().trim());
    if(!port) throw Error('no bound port');
  }
  async function stop() {
    if(server && server.exitCode===null && !server.signalCode) {
      const ended=once(server,'exit');server.kill('SIGKILL');await ended;
    }
  }
  try {
    await start();
    const origin='http://127.0.0.1:'+port;
    const url=origin+'/setup?llm_api_key=fiction-only-'+n+'&device_id=fixture-'+n;
    const ssid='Fictional Lamp '+n, pass='fiction-'+n+'-only';
    const person=['Lin','François','Mira','Jo Lee','Sana'][n%5]+' '+n;
    const zone=fixtures[n%4], share=n%3!==0;
    if(!devices[profile]) throw Error('missing device profile');
    page=await browsers[iphone?0:1].newPage({...devices[profile],timezoneId:zone,colorScheme:n%3?'light':'dark'});
    page.setDefaultTimeout(14000);
    page.on('pageerror',e=>issue('page error '+e.name));
    await page.route('**/*',r=>new URL(r.request().url()).origin===origin?r.continue():r.abort());
    const status=async()=> (await (await fetch(origin+'/api/device/setup/status',{headers:{connection:'close'}})).json()).data;
    const button=name=>page.getByRole('button',{name,exact:true});
    const heading=()=>page.locator('h1:visible').innerText();
    const step=async(label,expected,phase)=>{
      const title=await heading(),lamp=await status(),saved=fs.existsSync(path('setup-done'));
      result.steps.push([label,title,lamp.phase,lamp.run,saved]);
      if(title!==expected||lamp.phase!==phase||saved!==lamp.set_up_completed||saved!==(phase==='connected')) issue(label+' mismatch');
      return lamp;
    };
    const fill=async(wrong=false)=>{
      await page.getByLabel('Wi-Fi network').selectOption({label:ssid});
      await page.getByLabel('Wi-Fi password').fill(wrong?'intentionally-wrong':pass);
      await page.getByLabel('Your name').fill(person);
      const box=page.getByRole('checkbox');
      if(await box.isChecked()!==share) await page.getByText('Send health and crash reports',{exact:true}).tap();
      if(await box.isChecked()!==share) throw Error('reports tap failed');
    };
    const send=async label=>{
      await button('Set up').tap();
      await page.locator('#progress').waitFor({state:'visible'});
      await step(label,'Your lamp is joining Wi-Fi…','connecting');
    };
    await page.goto(url);
    await page.locator('#ssid option').nth(1).waitFor({state:'attached'});
    result.width=await page.evaluate(()=>innerWidth);
    if(await page.evaluate(()=>document.documentElement.scrollWidth>innerWidth)) issue('horizontal overflow');
    if(await page.locator('#ssid option').count()!==2) issue('duplicated network');
    if(await page.getByLabel('Voice key').isVisible()) issue('unexpected key request');
    await step('start','Set up your lamp','idle');
    await fill(kind(n)==='password');
    await send('submit');
    if(kind(n)==='password') {
      await button('Try again').waitFor({state:'visible'});
      const lamp=await step('rejected','The lamp could not join','failed');
      result.error=await page.getByRole('alert').innerText();
      if(!lamp.error || result.error!==lamp.error || fs.statSync(dir+'/test-radio').size!==0 ||
          fs.existsSync(path('credential'))) issue('bad rollback or message');
      await button('Try again').tap();
      await page.locator('#ssid option').nth(1).waitFor({state:'attached'});
      result.resetNetwork=await page.getByLabel('Wi-Fi network').inputValue()!==ssid;
      if(result.resetNetwork) issue('network changed');
      await page.getByLabel('Wi-Fi password').fill(pass);
      await send('retry');
      await delay(2800);
      await step('retry join','Your lamp is joining Wi-Fi…','connecting');
    }
    if(kind(n)==='power') {
      await delay(2410+(n%5)*155);
      if(!fs.existsSync(dir+'/test-radio')||fs.existsSync(path('setup-done')))throw Error('missed mid-join window');
      await stop();
      await delay(1200+(n%4)*300);
      await start();
      // Leave the phone untouched for longer than the real page's 80 s deadline.
      try {await Promise.race([button('Try again').waitFor({timeout:83000}),button('Set up').waitFor({timeout:83000})])}
      catch(e){if(e.name!=='TimeoutError')throw e;}
      const recovery=await heading(),lamp=await status();
      result.steps.push(['restart',recovery,lamp.phase,lamp.run,fs.existsSync(path('setup-done'))]);
      if(lamp.phase!=='idle'||lamp.set_up_completed)issue('incorrect boot state');
      if(await button('Set up').isVisible()) {
        const hint=await page.locator('#form-error').innerText();
        result.recovery=hint;
        if(!hint.includes('interrupted'))issue('no interruption explanation');
        if(await page.getByLabel('Wi-Fi network').inputValue()!==ssid)issue('lost selected network');
      }
      if(await button('Try again').isVisible()) await button('Try again').tap();
      else if(!await button('Set up').isVisible()) {
        issue('no recovery after 83s');
        await page.reload(); // diagnostic only, never turn a miss into a pass
      }
      if(result.issues.length) await fill();
      await send('after restart');
    }
    await page.locator('#again:visible, #progress-title:text-is("Your lamp is set up")').first().waitFor();
    if(await button('Try again').isVisible()) {
      result.afterPasswordChange=await page.getByRole('alert').innerText();
      await step('second rejection','The lamp could not join','failed');
      issue('corrected password rejected');
    } else {
      const lamp=await step('end','Your lamp is set up','connected');
      if(lamp.share_reports!==share || read('name')!==person || read('timezone')!==zone ||
         read('credential')!=='fiction-only-'+n || read('jev.key')!==read('credential')) issue('saved settings');
    }
  } catch(e) {
    issue('aborted '+e.message.split('\n')[0].split('?')[0]);
    result.aborted=true;
  } finally {
    await stop();
    if(page) await page.context().close();
  }
  console.log(JSON.stringify(result));
}
(async()=>{
 const browsers = [];
 try {
  for(const engine of [webkit,chromium]) browsers.push(await engine.launch({executablePath:process.env['PW_'+engine.name().toUpperCase()]}));
  const [first,last,width]=process.argv.slice(2).map(Number);
  const seeds=Array.from({length:last-first+1},(_,i)=>i+first);
  if(process.env.RETRY) seeds.splice(0,seeds.length,...process.env.RETRY.split(',').map(Number));
  await Promise.all(Array.from({length:width||3},async()=>{while(seeds.length)await play(seeds.shift(),browsers)}));
 } finally {for(const b of browsers)await b.close()}
})();
