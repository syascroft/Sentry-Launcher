'use strict'
const $=s=>document.querySelector(s)
const root=$('main'),rail=$('#rail'),dialog=$('dialog')
const native=window.__TAURI__?.core
const txt=value=>String(value??'').replace(/[&<>"']/g,ch=>({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;',"'":'&#39;'}[ch]))
const loaders={fabric:"Fabric",forge:"Forge",neoforge:"NeoForge",quilt:"Quilt",vanilla:"Vanilla"}
const categories={mod:"Mod",modpack:"Modpack",resourcepack:"Resource Pack",shader:"Shader",texture:"Tekstur"}
const clients={rimba:"Sentry",prism:"Prism Launcher",official:"Minecraft Launcher",lunar:"Lunar Client",feather:"Feather Client",dawn:"Dawn"}
const nav={home:['House','Beranda'],explore:['Compass','Jelajahi'],library:['LibraryBig','Koleksi'],downloads:['ArrowDownToLine','Unduhan'],skin:['Shirt','Skin'],clients:['Gamepad2','Klien game'],settings:['Settings','Pengaturan'],help:['CircleHelp','Bantuan']}
const examples=[['Survival','fabric','1.21.1'],['Cherry Grove','vanilla','1.21.4'],['Frostbound','neoforge','1.21.1']]
const defaults={instances:examples.map(([name,loader,version],art)=>({id:crypto.randomUUID(),name,version,loader,art,build:'',ram:4,distance:12,lod:0})),edition:'java',client:'rimba',view:'grid',clientId:'',history:[],ram:4,distance:12}
let db
try{db={...defaults,...JSON.parse(localStorage.getItem('rimba:1')||'{}')}}catch{db=defaults}
const selected=()=>db.instances.find(i=>i.id===db.active)||db.instances[0]
const save=()=>localStorage.setItem('rimba:1',JSON.stringify(db))
const fmt=n=>new Intl.NumberFormat('id-ID',{notation:'compact',maximumFractionDigits:1}).format(n)
const ex={kind:'mod',query:'',offset:0,filter:true}
let page='home',sys={clients:{},user:null},timer,busy='',key=0,searchId=0,skinBytes
let versions=['1.21.11','1.21.8','1.21.5','1.21.4','1.21.1','1.21','1.20.6','1.20.4','1.20.1','1.19.4','1.19.2','1.18.2','1.17.1','1.16.5','1.12.2','1.8.9'].map(x=>[x,'release'])
const links={entra:'https://entra.microsoft.com/#view/Microsoft_AAD_RegisteredApps/ApplicationsListBlade',register:'https://learn.microsoft.com/en-us/entra/identity-platform/quickstart-register-app',minecraft:'https://www.minecraft.net/login',skin:'https://www.minecraft.net/msaprofile/mygames/editskin',prism:'https://prismlauncher.org/download/windows/',market:'https://www.minecraft.net/marketplace',lunar:'https://www.lunarclient.com/download',dawn:'https://dawn.gg/',feather:'https://feathermc.com/',official:'https://www.minecraft.net/download',bedrock:'https://www.minecraft.net/download',help:'https://help.minecraft.net/hc/en-us/articles/16254801392141',modrinth:'https://modrinth.com/'}
async function api(op,p={}){
  if(native)return native.invoke('request',{op,p})
  if(op==='link'&&links[p.target])return window.open(links[p.target],'_blank','noopener')
  if(op==='versions'){
    const res=await fetch('https://piston-meta.mojang.com/mc/game/version_manifest_v2.json')
    return (await res.json()).versions.filter(v=>['release','snapshot'].includes(v.type)).map(v=>[v.id,v.type])
  }
  if(op==='search'){
    const facets=[['project_type:'+(p.kind==='texture'?'resourcepack':p.kind)]]
    if(p.version)facets.push(['versions:'+p.version])
    if(p.loader&&p.loader!=='vanilla'&&p.kind==='mod')facets.push(['categories:'+p.loader])
    const params=new URLSearchParams({query:p.query||(p.kind==='texture'?'texture':''),facets:JSON.stringify(facets),index:'downloads',limit:18,offset:p.offset})
    const r=await fetch('https://api.modrinth.com/v2/search?'+params)
    if(!r.ok)throw Error('Modrinth tidak dapat diakses.')
    return r.json()
  }
  throw Error('Buka Sentry Launcher.exe di Windows untuk menjalankan tindakan ini.')
}
function note(message,bad=false){
  clearTimeout(timer)
  const el=$('#notice')
  el.hidden=false;el.className=bad?'bad':''
  el.innerHTML=icon(bad?'CircleAlert':'CircleCheck')+`<span>${txt(message)}</span>`
  if(dialog.open)dialog.append(el);else document.body.append(el)
  timer=setTimeout(()=>{el.hidden=true},bad?7200:3500)
}
function error(e){note(e.message||String(e),true)}
function b(action,label,ico='',cls='',value='',title=''){
  return `<button type="button" class="${cls}" data-act="${action}" data-val="${txt(value)}" ${title?`aria-label="${txt(title)}" title="${txt(title)}"`:''}>${ico?icon(ico):''}${label}</button>`
}
const small=(action,ico,title,value='',cls='')=>b(action,'',ico,'square '+cls,value,title)
const link=(target,title)=>b('link',title+icon('ArrowUpRight',17),'','link',target)
const msButton=()=>b('account',sys.user?txt(sys.user):sprite('microsoft')+'Masuk Microsoft',sys.user?'UserRound':'','account')
const currentLabel=i=>`${loaders[i.loader]} <span class="dot">•</span> ${txt(i.version)}`
const edition=()=>db.edition==='java'
const ticks=(flag)=>flag?'checked':''
const opt=(value,label,flag)=>`<option value="${txt(value)}" ${flag?'selected':''}>${txt(label)}</option>`
function move(to){
  if(dialog.open)dialog.close()
  hideRail()
  if(to!==page){page=to;window.scrollTo(0,0)}
  render();root.focus({preventScroll:true})
}
function hideRail(){rail.classList.remove('shown');$('#shade').hidden=true}
function shell(){
  function navItem(k){
    const [i,label]=nav[k]
    return `<button data-act="go" data-val="${k}" ${k===page?'aria-current="page"':''}>${icon(i,21)}<span>${label}</span>${k==='downloads'&&busy?'<i class="busy"></i>':''}</button>`
  }
  rail.innerHTML=`<div class="brand"><img src="assets/sentry.png" alt=""><span>Sentry<small>Launcher</small></span></div>
    <nav aria-label="Utama">${['home','explore','library','downloads'].map(navItem).join('')}</nav>
    <div class="line"></div><nav aria-label="Personalisasi">${navItem('skin')}${navItem('clients')}</nav>
    <nav class="foot" aria-label="Lainnya">${navItem('help')}${navItem('settings')}</nav>
    <div class="version"><span>Sentry Launcher</span><span>v0.2.2</span></div>`
  $('header').innerHTML=`${small('menu','Menu','Menu','','mobile')}
    <div class="editions" role="group" aria-label="Edisi Minecraft">
      <button data-act="edition" data-val="java" aria-pressed="${edition()}">${sprite('vanilla')}<span>Java<span class="wide"> Edition</span></span></button>
      <button data-act="edition" data-val="bedrock" aria-pressed="${!edition()}">${sprite('bedrock')}<span>Bedrock<span class="wide"> Edition</span></span></button>
    </div><div class="headright">${small('events','Bell','Notifikasi','','bell'+(busy?' working':''))}${msButton()}</div>`
}
function render(){
  key++;searchId++
  shell()
  root.innerHTML=({home,explore,library,downloads,skin,clientsPage,settings,help,clients:clientsPage})[page]()
  if(page==='explore')search()
  if(page==='skin')skinBytes=null
}
function show(title,body,cls=''){
  if(dialog.open)dialog.close()
  const toast=$('#notice')
  if(toast)document.body.append(toast)
  dialog.className=cls
  dialog.innerHTML=`<div class="dialogtitle"><h2 id="dlg-title">${txt(title)}</h2>${small('close','X','Tutup')}</div>${body}`
  dialog.showModal()
  const el=dialog.querySelector('[autofocus]');if(el)el.focus()
}
dialog.addEventListener('close',()=>{
  if(dialog.open)return
  stopSignIn()
  if(dialog.contains($('#notice')))document.body.append($('#notice'))
})
dialog.addEventListener('click',e=>{
  if(e.target!==dialog)return
  const r=dialog.getBoundingClientRect()
  if(e.clientX<r.left||e.clientX>r.right||e.clientY<r.top||e.clientY>r.bottom)dialog.close()
})
function hero(){
  const i=selected(),java=edition(),isDirect=['rimba','prism'].includes(db.client)
  return `<section class="hero ${java?'':'bedrock'}">
    <div class="heroText"><h1 aria-label="Minecraft ${java?'Java':'Bedrock'} Edition">${wordmark()}<span>${java?'Java':'Bedrock'} Edition</span></h1>
    <div class="playrow">${b('play',busy?'Memproses':'Mainkan',busy?'LoaderCircle':'Play','primary play')}
    ${java?b('select',`${isDirect&&i?sprite(i.loader):icon('Gamepad2')}<span>${isDirect&&i?txt(i.name):txt(clients[db.client])}</span>${icon('ChevronDown',17)}`,'','picker','','Pilih instance atau klien'):''}
    </div></div>
    ${java?b('go',`${txt(clients[db.client])}${icon('ChevronDown',15)}`,'Gamepad2','clientchip','clients','Pilih klien game'):''}
    </section>`
}
function profileCard(i){
  const active=i.id===selected()?.id
  return `<article class="instance ${active?'active':''}">
    <button type="button" class="cardbody" data-act="pick" data-val="${i.id}" aria-pressed="${active}">
      <div class="scene art${i.art}">${active?`<span class="selected">${icon('Check',16)}</span>`:''}</div>
      <div class="meta">${sprite(i.loader)}<div><strong>${txt(i.name)}</strong><p>${currentLabel(i)}</p></div></div>
    </button>
    ${small('manage','Ellipsis','Kelola '+i.name,i.id,'more')}
  </article>`
}
function instanceSection(all=false){
  const visible=all?db.instances:db.instances.slice(0,3)
  if(!all&&!visible.includes(selected()))visible[2]=selected()
  return `<section><div class="sectionhead"><h2>${all?'Koleksi':'Instance saya'}</h2><div class="actions">
    ${!all&&db.instances.length>3?b('go','Semua ('+db.instances.length+')','','link','library'):''}
    ${small('view',db.view==='grid'?'List':'LayoutGrid',db.view==='grid'?'Tampilkan daftar':'Tampilkan kisi','','view')}
    ${b('new','Buat instance','Plus','new')}</div></div>
    <div class="instances ${db.view}">${visible.map(profileCard).join('')}</div></section>`
}
function shortcuts(){
  return `<section><div class="sectionhead"><h2>Jelajahi konten</h2>${b('go','Lihat semua'+icon('ChevronRight',17),'','link','explore')}</div>
   <div class="categories">${Object.entries(categories).map(([k,v])=>b('category',sprite(k)+v,'','category',k)).join('')}</div></section>`
}
function home(){
  return hero()+(edition()?instanceSection()+shortcuts():`<section><h2>Minecraft for Windows</h2>
    <div class="panel"><p>${sys.clients.bedrock?'Jalankan Bedrock melalui instalasi Windows yang terdeteksi.':'Bedrock belum terdeteksi. Pasang Minecraft for Windows terlebih dahulu.'} Versi, akun Microsoft, dan skin dikelola di dalam game. Gunakan Marketplace untuk add-on dan tekstur Bedrock.</p>
    <div class="actions">${link('market','Marketplace')}${link('bedrock','Unduh Minecraft')}</div></div></section>`)
}
function library(){return instanceSection(true)+shortcuts()}
function picker(){
  show('Pilih instance',`<div class="rows">${db.instances.map(i=>b('pick',`${sprite(i.loader)}<span>${txt(i.name)}<small>${currentLabel(i)}</small></span>${i.id===selected().id?icon('Check'):''}`,'','row',i.id)).join('')}</div><div class="actions end">${b('go','Klien game','Gamepad2','','clients')}${b('new','Buat instance','Plus','primary')}</div>`)
}
function fields(i){
  return `<label class="range"><span>Alokasi RAM <output>${i.ram} GB</output></span><input type="range" min="1" max="32" name="ram" value="${i.ram}" data-unit="GB"></label>
    <label class="range"><span>Jarak render penuh <output>${i.distance} chunk</output></span><input type="range" min="2" max="32" name="distance" value="${i.distance}" data-unit="chunk"></label>`
}
function editor(existing){
  const i=existing||{name:'',loader:'fabric',version:'1.21.1',art:db.instances.length%3,lod:0,build:'',ram:db.ram,distance:db.distance}
  show(existing?'Edit instance':'Buat instance',`<form id="editor" data-id="${i.id||''}">
    <label>Nama instance<input name="name" required maxlength="48" placeholder="Misalnya, Dunia Baru" value="${txt(i.name)}" autofocus></label>
    <fieldset><legend>Mod loader</legend><div class="loaders">${Object.entries(loaders).map(([k,v])=>`<label><input type="radio" name="loader" value="${k}" ${ticks(i.loader===k)} ${existing?'disabled':''}><span>${sprite(k)}${v}</span></label>`).join('')}</div></fieldset>
    <div class="split"><label>Versi Minecraft<select name="version" ${existing?'disabled':''}>${opt(i.version,i.version,true)}</select></label>
    ${existing?`<label>Versi loader<input disabled value="${txt(i.loader==='vanilla'?'Tanpa loader':i.build||'Otomatis')}"></label>`:`<label>Versi loader<select name="build"><option value="">Otomatis</option></select></label>`}</div>
    ${existing?'':'<label class="toggle snap"><input type="checkbox" name="snapshots"> Sertakan snapshot</label>'}
    <small class="hint" id="verhint">${existing?'Buat instance baru untuk mengubah loader atau versi game.':'Memeriksa daftar versi Mojang…'}</small>
    <fieldset><legend>Sampul</legend><div class="covers">${['Lembah','Sakura','Salju'].map((label,k)=>`<label><input aria-label="${label}" name="art" type="radio" value="${k}" ${ticks(i.art===k)}><span class="scene art${k}"></span></label>`).join('')}</div></fieldset>
    <details ${existing?'open':''}><summary>Performa dan jarak render</summary><div class="fieldgroup">${fields(i)}
      <label class="toggle"><input name="dh" type="checkbox" ${ticks(i.lod)}> Distant Horizons</label>
      <label class="range" id="lodrange" ${i.lod?'':'hidden'}><span>Jarak LOD <output>${i.lod||100} chunk</output></span><input type="range" min="32" max="100" name="lod" value="${i.lod||100}" data-unit="chunk"></label>
      <small>Menampilkan medan jauh dengan detail lebih rendah, hingga 100 chunk. Mod diunduh saat bermain jika tersedia untuk versi Fabric, Forge, atau NeoForge ini.</small>
    </div></details>
    <div class="actions end">${b('close','Batal')}<button class="primary">${existing?'Simpan':'Buat instance'}</button></div>
  </form>`,'edit')
  const form=$('#editor'),select=form.elements.version
  let buildRequest=0
  async function loadBuilds(){
    if(existing)return
    const field=form.elements.build,loader=form.elements.loader.value
    const request=++buildRequest
    field.disabled=loader==='vanilla'
    field.innerHTML=opt('',field.disabled?'Tanpa loader':'Otomatis',true)
    if(field.disabled||!native)return
    try{
      const list=await api('builds',{loader,version:select.value})
      if(request!==buildRequest||!form.isConnected)return
      field.innerHTML=opt('',list.length?'Otomatis · '+list[0]:'Tidak tersedia',true)+list.map(v=>opt(v,v,false)).join('')
      field.setCustomValidity(list.length?'':'Tidak ada loader untuk versi ini. Pilih versi game lain.')
    }catch{
      if(request===buildRequest)field.innerHTML=opt('','Otomatis saat main',true)
    }
  }
  const update=()=>{
    const chosen=select.value
    const list=versions.filter(([v,t])=>t==='release'||form.elements.snapshots.checked||i.version===v)
    select.innerHTML=list.map(([v,t])=>opt(v,v+(t==='snapshot'?' · snapshot':''),v===chosen)).join('')
  }
  const adjust=()=>{
    const dh=form.elements.dh
    dh.disabled=!['fabric','forge','neoforge'].includes(form.elements.loader.value)
    if(dh.disabled)dh.checked=false
    $('#lodrange').hidden=!dh.checked
  }
  adjust()
  form.onchange=e=>{
    if(e.target.name==='snapshots')update()
    if(['loader','version','snapshots'].includes(e.target.name)){
      form.elements.build.setCustomValidity('')
      loadBuilds()
    }
    adjust()
  }
  if(!existing){
    update();loadBuilds()
    api('versions').then(v=>{
      if(!v.length)throw Error()
      versions=v
      if(!form.isConnected)return
      update();$('#verhint').textContent='Dengan opsi Otomatis, Sentry memilih versi loader saat pertama dimainkan.'
    }).catch(()=>{if(form.isConnected)$('#verhint').textContent='Daftar lokal digunakan karena Mojang tidak dapat dijangkau.'})
  }
  form.onsubmit=e=>{
    e.preventDefault()
    const data=new FormData(form),name=data.get('name').trim()
    if(!name){form.elements.name.focus();return note('Isi nama instance.',true)}
    const item={...i,id:i.id||crypto.randomUUID(),name,art:+data.get('art'),loader:data.get('loader')||i.loader,version:data.get('version')||i.version,ram:+data.get('ram'),distance:+data.get('distance'),lod:data.has('dh')?+data.get('lod'):0}
    if(!existing)item.build=data.get('build')||''
    if(existing)Object.assign(existing,item)
    else db.instances.unshift(item)
    db.active=item.id;db.edition='java'
    if(!['rimba','prism'].includes(db.client))db.client='rimba'
    save();move(page==='library'?page:'home');note(existing?'Perubahan disimpan.':'Instance '+name+' dibuat.')
  }
}
