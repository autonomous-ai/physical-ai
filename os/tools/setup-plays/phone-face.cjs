// Phone and lamp share the setup marker and the first meeting. Local loopback only.
const {webkit, chromium, devices} = require('playwright');
const fs = require('node:fs');
const path = require('node:path');
const {spawn, execFileSync} = require('node:child_process');
const {once} = require('node:events');
const delay = ms => new Promise(r => setTimeout(r,ms));
const scenarios = JSON.parse(execFileSync('python3',['-B',__dirname+'/face-scenes.py']));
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
  const wait = kind.includes('slow') ? 25000 + n%10*2000 : kind==='close-joining' ? 10000 : 3000;
  const dir = path.join(root,String(n));
  fs.mkdirSync(dir,{mode:0o700});
  const settings = key => path.join(dir,'etc',key);
  const read = key => fs.readFileSync(settings(key),'utf8').trim();
  const result = {n,person,kind,profile,zone,share,wait,steps:[],issues:[],photos:[]};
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
    server=spawn(setup,[dir,String(n),'0',String(wait)],{stdio:['ignore','pipe','inherit']});
    const [out]=await Promise.race([once(server.stdout,'data'),once(server,'exit').then(()=>{throw Error('server ended early')})]);
    const origin='http://127.0.0.1:'+Number(out.toString().trim());
    const url=origin+'/setup?llm_api_key=fiction-only-'+n+'&device_id=fixture-'+n;
    const ssid='Fictional Lamp '+n, pass='fiction-'+n+'-only';
    await context.route('**/*',r=>new URL(r.request().url()).origin===origin?r.continue():r.abort());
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
    const send=async label=>{
      await button('Set up').tap();
      await page.locator('#progress').waitFor({state:'visible'});
      await step(label,joinTitle,'connecting');
    };
    await open();
    await scanned();
    result.width=await page.evaluate(()=>innerWidth);
    if(await page.locator('#ssid option').count()!==2) issue('duplicated network');
    if(await page.getByLabel('Voice key').isVisible()) issue('unexpected key request');
    await step('start','Set up your lamp','idle');
    await network().selectOption({label:ssid});
    await password().fill(kind.startsWith('wrong')?'incorrect-example':pass);
    await page.getByLabel('Your name').fill(person);
    const box=page.getByRole('checkbox');
    if(await box.isChecked()!==share) await page.getByText('Send health and crash reports',{exact:true}).tap();
    if(await box.isChecked()!==share) throw Error('reports tap failed');
    await send('submit');

    if(kind.startsWith('wrong')) {
      await button('Try again').waitFor();
      const lamp=await step('rejected','The lamp could not join','failed');
      result.error=await page.getByRole('alert').innerText();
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
      await password().fill(pass);
      await send('retry');
    }
    const started=Date.now();
    if(kind.includes('slow')) {
      await delay(8500);
      await step('waiting',joinTitle,'connecting');
      await delay(11200);
      await step('still-waiting',joinTitle,'connecting');
    }
    if(kind.startsWith('close-')) {
      await page.close();
      await delay(kind==='close-joining'?2000:6800);
      await open();
      await delay(1000);
      const joining=kind==='close-joining';
      await step('reopened',joining?joinTitle:doneTitle,joining?'connecting':'connected');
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
    const lamp=await step('end',doneTitle,'connected');
    if(lamp.run!==(kind.startsWith('wrong')?2:1)) issue('unexpected number of join attempts');
    if(lamp.phase!=='connected' || !lamp.set_up_completed) throw Error('setup never completed');
    result.saved=read('name');
    if(lamp.share_reports!==share || result.saved!==person || read('timezone')!==zone ||
       read('credential')!=='fiction-only-'+n || read('jev.key')!==read('credential')) issue('saved settings');
    const text=await page.locator('main').innerText();
    result.prompt=text.includes('Hey Lamp');
    result.faceGuide=/remember.*face/i.test(text);
    if(!result.prompt) issue('no first talk prompt');
    // If the browser lost progress, continue the lamp portion separately; the
    // phone miss stays in the verdict. All names and inputs are synthetic.
    result.initial=JSON.parse(read('meeting.json'));
    if(result.initial.face_ms || result.initial.called_ms) issue('not a new lamp');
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
    const met=JSON.parse(fs.readFileSync(dir+'/setup/meeting.json','utf8'));
    result.faceRecorded=!!met.face_ms;
    result.called=!!met.called_ms;
    await step('return',doneTitle,'connected');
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
