// Small original pixel illustrations. Geometry is shared between edition tabs and instance controls.
function svg(body,w=24,h=w,cls='pixel'){
  return `<svg class="${cls}" aria-hidden="true" viewBox="0 0 ${w} ${h}" xmlns="http://www.w3.org/2000/svg">${body}</svg>`
}
function icon(name,n=20){
  return `<svg aria-hidden="true" width="${n}" height="${n}" viewBox="0 0 24 24" fill="${name==='Play'?'currentColor':'none'}" stroke="currentColor" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round">${icons[name]||''}</svg>`
}
function squares(rows,colors){
  let out=''
  rows.split('/').forEach((r,y)=>[...r].forEach((k,x)=>{
    if(k!=='.')out+=`<path fill="#${colors[parseInt(k,16)]}" d="M${x} ${y}h1v1h-1z"/>`
  }))
  return svg(out,Math.max(...rows.split('/').map(r=>r.length)),rows.split('/').length)
}
function cube(kind){
  const pal={
    grass:['95db52','6db736','538c2c','955832','694229','c68c55'],
    stone:['c7c8cc','8d8d98','5a5a66','94949d','434350','737382'],
    chest:['ffcf68','eeb355','a46431','d69046','8a472c','ffb74f'],
    ice:['bcf4ff','64cfe7','3aa4cb','308bb7','26509a','6dcdf3']
  }[kind]
  let out=''
  for(let x=0;x<6;x++)for(let y=0;y<6;y++){
    let k=(x*19+y*11+x*y)%7
    let m=kind==='grass'?(y<[2,3,2,1,3,2][x]?0:3):kind==='chest'?3:k%2*3
    for(const [t,c] of [
      [`matrix(2 1 -2 1 12 0)`,k%3?0:1],
      [`matrix(2 1 0 2 0 6)`,m+(k%3===1?2:0)],
      [`matrix(2 -1 0 2 12 12)`,m+(k%4===1?0:1)]]){
      out+=`<path transform="${t}" d="M${x} ${y}h1.05v1.05h-1.05z" fill="#${pal[c]}"/>`
    }
  }
  if(kind==='chest')out+='<path fill="none" stroke="#552b22" stroke-width="1.6" d="M1 7l11 6 11-6v10l-11 6-11-6ZM1 11l11 6 11-6M12 13v10"/><path fill="#fff4be" d="M4 11l4 2v5l-4-2z"/>'
  return svg(out,24,25,'cube')
}
const art={
  vanilla:cube('grass'),bedrock:cube('stone'),modpack:cube('chest'),texture:cube('ice'),
  fabric:squares('......11111../....11222231./..1122222331./.1222223331../.13333333111./..1444412221./.1222222331../.13333333111./..1444412221./.1222222331../.133333331.../..144441...../...1111......',['','684f3c','fff3cf','deccaa','a68b6c']),
  forge:squares('.............../......33333333./.2222234444443./..22222222222../...111111111.../......1221...../.....112211..../....22222222.../...1333333331../...1111111111..',['','485161','8893a1','c8d2d5','ecf1ee']),
  neoforge:squares('22........22/212......212/231222222132/223333333322/233333333332/211333333112/244133331442/.2444114442./..24411442../....2222....',['','402026','f67837','ffae53','ffecce']),
  quilt:squares('111122223333/144125523663/144125523663/111122223333/333311112222/366314412552/366314412552/333311112222/222233331111/255236631441/255236631441/222233331111',['','9752e4','db488e','578de9','c598ff','f49eaf','7cc2ec']),
  mod:squares('.....11......./....123111..../...12444221.../..121133241.../..11..113241../.......151341./......151.131./.....151...11./....151.....1./...151......../..151........./.161........../.11...........',['','143647','46f2da','119eaa','a7fff7','c38446','f8c582']),
  resourcepack:squares('..1111111...../.122222221..../.1233333211.../.1233333241.../.12221222411../1455161551411./1466555566141./1444444444141./.177777777141./.188888888141./.177777777141./..1111111111..',['','682887','e39aff','9d5bfc','7433bf','fbc33d','ffec94','d39bf1','fff6da']),
  shader:squares('......1....../...1..2..1.../....2...2..../.1...333...1./..2.34443.2../...3444443.../.12344544321./...3444443.../..2.34443.2../.1...333...1./....2...2..../...1..2..1.../......1......',['','e49028','ffb532','ffcc46','fff18c','fffdd7']),
  microsoft:svg('<path fill="#f35325" d="M0 0h11v11H0z"/><path fill="#81bc06" d="M13 0h11v11H13z"/><path fill="#05a6f0" d="M0 13h11v11H0z"/><path fill="#ffba08" d="M13 13h11v11H13z"/>')
}
function sprite(key){return `<span class="sprite">${art[key]||art.vanilla}</span>`}
// Original block lettering for the game name, with a recessed lower edge.
function wordmark(){
  const paths=['M0 0H3V1H4V2H5V1H6V0H9V10H6V4H5V6H4V4H3V10H0Z','M10 0H13V10H10Z','M14 0H17V2H18V4H19V0H22V10H19V8H18V6H17V10H14Z','M23 0H30V2H26V4H29V6H26V8H30V10H23Z','M31 1H32V0H38V3H35V2H34V8H35V7H38V10H32V9H31Z','M39 0H46V1H47V5H46V6H47V10H44V7H43V6H42V10H39ZM42 2V4H44V2Z','M48 1H49V0H55V1H56V10H53V7H51V10H48ZM51 2V5H53V2Z','M57 0H64V2H60V4H63V6H60V10H57Z','M65 0H73V2.5H70.5V10H67.5V2.5H65Z'].join('')
  return svg(`<path d="${paths}" fill="#150d25" stroke="#150d25" stroke-width="1.05" transform="translate(1 2.15)"/><path d="${paths}" fill="#9688b2" stroke="#191029" stroke-width=".48" transform="translate(1 1.42)"/><path d="${paths}" fill="#fcfaff" stroke="#211a33" stroke-width=".24" fill-rule="evenodd" transform="translate(1 .55)"/>`,75,13,'mark')
}
