const actions={
  official:openOfficial,direct:next=>directAccount(next==='play'),
  go:move,menu:()=>{if(rail.classList.contains('shown'))hideRail();else{rail.classList.add('shown');$('#shade').hidden=false;rail.querySelector('button').focus()}},
  edition:k=>{db.edition=k;save();move('home')},
  link:target=>api('link',{target}),
  close:()=>dialog.close(),
  new:()=>editor(),select:picker,account:()=>account(false),auth:method=>signIn(method),
  logout:async()=>{await api('logout');sys.user=null;dialog.close();render();note('Kamu sudah keluar.')},
  events:()=>show('Notifikasi',logRows(false)+b('go','Lihat unduhan','ArrowDownToLine','link','downloads')),
  pick:id=>{makeActive(id);if(dialog.open)dialog.close();render();note(activeItem(id).name+' dipilih.')},
  manage:id=>manage(activeItem(id)),edit:id=>editor(activeItem(id)),
  remove:id=>{
    if(busy)throw Error('Tunggu proses selesai.')
    show('Keluarkan '+activeItem(id).name+'?',`<p>Profil akan hilang dari koleksi. Semua berkas dan dunia tetap tersimpan di folder instance.</p><div class="actions end">${b('open','Buka folder','FolderOpen','',id)}${b('close','Batal')}${b('forget','Keluarkan','','danger',id)}</div>`)
  },
  forget:id=>{
    if(db.instances.length<2||busy)return
    db.instances=db.instances.filter(i=>i.id!==id);db.active=selected().id;save();dialog.close();render()
  },
  play:id=>{if(id)makeActive(id);return play()},
  open:id=>api('open',{id}),
  toggle:async value=>{
    const [id,file]=value.split('|');showFiles(await api('toggle',{id,file}),id)
  },
  view:()=>{db.view=db.view==='grid'?'list':'grid';save();render();$('.view').focus()},
  category:kind=>{Object.assign(ex,{kind,query:'',offset:0});move('explore')},
  browse:id=>{makeActive(id);actions.category(selected().loader==='vanilla'?'resourcepack':'mod')},
  install:n=>confirmInstall(n),
  confirmInstall:n=>{
    const h=hits[n]
    return work('install',{kind:ex.kind,instance:selected(),project:h.project_id},h.title,'Pemasangan selesai.')
  },
  retry:search,prev:()=>{ex.offset=Math.max(0,ex.offset-18);search();scrollTo(0,0)},next:()=>{ex.offset+=18;search();scrollTo(0,0)},
  clear:()=>{db.history=[];save();render()},
  choose:async client=>{
    sys.clients=await api('choose',{client})
    if(client==='official'&&sys.clients.official&&dialog.open)return openOfficial()
    render()
  },
  client:k=>{db.client=k;db.edition='java';save();move('home');note(clients[k]+' dipilih.')},
  upload:async()=>{
    if(!skinBytes)throw Error('Pilih berkas PNG terlebih dahulu.')
    await api('skin',{variant:$('#variant').value,bytes:skinBytes});note('Skin akun Java diperbarui.')
  }
}
document.addEventListener('click',async e=>{
  const button=e.target.closest('[data-act]')
  if(!button||button.disabled)return
  const {act,val=''}=button.dataset
  try{
    const result=actions[act](val)
    if(result?.then){button.disabled=true;await result}
  }catch(err){error(err)}finally{button.disabled=false}
})
document.addEventListener('input',e=>{
  const el=e.target
  if(el.type==='range')el.closest('label').querySelector('output').value=el.value+' '+el.dataset.unit
  if(el.id==='query'){
    searchId++;ex.query=el.value;ex.offset=0;clearTimeout(delay)
    delay=setTimeout(search,350)
  }
})
document.addEventListener('change',e=>{
  const el=e.target
  if(el.id==='target'){makeActive(el.value);ex.offset=0;render();$('#target').focus()}
  if(['png','variant'].includes(el.id))preview($('#png').files[0]).catch(error)
})
document.addEventListener('submit',e=>{
  if(e.target.id!=='prefs')return
  e.preventDefault()
  const f=new FormData(e.target),clientId=f.get('clientId').trim()
  if(clientId&&!validId(clientId))return note('Client ID harus berupa UUID.',true)
  Object.assign(db,{clientId,ram:+f.get('ram'),distance:+f.get('distance')});save();note('Pengaturan disimpan.')
})
document.addEventListener('keydown',e=>{
  if(e.key==='Escape'&&!dialog.open){hideRail();$('.mobile')?.focus()}
  if(e.key==='Tab'&&rail.classList.contains('shown')){
    const items=rail.querySelectorAll('button'),first=items[0],last=items[items.length-1]
    if(e.shiftKey&&document.activeElement===first){e.preventDefault();last.focus()}
    if(!e.shiftKey&&document.activeElement===last){e.preventDefault();first.focus()}
  }
})
async function init(){
  if(native)try{sys=await api('boot')}catch(e){error(e)}
  save();render()
}
init()
