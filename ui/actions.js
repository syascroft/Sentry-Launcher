function activeItem(id){return db.instances.find(i=>i.id===id)||selected()}
function makeActive(id){
  db.active=id;db.edition='java'
  if(!['prism','rimba'].includes(db.client))db.client='rimba'
  save()
}
function manage(i){
  show(i.name,`<div class="detail"><div class="scene art${i.art}"></div>
    <p>${currentLabel(i)}${i.build?' ('+txt(i.build)+')':''} · ${i.ram} GB · ${i.distance} chunk${i.lod?' · LOD '+i.lod:''}</p>
    <div class="actions">${b('play','Mainkan','Play','primary',i.id)}${b('edit','Edit','SquarePen','',i.id)}${small('open','FolderOpen','Buka folder',i.id)}${db.instances.length>1?small('remove','Trash2','Keluarkan dari koleksi',i.id,'danger'):''}</div>
    <div class="sectionhead"><h3>Konten terpasang</h3>${b('browse','Tambah','Plus','link',i.id)}</div>
    <div id="files"><p>Memeriksa folder…</p></div></div>`)
  if(native)api('files',{id:i.id}).then(files=>showFiles(files,i.id)).catch(error)
  else $('#files').textContent='Daftar berkas tersedia dalam aplikasi Windows.'
}
function showFiles(files,id){
  if(!$('#files'))return
  $('#files').innerHTML=files.length?files.map(f=>`<div class="file"><span title="${txt(f)}">${txt(f.split('/').pop().replace(/\.disabled$/,''))}</span>${b('toggle',f.endsWith('.disabled')?'Aktifkan':'Nonaktifkan','','link',id+'|'+f)}</div>`).join(''):'<p>Belum ada mod, resource pack, atau shader.</p>'
}
function explore(){
  const i=selected(),pack=ex.kind==='modpack'
  return `<div class="sectionhead"><h2>Jelajahi</h2>${link('modrinth','Modrinth')}</div>
    <div class="tabs">${Object.entries(categories).map(([k,v])=>b('category',v,'',k===ex.kind?'chosen':'',k)).join('')}</div>
    <div class="filterbar"><label class="search">${icon('Search')}<input type="search" aria-label="Pencarian" id="query" placeholder="Cari ${categories[ex.kind].toLowerCase()}…" value="${txt(ex.query)}" maxlength="90"></label>
    ${pack?'':`<select id="target" aria-label="Instance tujuan">${db.instances.map(j=>opt(j.id,j.name+' · '+loaders[j.loader]+' '+j.version,j.id===i.id)).join('')}</select>`}</div>
    <p class="sub">${({mod:i.loader==='vanilla'?'Pilih instance dengan mod loader untuk memasang mod.':'Hasil difilter berdasarkan versi game dan loader yang aktif.',modpack:'Setiap modpack membuat instance baru sesuai versi game dan loader di dalam paket.',shader:'Gunakan Iris atau pemuat shader yang kompatibel, lalu aktifkan shader di dalam game.',texture:'Tekstur Java dipasang sebagai resource pack. Aktifkan melalui menu Resource Packs di dalam game.',resourcepack:'Aktifkan paket yang dipasang melalui menu Resource Packs di dalam game.'})[ex.kind]}</p>
    <div id="results" aria-live="polite"></div>`
}
let hits=[],delay
async function search(){
  const id=++searchId,el=$('#results'),i=selected()
  if(!el)return
  el.innerHTML=`<div class="empty">${icon('LoaderCircle')}Mencari di Modrinth…</div>`
  try{
    const data=await api('search',{...ex,version:ex.kind==='modpack'?'':i.version,loader:ex.kind==='mod'?i.loader:''})
    if(id!==searchId)return
    hits=data.hits
    el.innerHTML=hits.length?`<div class="results">${hits.map((h,n)=>{
      const url=/^https:\/\/cdn(-raw)?\.modrinth\.com\//.test(h.icon_url)?h.icon_url:''
      return `<article class="result"><div class="resulthead">${url?`<img loading="lazy" src="${txt(url)}" alt="">`:sprite(ex.kind)}<div><h3>${txt(h.title)}</h3><small>${txt(h.author)} · ${fmt(h.downloads)} unduhan</small></div></div><p>${txt(h.description)}</p>${b('install','Pasang','Download','new',n)}</article>`
    }).join('')}</div><div class="actions pager">${ex.offset?b('prev','Kembali','ChevronLeft'):''}<span>${1+ex.offset/18} / ${Math.ceil(data.total_hits/18)}</span>${data.total_hits>ex.offset+18?b('next','Lanjut','ChevronRight'):''}</div>`:`<div class="empty">Tidak ada hasil yang sesuai. Coba nama atau versi lain.</div>`
  }catch(e){
    if(id===searchId)el.innerHTML=`<div class="empty"><p>Modrinth tidak dapat dijangkau. Periksa jaringan dan coba lagi.</p>${b('retry','Coba lagi','RefreshCw')}</div>`
  }
}
function confirmInstall(n){
  const h=hits[n],i=selected()
  if(ex.kind==='mod'&&i.loader==='vanilla')return show('Mod loader diperlukan',`<p>Mod tidak dapat berjalan di Vanilla. Pilih instance lain atau buat instance dengan loader.</p>${b('new','Buat instance','Plus','primary')}`)
  show('Pasang '+h.title+'?',`<p>${ex.kind==='modpack'?'Modpack dan berkas wajib akan diunduh ke instance baru.':'Tujuan pemasangan di '+txt(i.name)+' · '+currentLabel(i)+'.'} ${ex.kind==='mod'?'Dependensi wajib dari Modrinth juga akan dipasang.':''}</p>
    <p>Unduh hanya proyek yang kamu percaya. Mod dapat menjalankan kode di komputer saat game dibuka.</p>
    <div class="actions end">${b('close','Batal')}${b('confirmInstall','Pasang','Download','primary',n)}</div>`)
}
function logRows(all=true){
  const items=db.history.slice(0,all?50:4)
  return `${busy?`<div class="file">${icon('LoaderCircle')}<span id="job">${txt(busy)}</span></div>`:''}
    ${items.length?items.map(item=>`<div class="file log">${icon(item.ok?'CircleCheck':'CircleAlert')}<div><b>${txt(item.label)}</b><small>${txt(item.message)}</small></div><small>${txt(item.time)}</small></div>`).join(''):busy?'':'<div class="empty">Belum ada aktivitas.</div>'}`
}
function downloads(){
  return `<div class="sectionhead"><h2>Unduhan dan aktivitas</h2>${db.history.length?b('clear','Hapus riwayat','','link'):''}</div>${logRows()}`
}
async function work(op,data,label,message){
  if(busy)return note('Tunggu hingga proses sebelumnya selesai.',true)
  if(dialog.open)dialog.close()
  busy=label
  const startPage=page
  render()
  const tick=setInterval(async()=>{
    if(native){
      const info=await api('status').catch(()=>'')
      if(info&&$('#job'))$('#job').textContent=info
      if(info&&$('#taskdesc'))$('#taskdesc').textContent=info
    }
  },600)
  const task=document.createElement('div')
  task.id='task'
  task.innerHTML=`${icon('LoaderCircle')}<span id="taskdesc">${txt(label)}</span>${b('go','Lihat','','link','downloads')}`
  document.body.append(task)
  let ok=false
  try{
    const result=await api(op,data)
    if(result?.instance){
      db.instances.unshift(result.instance);makeActive(result.instance.id)
      if(page===startPage)page='library'
    }
    if(result?.id&&result?.build){
      const item=db.instances.find(i=>i.id===result.id)
      if(item)item.build=result.build
    }
    if(result?.count)message+=' '+result.count+' berkas dipasang.'
    ok=true
  }catch(e){
    message=e.message||String(e)
    if(message.includes('Masuk kembali'))sys.user=null
  }finally{
    busy='';clearInterval(tick);task.remove()
    db.history.unshift({ok,label,message,time:new Date().toLocaleString('id-ID',{dateStyle:'short',timeStyle:'short'})})
    db.history=db.history.slice(0,50)
    save();render();note(message,!ok)
  }
}
function officialSetup(){
  show('Pasang Minecraft Launcher',`<div class="fieldgroup">
    <p>Unduh launcher resmi untuk Windows, lalu jalankan pemasangnya. Setelah selesai, klik <strong>Periksa dan buka</strong> untuk masuk dengan akun Microsoft di Minecraft Launcher.</p>
    ${b('link','Unduh dari Minecraft.net','ExternalLink','primary','official')}
    ${b('official','Periksa dan buka','RefreshCw')}
    <small>Launcher resmi menggunakan profil dan modnya sendiri.</small>
    ${b('choose','Pilih berkas EXE yang sudah terpasang','FolderOpen','link','official')}
  </div>`,'officialSetup')
}
async function openOfficial(){
  if(native)sys.clients=await api('clients')
  if(!sys.clients.official){
    if(dialog.open&&dialog.classList.contains('officialSetup'))
      return note('Launcher belum terdeteksi. Selesaikan instalasi atau pilih berkas EXE.',true)
    return officialSetup()
  }
  db.client='official';db.edition='java';save()
  move('home')
  return work('client',{client:'official'},clients.official,'Permintaan membuka Minecraft Launcher dikirim ke Windows.')
}
async function play(){
  if(!edition()){
    if(!sys.clients.bedrock)return show('Minecraft for Windows',`<p>Bedrock belum terdeteksi. Pasang dari Microsoft Store atau Minecraft Launcher.</p>${link('bedrock','Dapatkan Minecraft')}</p>`)
    return work('client',{client:'bedrock'},'Bedrock Edition','Permintaan dikirim ke Windows.')
  }
  const client=db.client
  if(client==='official')return openOfficial()
  if(client==='rimba'){
    if(native)sys.user=await api('user')
    if(!sys.user)return account(true)
  }
  if(client!=='rimba'&&!sys.clients[client])return move('clients')
  const external=!['rimba','prism'].includes(client)
  return work('launch',{instance:selected(),client},external?clients[client]:selected().name,external?'Klien dibuka.':client==='prism'?'Instance dikirim ke Prism.':'Proses Java aktif. Tunggu menu Minecraft terbuka.')
}
function clientsPage(){
  return `<h2>Klien game</h2><p class="sub">Sentry dan Prism dapat menjalankan instance koleksi. Klien lain membuka aplikasi masing-masing dengan profil dan modnya sendiri.</p>
    <div class="rows">${Object.entries(clients).map(([k,v])=>{
      const local=k==='rimba'||sys.clients[k],active=k===db.client
      const hint={rimba:'Login Microsoft langsung dengan Client ID Sentry.',prism:'Masuk Microsoft di Prism. Profil Prism disimpan terpisah di folder Sentry.',official:'Launcher resmi untuk Minecraft Java dan Bedrock.',feather:'Instalasi lama Feather. Versi baru tersedia sebagai Dawn.'}[k]||'Klien eksternal untuk Minecraft Java.'
      return `<div class="client"><div><h3>${v}</h3><p>${hint}</p></div><div class="actions">
        ${k!=='rimba'?small('choose','FolderOpen','Pilih EXE '+v,k):''}
        ${local?b('client',active?'Dipilih':'Pilih',active?'Check':'',active?'new':'',k):link(k,'Unduh')}</div></div>`
    }).join('')}</div>`
}
function settings(){
  return `<h2>Pengaturan</h2><form id="prefs" class="panel">
    <h3>Default instance baru</h3>${fields(db)}
    <h3>Login Microsoft di Sentry</h3>
    <label>Client ID publik<input name="clientId" maxlength="36" value="${txt(db.clientId||sys.clientId)}" placeholder="xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx" autocomplete="off"></label>
    <small>Gunakan ID aplikasi publik yang disetujui untuk layanan Minecraft Java. Untuk login browser, gunakan pengalihan http://localhost di aplikasi desktop Microsoft Entra. Jangan masukkan kata sandi atau client secret.</small>
    <div class="actions">${link('help','Panduan API Minecraft')}${b('go','Klien game','Gamepad2','link','clients')}</div>
    <div class="actions end"><button class="primary">Simpan</button></div></form>
    <div class="panel"><h3>Penyimpanan</h3><p>${txt(sys.path||'Folder data tersedia di aplikasi Windows.')}</p>${b('open','Buka folder','FolderOpen')}</div>`
}
function help(){
  return `<h2>Bantuan</h2><div class="panel">
    <h3>Memulai Minecraft Java</h3><p>Tekan Mainkan lalu pilih Minecraft Launcher untuk masuk melalui aplikasi resmi. Pilih versi dan tekan Play di sana. Untuk menjalankan instance koleksi, pilih Sentry di Klien game dan gunakan login langsung setelah akses API Sentry aktif.</p>
    <h3>Mod dan modpack</h3><p>Di Jelajahi, pilih tujuan dan tekan Pasang. Modpack membuat instance baru. Gunakan menu tiga titik pada kartu untuk mengatur RAM, membuka folder, dan menonaktifkan berkas. Tutup game sebelum mengubah konten.</p>
    <h3>Jarak hingga 100 chunk</h3><p>Di Edit instance, aktifkan Distant Horizons untuk versi yang didukung. LOD menyederhanakan medan jauh. Hasil bergantung pada perangkat, wilayah yang telah dijelajahi, dan server. Mulailah dari 8–12 chunk penuh.</p>
    <h3>Bedrock</h3><p>Pilih Bedrock Edition untuk membuka game Windows. Add-on, skin, dan tekstur diatur di dalam game. Mod Java tidak kompatibel dengan Bedrock.</p>
    <small>Sentry adalah launcher komunitas independen. Tidak berafiliasi dengan Mojang atau Microsoft. Menggunakan Modrinth, Lyceris, Tauri, Lucide dan Instrument Sans.</small></div>`
}
function skin(){
  return `<h2>Skin Java</h2><p class="sub">Unggah skin untuk akun dengan profil Minecraft Java yang aktif. Untuk Bedrock, gunakan Ruang Ganti di dalam game.</p>
    <div class="panel skin">
      <div id="preview">${icon('Shirt',92)}</div>
      <div class="fieldgroup"><h3>Ganti skin</h3><label>PNG 64 × 64 atau 64 × 32, maksimal 1 MB<input type="file" accept="image/png" id="png"></label>
      <label>Model<select id="variant"><option value="classic">Classic · lengan lebar</option><option value="slim">Slim · lengan ramping</option></select></label>
      ${sys.user?b('upload','Terapkan skin','Upload','primary'):msButton()}
      ${link('skin','Ganti di Minecraft.net')}</div>
    </div>`
}
async function preview(file){
  if(!file)return
  skinBytes=null
  if(file.type!=='image/png'||file.size>1048576)throw Error('Pilih PNG maksimal 1 MB.')
  const img=await createImageBitmap(file)
  if(img.width!==64||![32,64].includes(img.height))throw Error('Ukuran harus 64 × 64 atau 64 × 32.')
  const canvas=document.createElement('canvas'),ctx=canvas.getContext('2d')
  canvas.width=16;canvas.height=32
  const slim=$('#variant').value==='slim',w=slim?3:4
  const draw=(x,y,width,height,a,b)=>ctx.drawImage(img,x,y,width,height,a,b,width,height)
  draw(8,8,8,8,4,0);draw(40,8,8,8,4,0);draw(20,20,8,12,4,8)
  draw(44,20,w,12,4-w,8);draw(img.height===64?36:44,img.height===64?52:20,w,12,12,8)
  draw(4,20,4,12,4,20);draw(img.height===64?20:4,img.height===64?52:20,4,12,8,20)
  if(img.height===64){
    draw(20,36,8,12,4,8);draw(44,36,w,12,4-w,8);draw(52,52,w,12,12,8)
    draw(4,36,4,12,4,20);draw(4,52,4,12,8,20)
  }
  img.close()
  $('#preview').replaceChildren(canvas)
  skinBytes=Array.from(new Uint8Array(await file.arrayBuffer()))
}
