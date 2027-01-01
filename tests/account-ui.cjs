/* Test only the UI transition with an isolated in-memory IPC stub.
   No OAuth endpoints, user accounts, real Java processes or downloads. */
const {chromium}=require('playwright')
const {pathToFileURL}=require('node:url')
const {resolve}=require('node:path')
const assert=require('node:assert/strict')
async function test(){
  const browser=await chromium.launch({channel:'msedge',headless:true})
  try{
    for(const width of [1280,390]){
      const p=await browser.newPage({viewport:{width,height:820}})
      p.setDefaultTimeout(5500)
      await p.route('https://**/*',r=>r.abort())
      await p.addInitScript(()=>{
        let user=null,finish
        window.calls=[]
        window.__TAURI__={core:{invoke:async(_, {op,p})=>{
          window.calls.push([op,p])
          switch(op){
            case 'boot':return {clients:{rimba:true},clientId:crypto.randomUUID(),user}
            case 'user':return user
            case 'login':return new Promise((resolve,reject)=>{
              finish=()=>reject(new Error('Login dibatalkan.'))
              if(p.method==='browser')setTimeout(()=>{user='Test';resolve({name:user})},200)
            })
            case 'login_status':return {stage:'device',code:'TEST'}
            case 'cancel_login':finish();return null
            case 'launch':return p.instance
            case 'logout':user=null;return null
            default:throw Error('Unexpected '+op)
          }
        }}}
      })
      await p.goto(pathToFileURL(resolve('ui/index.html')).href)
      await p.locator('.play').click()
      await p.locator('[data-val=device]').click()
      await p.locator('#code').waitFor()
      await p.keyboard.press('Escape')
      await p.waitForFunction(()=>window.calls.some(([op])=>op==='cancel_login'))
      assert.equal(await p.evaluate(()=>window.calls.some(([op])=>op==='launch')),false)
      await p.locator('.play').click()
      await p.locator('[data-val=browser]').click()
      await p.waitForFunction(()=>window.calls.some(([op])=>op==='launch'))
      const launches=await p.evaluate(()=>window.calls.filter(([op])=>op==='launch'))
      assert.equal(launches.length,1)
      assert.equal(launches[0][1].client,'rimba')
      assert.equal(launches[0][1].instance.name,'Survival')
      await p.locator('.account').click()
      await p.locator('[data-act=logout]').click()
      await p.locator('.play').click()
      await p.locator('[data-val=browser]').waitFor()
      console.log('Simulasi UI '+width+' OK')
      await p.close()
    }
  }finally{await browser.close()}
}
test().catch(e=>{console.error(e);process.exitCode=1})
