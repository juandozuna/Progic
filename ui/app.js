import './icons.js'
import {createEditor} from './editor.js'
import {track,project,study,voices} from './score.js'
const $=q=>document.querySelector(q), all=q=>document.querySelectorAll(q)
const invoke=(cmd,args)=>window.__TAURI__.core.invoke(cmd,args)
const audio=(action,args={})=>invoke('audio',{action,...args})
const escape=str=>String(str).replaceAll('&','&amp;').replaceAll('<','&lt;').replaceAll('>','&gt;').replaceAll('"','&quot;')
const clamp=(x,min,max)=>Math.max(min,Math.min(max,x))
const message=text=>$('#status').textContent=text
const fail=e=>{message(String(e));console.error(e)}
window.addEventListener('unhandledrejection',e=>fail(e.reason))
const s={
  project:study(),track:0,clip:0,panel:'piano',assets:{},armed:-1,beat:0,snap:.25,
  refresh,change,live,seek,showPanel,message,addTrack,
  importAudio:()=>run('import'),id:()=>crypto.randomUUID(),
  preview:(pitch,velocity=.7)=>audio('preview',{pitch,velocity,instrument:current()?.instrument}).catch(fail)
}
const editor=createEditor($('#arrange'),$('#piano'),s)
const current=()=>s.project.tracks[s.track],region=()=>current()?.clips[s.clip]
const undo=[],redo=[]
let baseline=JSON.stringify(s.project),saved=baseline,playing=false,take=null,busy=false,waiting=false,sequence=0,queued
const pad=(value,n=2)=>String(Math.floor(value)).padStart(n,'0')
function meters(beat,levels=[],master=[]){
  const sub=Math.floor(beat*240)
  $('#pos').textContent=pad(sub/960+1,3)+' '+(Math.floor(sub/240)%4+1)+' '+(Math.floor(sub/60)%4+1)+' '+pad(sub%60+1)
  const sec=beat*60/s.project.bpm
  $('#clock').textContent=pad(sec/60)+':'+pad(sec%60)+'.'+pad(sec*100%100)
  editor.tick(beat,levels)
  const level=(el,n)=>el.style.setProperty('--level',clamp(100+40*Math.log10(n||1e-5),0,100)+'%')
  all('.pair i').forEach((el,i)=>level(el,master[i%2]))
  all('.readout').forEach((el,i)=>level(el,levels[i]))
}
function setOn(id,on){
  const btn=$('[data-act="'+id+'"]')
  btn.classList.toggle('on',on)
  btn.setAttribute('aria-pressed',String(on))
}
function state(){
  for(const [id,value] of Object.entries({inspector:!$('aside').hidden,piano:s.panel==='piano',mixer:s.panel==='mixer',cycle:s.project.cycle,click:s.project.metronome,play:playing,record:!!take}))setOn(id,value)
  $('[data-act=undo]').disabled=!undo.length
  $('[data-act=redo]').disabled=!redo.length
  const dirty=baseline!==saved||!!take
  $('#dot').textContent=dirty?'●':''
  invoke('dirty',{value:dirty}).catch(fail)
  for(const el of all('main,.toolbar,nav,#tempo,#title,#master'))el.inert=!!take||busy
}
function refresh(){
  if(!current()){s.track=s.project.tracks.length-1;s.clip=-1}
  if(!region())s.clip=-1
  $('#title').value=s.project.name
  $('#tempo').value=s.project.bpm
  $('#master').value=s.project.master
  $('#piano').hidden=s.panel!=='piano'
  $('#mixer').hidden=s.panel!=='mixer'
  $('#grip').hidden=!s.panel
  inspect()
  mixer()
  state()
  editor.render()
  meters(s.beat)
}
function live(){
  if(!playing||take||queued)return
  queued=requestAnimationFrame(()=>{queued=null;if(playing&&!take)audio('update',{project:s.project}).catch(fail)})
}
function change(){
  const next=JSON.stringify(s.project)
  if(next!==baseline){
    undo.push(baseline)
    if(undo.length>80)undo.shift()
    redo.length=0
    baseline=next
    live()
  }
  refresh()
}
function restore(a,b){
  if(!a.length)return
  b.push(baseline)
  baseline=a.pop()
  s.project=JSON.parse(baseline)
  s.armed=-1;s.clip=-1
  live();refresh()
}
function showPanel(name){s.panel=name;refresh()}
function seek(beat){
  if(take)return
  s.beat=clamp(beat,0,1e6)
  meters(s.beat)
  if(playing){sequence++;audio('play',{project:s.project,beat:s.beat}).catch(fail)}
}
function addTrack(instrument){
  s.track=s.project.tracks.push(track(instrument))-1
  s.clip=-1
  s.armed=s.track
  change()
  reveal()
}
function reveal(){
  const parent=$('#arrange .pg-scroll')
  const el=parent.querySelector('[data-track="'+s.track+'"]')
  if(el)parent.scrollTop=Math.max(0,el.offsetTop+el.offsetHeight-parent.clientHeight)
}
const props={volume:'Volume',pan:'Pan',delay:'Delay',reverb:'Reverb',master:'Master'}
function format(key,x){
  if(key==='pan')return x===0?'C':(x>0?'R ':'L ')+Math.round(Math.abs(x)*100)
  if(['delay','reverb'].includes(key))return Math.round(x*100)+'%'
  return x>0?(20*Math.log10(x)).toFixed(1)+' dB':'−∞ dB'
}
function slider(i,key){
  const v=(i===-1?s.project:s.project.tracks[i])[key]
  return `<div class="knob"><label>${props[key]}<output>${format(key,v)}</output></label>
    <input type="range" aria-label="${props[key]}" min="${key==='pan'?-1:0}" max="${key==='volume'||key==='master'?1.5:1}" step=".01" data-i="${i}" data-prop="${key}" value="${v}"></div>`
}
function inspect(){
  const t=current(),c=region(),i=s.track
  const num=(name,label,v,min=0)=>`<label>${label}<input data-field="${name}" type="number" min="${min}" max="100000" step="0.25" value="${+v.toFixed(4)}"></label>`
  $('aside').innerHTML=`<h3>Region</h3><div class="box">${c?`
    <label>Name<input data-field="region" maxlength="100" value="${escape(c.name)}"></label>
    ${num('start','Beat offset',c.start)}${num('length','Length',c.length,.015625)}
    ${c.asset?num('offset','Offset · sec',c.offset):`<div class="line"><button data-act="quantize">Quantize</button><button data-act="down">−1</button><button data-act="up">+1</button></div>`}`:
    `<p>Select a region to edit its timing.</p><button data-act="${t?.instrument==='audio'?'import':'region'}">${t?.instrument==='audio'?'Import audio':'Create region'}</button>`}</div>
    ${t?`<h3><i class="swatch" style="--tint:${t.color}"></i>Track ${i+1}</h3><div class="box">
    <label>Name<input data-field="name" maxlength="100" value="${escape(t.name)}"></label>
    <label>Color<input type="color" data-field="color" value="${t.color}"></label>
    ${t.instrument==='audio'?'<p>Default audio input</p>':`<label>Sound<select data-field="instrument">${Object.entries(voices).filter(([id])=>id!=='audio').map(([id,[name]])=>`<option value="${id}" ${id===t.instrument?'selected':''}>${name}</option>`).join('')}</select></label>`}
    ${slider(i,'volume')}${slider(i,'pan')}
    </div><h3>Effect sends</h3><div class="box">${slider(i,'reverb')}${slider(i,'delay')}</div>
    <div class="box"><button data-act="dropTrack">Delete track</button></div>`:''}
    <h3>Cycle · beats</h3><div class="box">${num('loop_start','From',s.project.loop_start)}${num('loop_end','To',s.project.loop_end,.25)}</div>`
}
function mixer(){
  const m=$('#mixer')
  if(m.hidden){m.innerHTML='';return}
  const left=$('#mixrow')?.scrollLeft||0
  m.innerHTML=`<h3>Mixer<button data-act="mixer" title="Close mixer">×</button></h3><div id="mixrow">${s.project.tracks.map((t,i)=>`<div class="strip ${i===s.track?'active':''}" style="--tint:${t.color}">
    <strong data-select="${i}">${escape(t.name)}</strong>
    ${slider(i,'reverb')}${slider(i,'delay')}${slider(i,'pan')}${slider(i,'volume')}
    <i class="readout"></i><div class="line">${['mute','solo'].map(k=>`<button class="${k} ${t[k]?'on':''}" data-mix="${k}" data-i="${i}">${k==='mute'?'M':'S'}</button>`).join('')}</div>
    </div>`).join('')}<div class="strip master" style="--tint:#c6e4ff"><strong>Stereo Out</strong>${slider(-1,'master')}<div class="pair"><i></i><i></i></div><button data-act="bounce">Bounce</button></div></div>`
  $('#mixrow').scrollLeft=left
}
document.addEventListener('input',e=>{
  const el=e.target,key=el.dataset.prop
  if(key){
    const i=+el.dataset.i
    const t=i===-1?s.project:s.project.tracks[i]
    t[key]=+el.value
    el.parentElement.querySelector('output').value=format(key,t[key])
    live()
  }else if(el.id==='master'){s.project.master=+el.value;live()}
})
document.addEventListener('change',e=>{
  const el=e.target,k=el.dataset.field
  if(el.id==='title')s.project.name=el.value.trim()||'Untitled'
  else if(el.id==='tempo'){
    const prev=s.project.bpm
    s.project.bpm=clamp(+el.value||prev,20,400)
    for(const t of s.project.tracks)for(const c of t.clips)if(c.asset)c.length*=s.project.bpm/prev
  }else if(el.id==='snap'){s.snap=+el.value;return}
  else if(k){
    if(k==='region')region().name=el.value
    else if(['name','color','instrument'].includes(k))current()[k]=el.value
    else if(k.startsWith('loop_')){
      const v=clamp(+el.value,0,1e5)
      if(k==='loop_start'?v<s.project.loop_end:v>s.project.loop_start)s.project[k]=v
    }else region()[k]=clamp(+el.value,+el.min,+el.max)
  }else if(el.id!=='master'&&!el.dataset.prop)return
  change()
})
const locator=()=>s.project.cycle?s.project.loop_start:0
async function play(){
  if(playing||take)return stop()
  if(s.project.cycle)s.beat=locator()
  sequence++
  await audio('play',{project:s.project,beat:s.beat})
  playing=true;state()
}
const held=new Map(), keys='awsedftgyhujkolp;'
function noteOff(code){
  const n=held.get(code)
  if(n&&take)n.length=Math.max(.0625,s.beat-take.start-n.start)
  held.delete(code)
}
async function record(){
  if(take)return stop()
  if(playing)await stop()
  const i=s.armed<0?s.track:s.armed,t=s.project.tracks[i]
  if(!t)return message('Add a track first.')
  s.armed=s.track=i;s.clip=-1
  const mic=t.instrument==='audio'
  const start=s.project.cycle?locator():s.beat
  const p=JSON.parse(baseline)
  p.cycle=false
  if(!mic)p.tracks[i].clips.push({name:'Take',start,length:Math.min(14400*p.bpm/60-start,p.bpm*60),asset:null,offset:0,notes:[]})
  sequence++
  await audio(mic?'record':'play',{project:p,beat:start})
  s.beat=start
  take={start,mic,notes:[],i}
  playing=true
  message(mic?'Recording default audio input • Space to finish':'Recording MIDI • Play A W S E D F T G Y H U J K • Space to finish')
  refresh()
}
function attach(t,name,a,start){
  s.assets[a.id]=a
  return t.clips.push({name,asset:a.id,offset:0,start,length:a.duration*s.project.bpm/60,notes:[]})-1
}
async function stop(){
  sequence++
  if(!playing&&!take){seek(locator());return}
  playing=false
  if(take){
    const {mic,start,i,notes}=take,t=s.project.tracks[i]
    s.track=i
    if(mic){
      let asset
      try{asset=await audio('finish')}catch(e){
        if(!(await audio('status')).pending)take=null
        throw e
      }
      s.clip=attach(t,'Take '+(t.clips.length+1),asset,start)
    }else{
      await audio('stop')
      for(const k of held.keys())noteOff(k)
      if(notes.length)s.clip=t.clips.push({name:t.name,start,length:notes.reduce((v,n)=>Math.max(v,n.start+n.length),Math.max(.25,s.beat-start)),offset:0,asset:null,notes})-1
    }
    take=null
    change()
    message(mic||notes.length?'Take added • Save to keep this recording':'No notes played')
  }else await audio('stop')
  state();meters(s.beat)
}
async function poll(){
  if(!playing||waiting||busy)return
  waiting=true
  const stamp=sequence
  try{
    const st=await audio('status')
    if(stamp!==sequence)return
    s.beat=st.beat
    if(take?.mic)st.levels[take.i]=Math.max(st.levels[take.i]||0,st.input)
    meters(s.beat,st.levels,st.master)
    if(!st.playing||st.error){
      if(take||st.error)await stop()
      else{playing=false;state();meters(s.beat)}
      if(st.error)message(st.error)
    }
  }catch(e){fail(e)}finally{waiting=false}
}
setInterval(poll,33)
const modal=$('#modal')
function dialog(title,body,ok='OK'){
  return new Promise(resolve=>{
    modal.innerHTML=`<h2>${title}</h2>${body}<div class="line">${ok==='OK'?'':'<button value="">Cancel</button>'}${ok?`<button value="ok" class="primary">${ok}</button>`:''}</div>`
    modal.returnValue=''
    modal.onclick=e=>{const b=e.target.closest('button');if(b)modal.close(b.value)}
    modal.onclose=()=>resolve(modal.returnValue)
    modal.showModal()
  })
}
async function files(action){
  if(playing)await stop()
  if(['new','open','study'].includes(action)){
    if(saved!==baseline&&!await dialog('Replace project?','<p>Unsaved changes will be lost.</p>','Discard changes'))return
    let doc
    if(action==='open'){
      doc=await invoke('file_action',{action})
      if(!doc)return
    }else{
      await audio('new')
      doc={project:action==='new'?project():study(),assets:{}}
    }
    Object.assign(s,doc,{track:0,clip:doc.project.tracks[0]?.clips.length?0:-1,beat:0,armed:-1,panel:'piano'})
    undo.length=redo.length=0
    saved=baseline=JSON.stringify(s.project)
    refresh();editor.fit()
    message('Double-click an instrument lane to create a region • Space to play')
    return
  }
  const result=await invoke('file_action',{action,project:s.project})
  if(!result)return
  if(action==='import'){
    for(const item of result){
      if(item.tracks){
        for(const t of item.tracks){
          for(const c of t.clips)c.start+=s.beat
          s.track=s.project.tracks.push(t)-1;s.clip=0
        }
      }else{
        let t=current()
        if(t?.instrument!=='audio'||t.clips.length){
          t=track('audio',item.name)
          s.track=s.project.tracks.push(t)-1
        }
        s.clip=attach(t,item.name,item.asset,s.beat)
      }
    }
    s.armed=-1
    s.panel=current()?.instrument==='audio'?'':'piano'
    change();editor.fit();reveal();message('Imported at playhead')
  }else if(action.startsWith('save')){
    saved=baseline
    message('Project saved with embedded audio')
  }else message(action==='midi'?'MIDI exported':'Bounce complete • 48 kHz / 24-bit stereo WAV')
}
const menus={
  File:[['new','New project','⌘N'],['open','Open…','⌘O'],['save','Save','⌘S'],['save_as','Save as…','⇧⌘S'],['import','Import audio or MIDI…','⌘I'],['bounce','Bounce WAV…','⌘B'],['midi','Export MIDI…'],['study','Open pentatonic study']],
  Edit:[['undo','Undo','⌘Z'],['redo','Redo','⇧⌘Z'],['duplicate','Duplicate','⌘D'],['split','Split at playhead','⌘T'],['delete','Delete','⌫'],['quantize','Quantize region','Q']],
  Track:[['add','New track…','⌥⌘N'],['region','New MIDI region'],['dropTrack','Delete track'],['mute','Mute','M'],['solo','Solo','S']],
  View:[['inspector','Inspector','I'],['piano','Piano roll','P'],['mixer','Mixer','X'],['fit','Fit project','Z'],['help','Keyboard shortcuts','?']]
}
const pop=$('#popup')
$('#menus').innerHTML=Object.keys(menus).map(m=>`<button data-menu="${m}">${m}</button>`).join('')
function menu(el){
  const win=navigator.userAgent.includes('Windows')
  pop.innerHTML=menus[el.dataset.menu].map(([id,label,key=''])=>`<button data-act="${id}">${label}<small>${win?key.replace('⌘','Ctrl+').replace('⇧','Shift+').replace('⌥','Alt+'):key}</small></button>`).join('')
  pop.style.left=el.getBoundingClientRect().x+'px'
  pop.style.top='32px'
  pop.hidden=false
}
const actions={
  play,stop,record,back:()=>seek(s.beat-4),next:()=>seek(s.beat+4),home:()=>seek(0),
  undo:()=>restore(undo,redo),redo:()=>restore(redo,undo),
  cycle:()=>{s.project.cycle=!s.project.cycle;change()},
  click:()=>{s.project.metronome=!s.project.metronome;change()},
  inspector:()=>{$('aside').hidden=!$('aside').hidden;refresh()},
  mixer:()=>showPanel(s.panel==='mixer'?'':'mixer'),piano:()=>showPanel(s.panel==='piano'?'':'piano'),
  in:()=>editor.zoom(1.33),out:()=>editor.zoom(.75),fit:editor.fit,delete:editor.remove,split:editor.split,
  duplicate:editor.duplicate,region:()=>editor.createRegion(),quantize:editor.quantize,
  add:async()=>{
    const inst=await dialog('New track',`<div class="options">${Object.entries(voices).map(([id,[label,color]])=>`<button value="${id}"><i class="swatch" style="--tint:${color}"></i>${label}</button>`).join('')}</div>`,'')
    if(inst)addTrack(inst)
  },
  dropTrack:()=>{
    if(!current())return
    s.project.tracks.splice(s.track,1)
    s.clip=s.armed=-1;change()
  },
  help:()=>dialog('Keyboard shortcuts',`<p>Space　Play / stop<br>Return　Go to start<br>R　Record on armed or selected track<br>C　Cycle　 ·　 K　Metronome<br>M　Mute　 ·　 S　Solo<br>P　Piano roll　 ·　 X　Mixer　 ·　 I　Inspector<br>Q　Quantize region　 ·　 Z　Fit project</p>
    <p>Cmd or Ctrl + S　Save　 ·　 B　Bounce　 ·　 I　Import<br>Cmd or Ctrl + T　Split　 ·　 D　Duplicate　 ·　 Z　Undo</p>
    <p>Double-click an instrument lane to make a region. Click the piano roll to add notes. Right-click a note to erase it. Drag the top of the ruler to mark a cycle.</p>
    <p>Recording an instrument? Play A W S E D F T G Y H U J K on your keyboard. Audio tracks use the default microphone. Recording runs in a single pass.</p>`)
}
async function run(id){
  pop.hidden=true
  if(busy||modal.open||take&&!['play','stop','record'].includes(id))return
  if(['mute','solo'].includes(id)&&current()){current()[id]=!current()[id];return change()}
  if(['up','down'].includes(id)&&region()){
    for(const n of region().notes)n.pitch=clamp(n.pitch+(id==='up'?1:-1),0,127)
    return change()
  }
  const asyncAction=['play','stop','record','new','open','study','import','save','save_as','bounce','midi'].includes(id)
  if(asyncAction){busy=true;state()}
  try{
    if(actions[id])await actions[id]()
    else await files(id)
  }catch(e){fail(e)}finally{if(asyncAction){busy=false;state()}}
}
document.addEventListener('pointerdown',e=>{if(!e.target.closest('#popup,[data-menu]'))pop.hidden=true})
document.addEventListener('click',e=>{
  const target=e.target.closest('button,[data-select]')
  if(!target)return
  const {act,menu:menuId,mix,select,i}=target.dataset
  if(menuId)return menu(target)
  if(act)return run(act)
  if(mix){const t=s.project.tracks[+i];t[mix]=!t[mix];change()}
  if(select!=null){s.track=+select;s.clip=-1;refresh();reveal()}
})
document.addEventListener('keydown',e=>{
  if(modal.open)return
  if(e.target.matches('input:not([type=range]),select')){
    if(e.key==='Enter')e.target.blur()
    return
  }
  const k=e.key.toLowerCase(),mod=e.metaKey||e.ctrlKey
  if(take&&!take.mic&&!mod&&keys.includes(k)){
    e.preventDefault()
    if(!e.repeat&&!held.has(k)){
      const drum=current().instrument==='drums'
      const pitch=drum?([36,38,42,46,49,41,45,39][keys.indexOf(k)]??36):60+keys.indexOf(k)
      const n={pitch,start:Math.max(0,s.beat-take.start),length:.25,velocity:.75}
      take.notes.push(n);held.set(k,n);s.preview(pitch,.75)
    }
    return
  }
  if(k==='escape'){pop.hidden=true;editor.escape();return}
  const id=mod?{n:e.altKey?'add':'new',o:'open',s:e.shiftKey?'save_as':'save',i:'import',b:'bounce',z:e.shiftKey?'redo':'undo',y:'redo',d:'duplicate',t:'split'}[k]:
      {' ':'play',enter:'home',r:'record',c:'cycle',k:'click',m:'mute',s:'solo',i:'inspector',x:'mixer',p:'piano',q:'quantize',z:'fit',backspace:'delete',delete:'delete','?':'help'}[k]
  if(id){e.preventDefault();if(!e.repeat)run(id)}
})
document.addEventListener('keyup',e=>noteOff(e.key.toLowerCase()))
window.addEventListener('blur',()=>{for(const k of held.keys())noteOff(k)})
$('#grip').onpointerdown=e=>{
  const el=e.currentTarget
  el.setPointerCapture(e.pointerId)
  el.onpointermove=ev=>{
    const rect=$('.workspace').getBoundingClientRect()
    el.parentNode.style.setProperty('--size',clamp(rect.bottom-ev.clientY,130,rect.height-140)+'px')
  }
  el.onlostpointercapture=()=>{el.onpointermove=null;editor.render()}
}
refresh()
editor.fit()
message('Space to play　 ·　 Double-click a track lane to create a region　 ·　 ? for shortcuts')

// Packaged integration check. The host only acts when explicitly launched in test mode.
async function ready(){
  const initial=await audio('status')
  if(initial && !initial.playing && all('.pg-note').length && all('.pg-clip').length){
    await invoke('studio_ready',{project:s.project})
  }
}
ready().catch(fail)
