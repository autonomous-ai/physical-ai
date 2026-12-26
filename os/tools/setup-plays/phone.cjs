// Phone and lamp share the setup marker and the first meeting. Local loopback only.
const {webkit, chromium, devices} = require('playwright');
const fs = require('node:fs');
const path = require('node:path');
const {spawn, execFileSync} = require('node:child_process');
const {once} = require('node:events');
const delay = ms => new Promise(r => setTimeout(r,ms));
const scenarios = JSON.parse(execFileSync('python3',['-B',__dirname+'/phone-scenes.py']));
const zones = ['America/New_York','Asia/Tokyo','Europe/Paris','Europe/London'];
const root = fs.mkdtempSync(process.env.PHONE_ROOT+'/p-');
const setup = process.env.SETUP_BIN;
const joinTitle = 'Your lamp is joining Wi-Fi…';
const doneTitle = 'Your lamp is set up';

async function play(n,browsers) {
  const iphone = n%2===1;
  const profile = (iphone ? ['iPhone 13','iPhone 13 Mini','iPhone SE','iPhone 14 Pro Max'] :
    ['Pixel 5','Pixel 7','Galaxy S9+','Galaxy S8'])[Math.floor((n-301)/2)%4];
  const [person,kind] = scenarios[n];
  const zone = zones[n%4], share = n%3!==0;
  const pair = Math.floor((n-301)/2);
  const entry = ['account','setup','root'][pair%3];
  const view = ['stay','reopen-joining','reopen-done'][(pair+Math.floor(pair/3))%3];
  const wrong = kind.startsWith('wrong'), retry = wrong || kind==='timeout';
  const outage = kind==='drop' ? 15000+n%5*1000 : kind==='timeout' ? 90000 : 0;
  const wait = kind.includes('slow') ? 25000 + n%10*2000 : view==='reopen-joining' ? 8000 : 4000;
  const dir = path.join(root,String(n));
  fs.mkdirSync(dir,{mode:0o700});
  const settings = key => path.join(dir,'etc',key);
  const read = key => fs.readFileSync(settings(key),'utf8').trim();
  const result = {n,person,kind,entry,view,outage,profile,zone,share,wait,steps:[],issues:[],photos:[]};
  const browser = browsers[iphone ? 0 : 1];
  const issue = msg => result.issues.push(msg);
  let server, page, context;
  async function photo(label) {
    if (!page || page.isClosed()) return;
    const file = n+'-'+label+'.png';
    await page.screenshot({path:path.join(dir,file), fullPage:true,scale:'css',timeout:6000});
    result.photos.push(file);
  }
  try {
    if (!devices[profile]) throw Error('missing mobile profile');
    result.engine=browser.browserType().name();
    if (result.engine !== (iphone ? 'webkit':'chromium')) throw Error('wrong engine');
    context = await browser.newContext({...devices[profile],timezoneId:zone,colorScheme:n%3?'light':'dark'});
    context.setDefaultTimeout(15000);
    async function boot(port) {
      server=spawn(setup,[dir,String(n),String(port),String(wait),...(outage?[String(outage)]:[])],{stdio:['ignore','pipe','inherit']});
      const [out]=await Promise.race([once(server.stdout,'data'),once(server,'exit').then(()=>{throw Error('server ended early')})]);
      const bound=Number(out.toString().trim());
      if(!bound || (port && bound!==port)) throw Error('setup port');
      return bound;
    }
    const port=await boot(0), origin='http://127.0.0.1:'+port;
    const url=origin+(entry==='root'?'/':entry==='setup'?'/setup':
      '/setup?llm_api_key=fiction-only-'+n+'&device_id=fixture-'+n);
    const ssid='Fictional Lamp '+n, pass='fiction-'+n+'-only';
    let offline=false;
    await context.route('**/*',r=>{
      if(new URL(r.request().url()).origin!==origin) return r.abort();
      return offline ? r.abort('internetdisconnected') : r.continue();
    });
    const status=async()=> (await (await fetch(origin+'/api/device/setup/status',
      {headers:{connection:'close'},signal:AbortSignal.timeout(5000)})).json()).data;
    async function open() {
      page=await context.newPage();
      page.on('pageerror',e=>issue('page error '+e.name));
      await page.goto(url);
      await page.locator('h1:visible').waitFor();
    }
    const button=name=>page.getByRole('button',{name,exact:true});
    const network=()=>page.getByLabel('Wi-Fi network');
    const password=()=>page.getByLabel('Wi-Fi password');
    const scanned=()=>page.locator('#ssid option').nth(1).waitFor({state:'attached'});
    const step=async(label,expected,phase)=>{
      const title=await page.locator('h1:visible').innerText(), lamp=await status();
      const saved=fs.existsSync(settings('setup-done'));
      result.steps.push([label,title,lamp.phase,lamp.run,saved]);
      const mismatch=title!==expected || lamp.phase!==phase || saved!==lamp.set_up_completed || saved!==(phase==='connected');
      if(mismatch) issue(label+' mismatch');
      if(await page.evaluate(()=>document.documentElement.scrollWidth>innerWidth)) issue('horizontal overflow '+label);
      await photo(label);
      return lamp;
    };
    let started;
    const send=async label=>{
      started=Date.now();
      await button('Set up').tap();
      await page.locator('#progress').waitFor({state:'visible'});
      await step(label,joinTitle,'connecting');
    };
    await open();
    await scanned();
    result.width=await page.evaluate(()=>innerWidth);
    if(await page.locator('#ssid option').count()!==2) issue('duplicated network');
    const key=page.getByLabel('Voice key');
    if(await key.isVisible()!==(entry!=='account')) issue('unexpected key visibility');
    await step('start','Set up your lamp','idle');
    await network().selectOption({label:ssid});
    await password().fill(wrong?'incorrect-example':pass);
    await page.getByLabel('Your name').fill(person);
    const box=page.getByRole('checkbox');
    if(await box.isChecked()!==share) await page.getByText('Send health and crash reports',{exact:true}).tap();
    if(await box.isChecked()!==share) throw Error('reports tap failed');
    if(entry!=='account') {
      // Record what a first-time visitor with no account link can do.
      await button('Set up').tap();
      await page.locator('#form-error').filter({hasText:'voice key'}).waitFor();
      result.keyHint=await page.locator('#form-error').innerText();
      await step('no-key','Set up your lamp','idle');
      await key.fill('fiction-only-'+n);
    }
    await send('submit');
    if(outage) {
      const until=Date.now()+10000;
      while(!fs.existsSync(dir+'/lost') && Date.now()<until) await delay(120);
      if(!fs.existsSync(dir+'/associated') || !fs.existsSync(dir+'/lost'))
        throw Error('no mid-join radio loss');
      await step('lost',joinTitle,'connecting');
      // The phone also loses contact with the setup service for longer
      // than the 5 second local address search threshold.
      let failedPolls=0;
      page.on('requestfailed',r=>{if(r.url().endsWith('/api/device/setup/status')) failedPolls++});
      offline=true;
      await delay(7100);
      offline=false;
      result.failedPolls=failedPolls;
      if(!failedPolls) issue('no failed status polls');
      await page.waitForResponse(r=>r.url()===origin+'/api/device/setup/status' && r.ok(),{timeout:4500});
      await step('link-back',joinTitle,'connecting');
    }
    if(retry) {
      await button('Try again').waitFor({timeout:70000});
      const lamp=await step('rejected','The lamp could not join','failed');
      result.error=await page.getByRole('alert').innerText();
      if(!result.error.startsWith(wrong?'wrong WiFi password':'WiFi network not found'))
        issue('incorrect failure explanation');
      if(!lamp.error || result.error!==lamp.error || fs.statSync(dir+'/test-radio').size!==0 ||
        fs.existsSync(settings('credential'))) issue('rollback or error mismatch');
      await button('Try again').tap();
      await scanned();
      result.selectionLost=(await network().inputValue())!==ssid;
      await photo('correct');
      if(result.selectionLost) {
        issue('retry changed the network');
        // Continue without sending the password to an unintended network.
        await network().selectOption({label:ssid});
      }
      if(wrong) await password().fill(pass);
      else if(await password().inputValue()!==pass) issue('lost password on retry');
      await send('retry');
    }
    async function reopen(title, phase) {
      await page.close();
      await open();
      await page.getByRole('heading',{name:title,exact:true}).waitFor();
      await step('reopened',title,phase);
    }
    if(view==='reopen-joining') await reopen(joinTitle,'connecting');
    if(kind.includes('slow')) {
      await delay(8500);
      await step('waiting',joinTitle,'connecting');
      await delay(11200);
      await step('still-waiting',joinTitle,'connecting');
    }
    // Check the actual outcome on the original link. Never manufacture a recovery URL.
    const until=Date.now()+68000;
    let connected=await status();
    while(connected.phase==='connecting' && Date.now()<until) {
      await delay(400);
      connected=await status();
    }
    result.joinMs=Date.now()-started;
    await delay(1200);
    if(outage) {
      result.lostThrough=Number(fs.readFileSync(dir+'/lost','utf8'));
      if(result.lostThrough!==(retry?60000:outage-1000)) issue('radio loss interval');
    }
    if(view==='reopen-done') {
      await step('before-close',doneTitle,'connected');
      await reopen(doneTitle,'connected');
    }
    const lamp=await step('end',doneTitle,'connected');
    if(lamp.run!==(retry?2:1)) issue('unexpected number of join attempts');
    if(lamp.phase!=='connected' || !lamp.set_up_completed) throw Error('setup never completed');
    result.saved=read('name');
    if(lamp.share_reports!==share || result.saved!==person || read('timezone')!==zone ||
       read('credential')!=='fiction-only-'+n || read('jev.key')!==read('credential')) issue('saved settings');
    const text=await page.locator('main').innerText();
    result.prompt=text.includes('Hey Lamp');

    if(!result.prompt) issue('no first talk prompt');
    // If the browser lost progress, continue the lamp portion separately; the
    // phone miss stays in the verdict. All names and inputs are synthetic.
    result.initial=JSON.parse(read('meeting.json'));
    if(result.initial.began_ms || result.initial.face_ms || result.initial.called_ms) issue('not a new lamp');
    fs.mkdirSync(dir+'/setup',{mode:0o700});
    fs.linkSync(settings('setup-done'),dir+'/setup/done');
    fs.linkSync(settings('name'),dir+'/setup/name');
    fs.writeFileSync(dir+'/phone.json',JSON.stringify(result));
    const sim=spawn('python3',['-B','-I',__dirname+'/../brain-v3-acceptance/run-scene.py',
        'made-new-lamp','--seed',String(n),'--no-build','--bin',path.dirname(setup),'--root',root],
        {env:{...process.env,PHONE_FOLDER:dir,PAI_SIM_SPEAKER:'silent'},stdio:['ignore','inherit','inherit']});
    const [exit]=await once(sim,'exit');
    result.sceneExit=exit;
    if(exit!==0 && exit!==1) issue('scene exited '+exit);
    const report=path.join(dir,'check.log');
    if(fs.existsSync(report)) console.log('CALL',n,fs.readFileSync(report,'utf8').split('\n').filter(l=>l.startsWith('First call ')||l.startsWith('CASE ')).join(' '));
    const met=JSON.parse(fs.readFileSync(dir+'/setup/meeting.json','utf8'));
    result.meeting=met;
    result.called=!!met.called_ms;
    await step('after-call',doneTitle,'connected');
  } catch(e) {
    issue('aborted '+e.message.split('\n')[0].split('?')[0]);
    result.aborted=true;
    await photo('abort').catch(()=>{});
  } finally {
    fs.writeFileSync(dir+'/phone-result.json',JSON.stringify(result));
    if(server && server.exitCode===null && !server.signalCode) {
      const ended=once(server,'exit'); server.kill('SIGTERM'); await ended;
    }
    if(context) await context.close();
  }
  console.log('PHONE',JSON.stringify(result));
}
(async()=>{
 const browsers=[];
 try {
  for(const engine of [webkit,chromium]) browsers.push(await engine.launch());
  for(const n of process.argv.slice(2).map(Number)) await play(n,browsers);
 } finally {for(const b of browsers)await b.close()}
})().catch(e=>{console.error(e); process.exitCode=1});
