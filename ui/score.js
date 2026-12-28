export const voices = {
  keys:['Electric Keys','#5dacf7'], bass:['Mono Bass','#59d69f'], drums:['Drum Machine','#f5af57'],
  pad:['Cloud Pad','#b08af9'], lead:['Pulse Lead','#ff8088'], pluck:['Glass Pluck','#51cbd5'],
  organ:['Tonewheel','#f18ec6'], audio:['Audio','#679aff']
}
export function track(instrument,name=voices[instrument][0]){
  return {instrument,name,color:voices[instrument][1],volume:.7,pan:0,reverb:0,delay:0,mute:false,solo:false,clips:[]}
}
export function project(){
  return {name:'Untitled',bpm:120,tracks:[track('keys')],master:.8,cycle:false,loop_start:0,loop_end:16,metronome:false}
}
// An editable exercise in note subdivisions, velocity and pentatonic intervals.
// Every region uses the same public score representation as a hand-drawn part.
export function study(){
  const p=project()
  p.name='Pentatonic Study'
  p.bpm=106
  p.loop_end=32
  p.cycle=true
  const parts=[
    ['keys','Electric Keys','Intervals',.48,-.12,.18,.07],
    ['bass','Sub Bass','Octaves',.62,0,0,0],
    ['drums','Kick & Snare','Backbeat',.66,0,.04,0],
    ['drums','Hi-Hats','Eighths',.28,.22,.06,0],
    ['pad','Soft Pad','Triads',.38,-.24,.24,0],
    ['pluck','Glass Pluck','Scale',.37,.16,.13,.24],
    ['lead','Pulse Lead','Response',.22,.09,.09,.07]
  ]
  p.tracks=parts.map(([inst,name,label,volume,pan,reverb,delay],i)=>{
    const t=Object.assign(track(inst,name),{volume,pan,reverb,delay})
    if(i===3)t.color='#f48469'
    for(let section=0;section<4;section++){
      if((i===6&&section%2===0)||(i===4&&!section)||(i===3&&section===2)||(i===5&&section===1))continue
      const notes=[]
      const add=(start,pitch,length,velocity=.65)=>notes.push({start,pitch,length,velocity})
      const scale=[57,60,62,64,67,69,72,74]
      for(let j=0;j<8;j++){
        const root=section%2?53:57
        switch(i){
          case 0: if(j%4!==3) for(const n of [root,root+7,root+12])add(j+(j%4===2?.5:0),n,.43,j%4?.44:.7);break
          case 1: if(j!==3)add(j,root-24+(j%3===2?12:0),.69);break
          case 2: add(j,j%2?38:36,.48,.86); if(j===6)add(6.5,36,.35);break
          case 3: add(j,42,.16,.44);add(j+.5,j===7?46:42,.28,.74);break
          case 4: if(j%4===0)for(const n of [root,root+(section%2?4:3),root+7])add(j,n,3.96,.39);break
          case 5: add(j,scale[j]+12,.38);add(j+.5,scale[7-j]+12,.29,.42);break
          case 6: if(j%2)add(j-.5,scale[7-j]+12,1.25);break
        }
      }
      t.clips.push({name:label+' '+(section+1),start:section*8,length:8,offset:0,asset:null,notes})
    }
    return t
  })
  return p
}
