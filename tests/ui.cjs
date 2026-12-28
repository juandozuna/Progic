// Run with Playwright installed. Route only local UI files, without a web server.
// This checks webview interactions. Native file and audio operations have Rust tests.
const {chromium,webkit}=require('playwright')
const assert=require('node:assert/strict')
const path=require('node:path')
async function test(type){
  const browser=await type.launch({headless:true})
  try{
    const page=await browser.newPage({viewport:{width:1440,height:900},deviceScaleFactor:1})
    page.setDefaultTimeout(2500)
    const errors=[]
    page.on('pageerror',e=>errors.push(e.message))
    await page.route('https://studio.test/**',r=>r.fulfill({path:path.join(__dirname,'../ui',new URL(r.request().url()).pathname)}))
    await page.addInitScript(()=>{
      let p,beat=0,playing=false
      window.__TAURI__={core:{invoke:async(cmd,a)=>{
        if(cmd==='audio'){
          if(a.action==='play'){playing=true;beat=a.beat}
          if(a.action==='stop')playing=false
          if(a.action==='status')return {playing,beat:beat+=.1,master:[],levels:[]}
        }
        if(cmd==='file_action'){
          if(a.action==='save'){p=JSON.parse(JSON.stringify(a.project));return true}
          if(a.action==='open')return {project:p,assets:{}}
        }
      }}}
    })
    await page.goto('https://studio.test/index.html')
    await page.waitForSelector('.pg-clip')
    const count=()=>page.locator('.pg-clip').count()
    const click=id=>page.locator('[data-act="'+id+'"]:visible').first().click()
    const before=await count()
    assert(before>12)
    assert(await page.locator('.pg-note').count()>2)
    await click('duplicate');assert.equal(await count(),before+1)
    await click('undo');assert.equal(await count(),before)
    await click('mixer');assert.equal(await page.locator('.strip').count(),8)
    await page.locator('[data-mix="solo"]').first().click()
    assert(await page.locator('.pg-row.quiet').count()>0)
    await click('play');await page.waitForFunction(()=>document.querySelector('#clock').textContent!=='00:00.00')
    await click('stop')
    await page.keyboard.press('Control+s')
    await page.waitForFunction(()=>document.querySelector('#status').textContent.includes('saved'))
    await page.keyboard.press('Control+n')
    await page.waitForFunction(()=>document.querySelector('#title').value==='Untitled')
    assert.equal(await count(),0)
    await click('add');await page.locator('button[value="drums"]').click()
    await page.waitForSelector('#arrange [data-track="1"]')
    await click('record');await page.keyboard.press('a');await click('stop')
    assert.equal(await count(),1)
    await page.keyboard.press('Control+o')
    await page.locator('#modal .primary').click()
    await page.waitForSelector('#arrange [data-track="6"]')
    assert.equal(await count(),before)
    for(const width of [960,1100,1440]){
      await page.setViewportSize({width,height:650})
      assert(await page.evaluate(()=>document.querySelector('.bounce').getBoundingClientRect().right<=innerWidth))
    }
    assert.deepEqual(errors,[])
    console.log(type.name(),'passed')
  }finally{await browser.close()}
}
(async()=>{for(const type of [webkit,chromium])await test(type)})().catch(e=>{console.error(e);process.exitCode=1})
