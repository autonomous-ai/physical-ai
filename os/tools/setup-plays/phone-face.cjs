// Run with SETUP_BIN pointing at the phone-setup binary and Playwright on NODE_PATH.
// Browser profiles, synthetic network + account link, isolated lamp files per play.
const { webkit, chromium, devices } = require('playwright');
const fs = require('node:fs'), { spawn } = require('node:child_process');
const { once } = require('node:events');
const scenarios=JSON.parse(require('node:child_process').execFileSync('python3',['-B',__dirname+'/face-scenes.py']));
const fixtures = ['America/New_York','Asia/Tokyo','Europe/Paris','Europe/London'];
const base=process.env.PHONE_ROOT || require('node:os').homedir()+'/.p';
fs.mkdirSync(base,{mode:0o700,recursive:true});
const root = fs.mkdtempSync(base+'/p-');
console.error(root);

async function play(n,browsers) {
  const iphone = n%2===1;
  const profile = (iphone ? ['iPhone 13','iPhone 13 Mini','iPhone SE','iPhone 14 Pro Max'] :
    ['Pixel 5','Pixel 7','Galaxy S9+','Galaxy S8'])[Math.floor((n-1)/2)%4];
  const dir = root+'/'+n;
  fs.mkdirSync(dir,{mode:0o700});
  let server, port = 0, page;
  const path = s => dir+'/etc/'+s;
  const read = s => fs.readFileSync(path(s),'utf8').trim();
  const [person,kind] = scenarios[n];
  const result = {n,person,kind,profile,steps:[],issues:[]};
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

    const zone=fixtures[n%4], share=n%3!==0;
    if(!devices[profile]) throw Error('missing device profile');
    result.engine=browsers[iphone?0:1].browserType().name();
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
    const fill=async()=>{
      await page.getByLabel('Wi-Fi network').selectOption({label:ssid});
      await page.getByLabel('Wi-Fi password').fill(pass);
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
    await fill();
    await send('submit');
    if(await page.locator('#face-guide').isVisible())issue('guidance before connection');
    await page.getByRole('heading',{name:'Your lamp is set up',exact:true}).waitFor();
    const lamp=await step('end','Your lamp is set up','connected');
    if(lamp.share_reports!==share || read('name')!==person || read('timezone')!==zone ||
       read('credential')!=='fiction-only-'+n || read('jev.key')!==read('credential')) issue('saved settings');
    const check = async (label,example) => {
      const text=await page.locator('#progress').innerText();
      const hints={
        ask:text.includes('Hey Lamp') && text.includes('remember my face') && text.includes(example),
        far:text.includes('closer') && text.includes('light'),
        pair:text.includes('step aside'),
        later:text.includes('skip') && text.includes('later'),
        retry:text.includes('ask again')
      };
      result[label]=hints;
      if(!hints.ask || (kind!=='direct' && !hints[kind]) || (['far','pair'].includes(kind) && !hints.retry))
        issue(label+' missing next step');
      if(await page.evaluate(()=>document.documentElement.scrollWidth>innerWidth)) issue('overflow '+label);
      if(/face (is )?saved|recognize you now/i.test(text))issue('premature claim');
      if(n===201)result[label+'Text']=text;
    };
    await check('phone',person);
    // Read what the phone asks us to say. Keep the page and the setup server
    // alive until the lamp has met us and we have come back on a new track.
    result.request=(await page.locator('#face-request').textContent()).trim().slice(1,-1);
    result.saved=read('name');
    result.initial=JSON.parse(read('meeting.json'));
    if(result.initial.face_ms || result.initial.called_ms) issue('not a new lamp');
    fs.mkdirSync(dir+'/setup',{mode:0o700});
    fs.linkSync(path('setup-done'),dir+'/setup/done');
    fs.linkSync(path('name'),dir+'/setup/name');
    fs.writeFileSync(dir+'/phone.json',JSON.stringify(result));
    const sim=spawn('python3',['-B','-I',__dirname+'/../brain-v3-acceptance/run-scene.py',
        'made-new-lamp','--seed',String(n),'--no-build','--bin',
        require('node:path').dirname(process.env.SETUP_BIN),'--root',root],
        {env:{...process.env,PHONE_FOLDER:dir},stdio:['ignore','inherit','inherit']});
    const [exit]=await once(sim,'exit');
    result.sceneExit=exit;
    if(exit!==0&&exit!==1)issue('scene exited '+exit);
    result.finished=JSON.parse(fs.readFileSync(dir+'/setup/meeting.json','utf8'));
    result.faceRecorded=!!result.finished.face_ms;
    await step('return','Your lamp is set up','connected');
    await check('return',person);
    // The home-network redirect carries the run number alone.
    await page.goto(origin+'/setup?after='+lamp.run);
    await page.getByRole('heading',{name:'Your lamp is set up',exact:true}).waitFor();
    await check('redirect','[your name]');
    if((await page.locator('#progress').innerText()).includes('my name is '+person+'.'))issue('carried name on redirect');
  } catch(e) {
    issue('aborted '+e.message.split('\n')[0].split('?')[0]);
    result.aborted=true;
  } finally {
    fs.writeFileSync(dir+'/phone-result.json',JSON.stringify(result));
    await stop();
    if(page) await page.context().close();
  }
  console.log(JSON.stringify(result));
}
(async()=>{
 const browsers = [];
 try {
  for(const engine of [process.env.PW_FALLBACK?chromium:webkit,chromium]) browsers.push(await engine.launch({executablePath:process.env['PW_'+engine.name().toUpperCase()]}));
  const [first,last,width]=process.argv.slice(2).map(Number);
  const seeds=Array.from({length:last-first+1},(_,i)=>i+first);
  if(process.env.RETRY) seeds.splice(0,seeds.length,...process.env.RETRY.split(',').map(Number));
  await Promise.all(Array.from({length:width||3},async()=>{while(seeds.length)await play(seeds.shift(),browsers)}));
 } finally {for(const b of browsers)await b.close()}
})();
