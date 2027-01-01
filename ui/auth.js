let liveLogin=null
const validId=id=>/^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i.test(id)&&!/^0{8}-0{4}-0{4}-0{4}-0{12}$/.test(id)

function stopSignIn(){
  const attempt=liveLogin
  if(!attempt)return
  liveLogin=null
  clearInterval(attempt.timer)
  api('cancel_login',{attempt:attempt.id}).catch(()=>{})
}
function account(launch=false){
  if(sys.user)return show(sys.user,`<p>Akun Minecraft Java aktif untuk sesi ini.</p><div class="actions">${b('go','Ganti skin','Shirt','primary','skin')}${b('logout','Keluar','LogOut')}</div>`)
  const id=db.clientId||sys.clientId||''
  const auto=launch===true
  if(!id&&native){
    return show('Main lewat Minecraft Launcher',`<div class="fieldgroup">
      <p>Masuk dengan akun Microsoft di launcher resmi, lalu pilih versi dan tekan <strong>Play</strong>.</p>
      ${b('official',sys.clients.official?'Buka Minecraft Launcher':'Pasang Minecraft Launcher','Gamepad2','primary')}
      <small>Launcher resmi memakai profil dan modnya sendiri. Untuk memainkan instance Sentry, login langsung memerlukan persetujuan API Minecraft.</small>
      ${b('direct','Atur login langsung Sentry','Settings','link',auto?'play':'account')}
    </div>`,'authDialog')
  }
  directAccount(auto,id)
}
function directAccount(auto,id=''){
  show('Masuk Microsoft',`<div id="sign" class="fieldgroup" data-next="${auto?selected().id:''}">
    <p>${auto?'Setelah masuk, Sentry akan menjalankan <strong>'+txt(selected().name)+'</strong> dengan akun Java milikmu.':'Gunakan akun Microsoft yang memiliki profil Minecraft Java.'} Masukkan kata sandi hanya di halaman resmi Microsoft.</p>
    <details ${id?'':'open'} class="setup">
      <summary>${id?'Konfigurasi aplikasi':'Siapkan login Sentry'}</summary>
      <div class="fieldgroup">
        <label>Client ID publik Sentry<input id="appid" value="${txt(id)}" placeholder="xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx" maxlength="36" spellcheck="false" autocomplete="off" ${id?'':'autofocus'}></label>
        <small>${id?'Gunakan ID aplikasi Sentry yang telah disetujui.':'Versi ini belum memiliki ID aplikasi. Pengembang perlu mendaftarkan Sentry di Microsoft Entra dan mengajukan akses API Minecraft Java.'} Jangan masukkan email, kata sandi, atau client secret di sini.</small>
        <div class="actions">${link('entra','Microsoft Entra')}${link('help','Akses API Minecraft')}</div>
      </div>
    </details>
    <div id="signError" role="alert" hidden></div>
    <div class="signButtons">
      ${b('auth',sprite('microsoft')+'Lanjutkan ke Microsoft','','primary','browser')}
      ${b('auth','Gunakan kode perangkat','','','device')}
    </div>
    <div id="signProgress" aria-live="polite" hidden></div>
  </div>`,'authDialog')
  const input=$('#appid')
  input.addEventListener('keydown',e=>{if(e.key==='Enter'){e.preventDefault();signIn('browser').catch(error)}})
}
const stages={
  starting:'Menghubungi Microsoft…',
  browser:'Selesaikan login di browser. Sentry akan melanjutkan secara otomatis.',
  verify:'Memverifikasi izin Microsoft…',
  xbox:'Memeriksa profil Xbox…',
  minecraft:'Menghubungi layanan Minecraft…',
  profile:'Memeriksa profil Minecraft Java…'
}
async function signIn(method){
  if(liveLogin||!$('#sign'))return
  const parent=$('#sign'),input=$('#appid'),feedback=$('#signError'),status=$('#signProgress')
  const id=input.value.trim(),next=parent.dataset.next
  feedback.hidden=true
  if(!validId(id)||!native){
    $('.setup').open=true
    feedback.textContent=!native?'Buka Sentry Launcher.exe untuk login.':id?'Client ID harus berupa UUID publik yang valid.':'Client ID aplikasi Sentry belum tersedia. Login belum dapat dimulai.'
    feedback.hidden=false;input.focus();return
  }
  const attempt={id:crypto.randomUUID(),stage:null}
  liveLogin=attempt
  $('.signButtons').hidden=true;$('.setup').hidden=true
  status.hidden=false
  const draw=state=>{
    if(liveLogin!==attempt||!state?.stage||state.stage===attempt.stage)return
    attempt.stage=state.stage
    status.innerHTML=state.stage==='device'?
      `<p>Gunakan kode ini di halaman Microsoft untuk menyetujui login Sentry. Jangan bagikan kode kepada siapa pun.</p><div id="code">${txt(state.code)}</div>${link('device','Buka Microsoft')}`:
      `<p>${txt(stages[state.stage])}</p>`
    status.innerHTML+=b('close','Batalkan','','')
  }
  draw({stage:'starting'})
  attempt.timer=setInterval(()=>api('login_status',{attempt:attempt.id}).then(draw).catch(()=>{}),450)
  try{
    const result=await api('login',{clientId:id,method,attempt:attempt.id})
    if(liveLogin!==attempt||!dialog.open||!parent.isConnected)return
    if(!result?.name)throw Error('Profil Minecraft tidak ditemukan.')
    sys.user=result.name
    db.clientId=id;db.client='rimba';db.edition='java'
    save();liveLogin=null;dialog.close()
    render()
    if(next&&selected().id===next)await play()
    else note('Masuk sebagai '+sys.user)
  }catch(e){
    if(liveLogin!==attempt||!dialog.open||!parent.isConnected)return
    $('.signButtons').hidden=false;$('.setup').hidden=false
    status.hidden=true;status.replaceChildren()
    feedback.textContent=e.message||String(e);feedback.hidden=false
  }finally{
    clearInterval(attempt.timer)
    if(liveLogin===attempt)liveLogin=null
  }
}
