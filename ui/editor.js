// Time in the arrangement is absolute. Note starts and piano x coordinates are local
// to the selected region. Only the sample offset is measured in seconds.
const TRACK_H = 72, KEY_H = 15, HEAD = 214, KEY_HEAD = 90, MIN = 1 / 64;
const clamp = (n, min, max) => Math.max(min, Math.min(max, n));
const esc = t => String(t).replaceAll('&', '&amp;').replaceAll('<', '&lt;')
  .replaceAll('>', '&gt;').replaceAll('"', '&quot;');
const tone = t => /^#[a-f0-9]{6}$/i.test(t.color) ? t.color : '#62b8fc';
const end = r => r.start + r.length;
const handles = '<i data-edge="start"></i><i data-edge="end"></i>';
const layout = (start, length, px) => 'left:' + (start * px) + 'px;width:' + Math.max(2, length * px - 1) + 'px';
const action = (key, title, text, on = false) =>
  '<button type="button" data-action="' + key + '" title="' + title + '" aria-label="' +
    title + '" class="pg-button' + (on ? ' on' : '') + '">' + text + '</button>';
const tools = {
  keys: 'M2 6h24v16H2z M8 6v16 M14 6v16 M20 6v16 M8 6v9 M14 6v9 M20 6v9',
  bass: 'M6 13c-4-1-6 6-2 10s11 2 11-2c0-3 2-4 4-5l-3-3 8-8-2-2-9 8C10 6 8 15 6 13Z M6 17l4 4 M10 15l2 2 M21 4l4 3',
  pad: 'M2 8l12-5 12 5-12 5z M2 14l12 5 12-5 M2 20l12 5 12-5',
  lead: 'M2 20h5V8h7v12h7V8h5',
  drums: 'M3 10c0-6 22-6 22 0s-22 6-22 0v9c0 6 22 6 22 0v-9 M7 13v9 M14 14v9 M21 13v9 M7 2l9 9 M22 2l-9 8',
  organ: 'M2 5h24v18H2z M2 14h24 M8 5v9 M14 5v9 M20 5v9 M6 14v9 M12 14v9 M18 14v9 M24 14v9',
  pluck: 'M8 19V6l16-3v16 M8 19a3.5 3 0 1 0 0 .1 M24 19a3.5 3 0 1 0 0 .1 M8 10l16-3',
  audio: 'M2 12v4 M6 8v12 M10 3v22 M14 9v10 M18 5v18 M22 10v8 M26 12v4',
};
const drumKeys = {36:'Kick', 38:'Snare', 42:'Closed hat', 46:'Open hat', 49:'Crash', 41:'Low tom', 45:'Tom', 39:'Clap'};
function keyName(n, drums) {
  return drums && drumKeys[n] || ['C','C♯','D','D♯','E','F','F♯','G','G♯','A','A♯','B'][n%12] + (Math.floor(n / 12)-1);
}
function icon(name) {
  const path = Object.prototype.hasOwnProperty.call(tools, name) ? tools[name] : tools.audio;
  return '<svg width="26" height="26" viewBox="0 0 28 28" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"><path d="' + path + '"/>' +
    (name === 'keys' ? '<path d="M8 6v9 M14 6v9 M20 6v9" stroke-width="4"/>' : '') + '</svg>';
}
function db(gain) {
  return gain > 0 ? (20 * Math.log10(gain)).toFixed(1) + ' dB' : '−∞ dB';
}
function balance(n) {
  return !n ? 'Center' : (n < 0 ? 'L ' : 'R ') + Math.round(Math.abs(n) * 100);
}
function strip(track, i, armed) {
  return `<div class="pg-strip">
    <div class="pg-number">${i + 1}</div>
    <div class="pg-instrument" title="${esc(track.instrument)}">${icon(track.instrument)}</div>
    <div class="pg-name" title="Double-click to rename">${esc(track.name)}</div>
    <div class="pg-pan" style="--turn:${track.pan * 136}deg">
      <input type="range" min="-1" max="1" step=".01" value="${+track.pan}" data-key="pan" aria-label="Pan" title="Pan • ${balance(track.pan)}">
    </div>
    <div class="pg-controls">
      ${action('mute','Mute','M',track.mute)}${action('solo','Solo','S',track.solo)}${action('arm','Record enable','R',armed)}
      <div class="pg-gain"><div class="pg-meter"></div><input type="range" min="0" max="1.5" step=".01" value="${+track.volume}" data-key="volume" title="Volume • ${db(track.volume)}" aria-label="Volume"></div>
    </div>
  </div>`;
}
function drawRegion(canvas, clip, asset, bpm, px) {
  const width = Math.min(8192, Math.max(2, Math.ceil(px * clip.length)));
  canvas.width = width * 2;
  canvas.height = 96;
  const g = canvas.getContext('2d');
  g.scale(2, 2);
  g.fillStyle = '#09151e';
  if (clip.asset) {
    const peaks = asset?.peaks;
    if (!peaks?.length || !asset.duration) return;
    const scale = peaks.length / asset.duration;
    const from = clip.offset * scale, step = clip.length * 60 / bpm * scale / width;
    g.fillRect(0, 23.5, width, 1);
    for (let x = 0; x < width; x++) {
      let peak = 0;
      for (let j = Math.max(0, Math.floor(from + x * step)); j < Math.min(peaks.length, from + (x+1) * step); j++) {
        peak = Math.max(peak, Math.abs(peaks[j]));
      }
      g.fillRect(x, 24 - 22 * peak, 1, 44 * peak);
    }
  } else if (clip.notes.length) {
    let lo = 127, hi = 0;
    for (const n of clip.notes) { lo = Math.min(lo, n.pitch); hi = Math.max(hi, n.pitch); }
    const step = Math.min(3.6, 37 / Math.max(1, hi - lo));
    const scale = width / clip.length;
    for (const n of clip.notes) {
      g.globalAlpha = .5 + .5 * n.velocity;
      g.fillRect(n.start * scale, 23 - (n.pitch - (hi + lo)/2) * step, Math.max(1.5, n.length * scale - .7), 2.5);
    }
  }
}
// Use this for split and trim, including notes that span a cut boundary.
function sliceRegion(c, start, stop, bpm) {
  const offset = start - c.start;
  return {
    ...c, start, length:stop - start,
    offset:c.asset ? Math.max(0, c.offset + offset * 60 / bpm) : 0,
    notes:c.notes.filter(n => end(n) > offset && n.start < stop - c.start).map(n => {
      const a = Math.max(offset, n.start), b = Math.min(end(n), stop - c.start);
      return { ...n, start:a - offset, length:b - a };
    }),
  };
}
function grid(px, offset = 0) {
  const line = (x, color, shift) => `repeating-linear-gradient(90deg,transparent 0 ${shift}px,${color} ${shift}px ${shift + 1}px,transparent ${shift + 1}px ${x}px)`;
  const shift = n => ((n - offset % n) % n) * px;
  const bars = 4 * Math.max(1,2 ** Math.ceil(Math.log2(12/(4*px))));
  return [line(bars*px,'#0b0d10b8',shift(bars)), ...(px >= 5 ? [line(px,'#0a0b0e59',shift(1))] : []),
    ...(px >= 32 ? [line(px/4,'#080a0d2b',shift(.25))] : [])].join(',');
}
function drag(event, move, finish) {
  event.preventDefault();
  const { clientX:x, clientY:y } = event;
  let moved = false;
  const onMove = e => {
    const dx = e.clientX - x, dy = e.clientY - y;
    if (Math.abs(dx) + Math.abs(dy) > 3) moved = true;
    if (moved) move(dx, dy, e);
  };
  function done() {
    window.removeEventListener('mousemove', onMove);
    window.removeEventListener('mouseup', done);
    window.removeEventListener('blur', done);
    finish(moved);
  }
  window.addEventListener('mousemove', onMove);
  window.addEventListener('mouseup', done);
  window.addEventListener('blur', done);
}
function view(root, cls) {
  root.classList.add('pg-editor', cls);
  root.innerHTML = '<div class="pg-scroll"></div><div class="pg-cursor" hidden></div>';
  return {root, scroll:root.querySelector('.pg-scroll'), cursor:root.querySelector('.pg-cursor')};
}

export function createEditor(arrangeElement, pianoElement, s) {
  const arrange = view(arrangeElement,'pg-arrange'), piano = view(pianoElement,'pg-piano');
  let px = 26, pianoPx = 62, lastClip, noteIndex = -1, noteVelocity = .8, noteLength = .5;
  let meters = [], lastLevels = [], lastClick;
  let follow = false, lastBeat, dragBeat;
  const catchIcon = '<svg viewBox="0 0 20 14" width="18" height="13" fill="none" stroke="currentColor" stroke-width="1.5"><path d="M10 0v14 M0 7h7m-3-3 3 3-3 3 M20 7h-7m3-3-3 3 3 3"/></svg>';
  const track = () => s.project.tracks[s.track];
  const clip = () => track()?.clips[s.clip];
  const note = () => clip() === lastClip && clip()?.notes[noteIndex];
  const snap = n => s.snap > 0 ? Math.round(n / s.snap) * s.snap : n;
  const snapNote = n => snap(n + clip().start) - clip().start;
  const position = (e, el, scale) => (e.clientX - el.getBoundingClientRect().left) / scale;
  const midi = () => !!clip() && !clip().asset;
  function select(i, j = -1) {
    s.track = i; s.clip = j;
    noteIndex = -1;
  }
  function repeat(e, key) {
    const now = performance.now();
    const twice = lastClick?.key === key && now - lastClick.time < 430 &&
      Math.hypot(e.clientX - lastClick.x, e.clientY - lastClick.y) < 6;
    lastClick = twice ? null : { key, time:now, x:e.clientX, y:e.clientY };
    return twice;
  }
  function ruler(isPiano) {
    const p = s.project;
    let html = `<div class="pg-row-ruler">
      <div class="pg-corner"><span>${isPiano?'Pitch':'Tracks'}</span><span>${isPiano?'':p.tracks.length}</span>
        ${isPiano ? '' : action('follow','Follow playhead',catchIcon,follow)}</div>
      <div class="pg-ruler" title="Click to position the playhead">`;
    if (!isPiano) {
      html += `<div class="pg-cycle-band" title="Drag to set cycle • Click range to toggle"><div class="pg-cycle ${p.cycle?'':'off'}" style="${layout(p.loop_start,p.loop_end-p.loop_start,px)}">${handles}</div></div>`;
    }
    return html + '<div class="pg-labels"></div></div></div>';
  }
  // A long recording can span many thousands of bars. Render only nearby labels.
  function labelRuler(view) {
    const labels = view.scroll.querySelector('.pg-labels');
    if (!labels) return;
    const scale = view === piano ? pianoPx : px;
    const offset = view === piano ? clip()?.start ?? 0 : 0;
    const stride = 4 * Math.max(1,2 ** Math.ceil(Math.log2(32 / (scale * 4))));
    const start = Math.max(offset, offset+(view.scroll.scrollLeft - 100)/scale);
    const first = Math.ceil(start / stride) * stride;
    const count = Math.ceil((view.scroll.clientWidth + 300) / (stride*scale));
    const key = first + '-' + count;
    if (key === labels.dataset.key) return;
    labels.dataset.key = key;
    let html = '';
    for (let i = 0; i < count; i++) {
      const n = first + i*stride;
      html += `<span class="pg-label" style="left:${(n-offset)*scale}px">${1+n/4}</span>`;
    }
    labels.innerHTML = html;
  }
  function extent() {
    let endBeat = s.project.loop_end;
    for (const t of s.project.tracks) for (const c of t.clips) endBeat = Math.max(endBeat, end(c));
    return Math.max(4, endBeat);
  }
  function drawArrangement() {
    const p = s.project, solo = p.tracks.some(t => t.solo);
    const beats = Math.max(64, Math.ceil((extent() + 16) / 4) * 4, Math.ceil(arrange.scroll.clientWidth / px));
    const rows = p.tracks.map((t, i) =>
      `<div class="pg-row ${i===s.track?'active':''} ${t.mute || (solo&&!t.solo)?'quiet':''}" data-track="${i}" style="--tone:${tone(t)}">
      ${strip(t,i,s.armed===i)}
      <div class="pg-lane" title="${t.instrument==='audio'?'Double-click to import audio':'Double-click or drag to create a MIDI region'}">
        ${t.clips.map((c,j) => `<div class="pg-clip ${i===s.track && j===s.clip?'selected':''}"
          data-clip="${j}" style="${layout(c.start,c.length,px)}" title="${esc(c.name)} • Drag to move • Option/Alt-drag to copy">
          <i data-edge="start"></i><div class="pg-caption">${esc(c.name)}</div><canvas></canvas><i data-edge="end"></i></div>`).join('')}
      </div></div>`).join('');
    arrange.scroll.innerHTML = `<div class="pg-sheet" style="width:${HEAD + beats * px}px;--grid:${grid(px)}">${ruler(false)}${rows}</div>`;
    for (const canvas of arrange.scroll.querySelectorAll('canvas')) {
      const c = p.tracks[+canvas.closest('.pg-row').dataset.track].clips[+canvas.parentNode.dataset.clip];
      drawRegion(canvas, c, s.assets[c.asset], p.bpm, px);
    }
    labelRuler(arrange);
    meters = Array.from(arrange.scroll.querySelectorAll('.pg-meter'));
  }
  function drawPiano() {
    if (s.panel !== 'piano') { noteIndex = -1; return; }
    const c = clip();
    if (lastClip !== c) noteIndex = -1;
    const fresh = lastClip !== c || !piano.scroll.querySelector('.pg-sheet');
    lastClip = c;
    const isMidi = midi(), drums = track()?.instrument === 'drums';
    let bar = piano.root.querySelector('.pg-notebar');
    if (!bar) {
      bar = document.createElement('div');
      bar.className = 'pg-notebar';
      piano.root.prepend(bar);
    }
    const n = note();
    const velocity = Math.round((n?.velocity ?? noteVelocity)*127);
    bar.innerHTML = `<b>Piano Roll</b><span class="pg-spacer">${isMidi?esc(c.name):''}</span>
      ${isMidi?`<span>${n ? keyName(n.pitch,drums) : 'Click to draw • Right-click to erase'}</span>
      <label>Velocity <input type="range" data-key="velocity" min="1" max="127" value="${velocity}"><output>${velocity}</output></label>
      ${action('quantize','Quantize region to snap grid','Quantize')}
      ${action('out','Zoom out','−')}${action('in','Zoom in','+')}`:''}
      ${action('close','Close piano roll','×')}`;
    if (!isMidi) {
      piano.cursor.hidden = true;
      piano.scroll.innerHTML = `<div class="pg-empty">Select a MIDI region to edit notes. ${track() && track().instrument !== 'audio'?action('create','Create MIDI region at playhead','Create region'):''}</div>`;
      return;
    }
    if (fresh) pianoPx = clamp((piano.scroll.clientWidth - KEY_HEAD - 10) / c.length, 24, 230);
    const byPitch = Array.from({length:128},() => []);
    c.notes.forEach((n,i) => {
      byPitch[n.pitch]?.push(`<div data-note="${i}" class="pg-note ${i===noteIndex?'selected':''}" style="${layout(n.start,n.length,pianoPx)};opacity:${.56+.44*n.velocity}" title="${keyName(n.pitch,drums)} • Velocity ${Math.round(127*n.velocity)}">${handles}</div>`);
    });
    let rows = '';
    for (let pitch = 127; pitch >= 0; pitch--) {
      const black = [1,3,6,8,10].includes(pitch%12);
      const label = drums && drumKeys[pitch] || (pitch%12 === 0 ? keyName(pitch) : '');
      rows += `<div class="pg-row ${black?'black':''} ${pitch%12?'':'octave'}" data-pitch="${pitch}">
        <div class="pg-key" title="${keyName(pitch,drums)}">${label}</div><div class="pg-lane">${byPitch[pitch].join('')}</div></div>`;
    }
    piano.scroll.innerHTML = `<div class="pg-sheet" style="width:${KEY_HEAD + c.length*pianoPx}px;--grid:${grid(pianoPx,c.start)};--tone:${tone(track())}">${ruler(true)}${rows}</div>`;
    labelRuler(piano);
    if (fresh) {
      const middle = c.notes.length ? c.notes.reduce((v,n) => v+n.pitch,0) / c.notes.length : drums?40:62;
      piano.scroll.scrollTop = (127-middle)*KEY_H - piano.scroll.clientHeight/2 + 30;
      piano.scroll.scrollLeft = 0;
    }
  }
  function place({cursor,scroll}, x, head) {
    const local = Math.round(x-scroll.scrollLeft);
    cursor.hidden = local < 0 || local >= scroll.clientWidth-head;
    cursor.style.transform = 'translateX(' + (head+local) + 'px)';
  }
  function updateCursors(beat) {
    beat = dragBeat ?? beat;
    place(arrange, beat*px, HEAD);
    if (s.panel === 'piano' && midi()) {
      const local = beat - clip().start;
      place(piano, local >= clip().length ? -1 : local*pianoPx, KEY_HEAD);
    }
  }
  function tick(beat, levels = []) {
    if (beat !== lastBeat && follow && dragBeat === undefined) {
      const scroll = arrange.scroll;
      const width = scroll.clientWidth - HEAD;
      const pos = beat * px - scroll.scrollLeft;
      if (pos < 0 || pos >= width - 8) scroll.scrollLeft = Math.max(0, beat*px - width*.15);
    }
    lastBeat = beat;
    lastLevels = levels;
    updateCursors(beat);
    meters.forEach((m,i) => {
      const fraction = clamp(1 + 20 * Math.log10(levels[i] || 1e-6) / 52, 0, 1);
      m.style.clipPath = 'inset(0 ' + (100 - 100*fraction) + '% 0 0)';
    });
  }
  function render() {
    drawArrangement(); drawPiano(); tick(s.beat,lastLevels);
  }

  function createRegion(start = snap(s.beat), length = 4) {
    const t = track();
    if (!t || t.instrument === 'audio') return s.message('Select an instrument track first.');
    s.clip = t.clips.push({name:t.name, start:Math.max(0,start), length, asset:null, offset:0, notes:[]}) - 1;
    noteIndex = -1;
    s.change();
    if (s.panel !== 'piano') s.showPanel('piano');
  }
  function quantize() {
    const c = clip();
    if (!midi() || !c.notes.length) return s.message('Select a MIDI region with notes to quantize.');
    if (!s.snap) return s.message('Choose a snap division first.');
    for (const n of c.notes) {
      n.start = clamp(snap(c.start + n.start)-c.start, 0, Math.max(0,c.length - MIN));
      n.length = Math.min(n.length,c.length-n.start);
    }
    s.change();
    s.message('Quantized ' + c.notes.length + (c.notes.length === 1 ? ' note.' : ' notes.'));
  }
  function split() {
    const c = clip(), at = snap(s.beat);
    if (!c || at <= c.start || at >= end(c)) return s.message('Place the playhead inside a selected region to split.');
    const left = sliceRegion(c,c.start,at,s.project.bpm);
    const right = sliceRegion(c,at,end(c),s.project.bpm);
    track().clips.splice(s.clip,1,left,right);
    s.clip++; noteIndex = -1;
    s.change();
  }
  function duplicate() {
    const c = clip(), n = note();
    if (!c) return s.message('Select a region to duplicate.');
    if (n) {
      if (end(n) >= c.length - MIN) return s.message('There is no room after this note. Extend the region first.');
      noteIndex = c.notes.push({...n,start:end(n),length:Math.min(n.length,c.length-end(n))})-1;
    } else {
      s.clip = track().clips.push({...c,start:end(c),notes:c.notes.map(n=>({...n}))})-1;
    }
    s.change();
  }
  function remove() {
    const c = clip();
    if (!c) return s.message('Select a region or note to delete.');
    if (note()) {
      c.notes.splice(noteIndex,1);
      noteIndex = -1;
    } else {
      track().clips.splice(s.clip,1);
      s.clip = -1;
    }
    s.change();
  }
  function zoom(factor, at) {
    const scroll = arrange.scroll;
    const pivot = clamp(at ?? s.beat*px - scroll.scrollLeft,0,Math.max(0,scroll.clientWidth-HEAD));
    const beat = (scroll.scrollLeft + pivot) / px;
    px = clamp(px * factor, .001, 200);
    render();
    scroll.scrollLeft = beat * px - pivot;
    updateCursors(s.beat);
  }
  function fit() {
    px = clamp((arrange.scroll.clientWidth - HEAD - 14) / extent(), .001, 200);
    arrange.scroll.scrollLeft = 0;
    render();
  }
  function rename(el, i) {
    const t = s.project.tracks[i];
    const input = document.createElement('input');
    input.className = 'pg-rename';
    input.value = t.name;
    input.maxLength = 120;
    input.setAttribute('aria-label','Track name');
    el.replaceWith(input);
    input.focus(); input.select();
    input.onkeydown = e => {
      e.stopPropagation();
      if (e.key === 'Escape') input.value = t.name;
      if (e.key === 'Enter' || e.key === 'Escape') { e.preventDefault(); input.blur(); }
    };
    input.onblur = () => {
      const name = input.value.trim();
      if (name && name !== t.name) { t.name = name; s.change(); }
      else s.refresh();
    };
  }
  function setRange(e) {
    const p = s.project, band = e.target.closest('.pg-cycle-band');
    const el = band.querySelector('.pg-cycle');
    const on = e.target.closest('.pg-cycle'), edge = e.target.dataset.edge;
    const anchor = Math.max(0, snap(position(e,band,px)));
    const unit = Math.max(MIN, s.snap || .25);
    let a = p.loop_start, b = p.loop_end;
    drag(e,(dx,_,event) => {
      const next = Math.max(0, snap(position(event,band,px)));
      if (edge === 'start') a = clamp(next, 0, b - Math.min(unit,b-a));
      else if (edge === 'end') b = Math.max(a + unit,next);
      else if (on) {
        a = Math.max(0,snap(p.loop_start + dx/px));
        b = a + p.loop_end - p.loop_start;
      } else {
        a = Math.min(anchor,next); b = Math.max(a+unit,anchor,next);
      }
      el.style.cssText = layout(a,b-a,px);
      el.classList.remove('off');
    }, moved => {
      if (moved) { p.cycle = true; p.loop_start = a; p.loop_end = b; }
      else if (on) p.cycle = !p.cycle;
      else { p.cycle = true; p.loop_start = anchor; p.loop_end = anchor + 4; }
      s.change();
    });
  }
  function movePlayhead(e, isPiano) {
    const ruler = e.target.closest('.pg-ruler');
    const origin = isPiano ? clip().start : 0, scale = isPiano ? pianoPx : px;
    const seek = evt => clamp(snap(position(evt,ruler,scale)+origin),origin,isPiano?end(clip()):Infinity);
    dragBeat = seek(e);
    updateCursors(dragBeat);
    drag(e,(_,__,evt) => { dragBeat=seek(evt); updateCursors(dragBeat); },() => {
      const beat = dragBeat;
      dragBeat = undefined;
      s.seek(beat);
    });
  }
  function arrangeDown(e) {
    if (e.button !== 0 || e.target.closest('button,input')) return;
    if (e.target.closest('.pg-cycle-band')) return setRange(e);
    if (e.target.closest('.pg-ruler')) return movePlayhead(e,false);
    const row = e.target.closest('[data-track]');
    if (!row) return;
    const i = +row.dataset.track, t = s.project.tracks[i];
    const region = e.target.closest('.pg-clip'), lane = e.target.closest('.pg-lane');
    if (!lane) {
      if (e.target.closest('.pg-name') && repeat(e,'name'+i)) { e.preventDefault(); return rename(e.target,i); }
      select(i);
      s.refresh(); return;
    }
    if (!region) {
      select(i);
      const anchor = Math.max(0, snap(position(e,lane,px)));
      if (repeat(e,'lane'+i)) {
        if (t.instrument === 'audio') { s.seek(anchor); s.importAudio(); }
        else createRegion(anchor);
        return;
      }
      let ghost, a, b;
      drag(e,(_,__,evt) => {
        if (t.instrument === 'audio') return;
        if (!ghost) {
          ghost = document.createElement('div');
          ghost.className = 'pg-clip pg-ghost';
          lane.append(ghost);
        }
        const next = Math.max(0,snap(position(evt,lane,px)));
        a = Math.min(next, anchor); b = Math.max(next, anchor, a + Math.max(MIN,s.snap));
        ghost.style.cssText = layout(a,b-a,px);
      },() => {
        if (ghost) createRegion(a,b-a);
        else { s.seek(anchor); s.refresh(); }
      });
      return;
    }
    const j = +region.dataset.clip, c = t.clips[j], edge = e.target.dataset.edge;
    select(i,j);
    if (repeat(e,'region'+i+':'+j) && !c.asset) {
      if (s.panel !== 'piano') s.showPanel('piano');
      else s.refresh();
      return;
    }
    const copy = e.altKey && !edge;
    let target = i, start = c.start, stop = end(c), ghost;
    drag(e,(dx,dy) => {
      if (!ghost) {
        if (copy) {
          ghost = region.cloneNode(true);
          lane.append(ghost);
          drawRegion(ghost.querySelector('canvas'), c, s.assets[c.asset], s.project.bpm, px);
        } else ghost = region;
        ghost.classList.add('pg-ghost');
      }
      const asset = c.asset && s.assets[c.asset], rate = s.project.bpm/60;
      if (edge === 'start') {
        const earliest = c.asset ? Math.max(0,c.start-c.offset*rate) : 0;
        start = clamp(snap(c.start + dx/px),earliest,end(c) - Math.min(MIN,c.length));
      } else if (edge === 'end') {
        const latest = asset ? c.start+(asset.duration-c.offset)*rate : Infinity;
        stop = clamp(snap(end(c) + dx/px), c.start+MIN, latest);
      } else {
        start = Math.max(0,snap(c.start+dx/px)); stop = start+c.length;
        const dest = clamp(i + Math.round(dy/TRACK_H),0,s.project.tracks.length-1);
        target = (s.project.tracks[dest].instrument === 'audio') === !!c.asset ? dest : i;
        const nextLane = arrange.scroll.querySelector('[data-track="'+target+'"] .pg-lane');
        if (ghost.parentNode !== nextLane) nextLane.append(ghost);
      }
      ghost.style.cssText = layout(start,stop-start,px);
    }, moved => {
      if (!moved) return s.refresh();
      if (edge) t.clips[j] = sliceRegion(c,start,stop,s.project.bpm);
      else if (!copy && target === i) c.start = start;
      else {
        if (!copy) t.clips.splice(j,1);
        const dest = s.project.tracks[target];
        select(target,dest.clips.push({...c,start,notes:c.notes.map(n=>({...n}))})-1);
      }
      s.change();
    });
  }
  function pianoDown(e) {
    if (e.button !== 0 || e.target.closest('button,input')) return;
    if (e.target.closest('.pg-ruler')) return movePlayhead(e,true);
    const row = e.target.closest('[data-pitch]'), c = clip();
    if (!row || !c) return;
    const pitch = +row.dataset.pitch, lane = row.querySelector('.pg-lane');
    if (e.target.closest('.pg-key')) { s.preview(pitch,noteVelocity); return; }
    let el = e.target.closest('.pg-note');
    const add = !el, edge = e.target.dataset.edge;
    const start = clamp(snapNote(position(e,lane,pianoPx)),0,Math.max(0,c.length-MIN));
    const n = add ? {pitch,start,length:Math.min(noteLength,c.length-start),velocity:noteVelocity} :
      c.notes[+el.dataset.note];
    if (add) {
      el = document.createElement('div'); el.className = 'pg-note'; lane.append(el);
      el.style.cssText = layout(n.start,n.length,pianoPx);
    }
    const next = {...n};
    s.preview(n.pitch,n.velocity);
    drag(e,(dx,dy) => {
      if (add || edge === 'end') {
        next.length = clamp(snapNote((add ? start : end(n))+dx/pianoPx) - n.start, Math.min(MIN,c.length-n.start), c.length-n.start);
      } else if (edge === 'start') {
        next.start = clamp(snapNote(n.start+dx/pianoPx),0,end(n)-Math.min(MIN,n.length));
        next.length = end(n)-next.start;
      } else {
        next.start = clamp(snapNote(n.start+dx/pianoPx),0,c.length-n.length);
        const p = clamp(n.pitch-Math.round(dy/KEY_H),0,127);
        if (p !== next.pitch) {
          next.pitch = p;
          piano.scroll.querySelector('[data-pitch="'+p+'"] .pg-lane').append(el);
          s.preview(p,next.velocity);
        }
      }
      el.style.cssText = layout(next.start,next.length,pianoPx);
    }, moved => {
      if (add) noteIndex = c.notes.push(next)-1;
      else { noteIndex = +el.dataset.note; Object.assign(n,next); }
      noteVelocity = next.velocity;
      noteLength = next.length;
      if (moved || add) s.change();
      else s.refresh();
    });
  }
  function onInput(e) {
    const key = e.target.dataset.key;
    if (!key) return;
    const val = +e.target.value;
    if (key === 'velocity') {
      const n = note();
      noteVelocity = val/127;
      e.target.nextElementSibling.value = val;
      if (n) n.velocity = noteVelocity;
    } else {
      const i = +e.target.closest('.pg-row').dataset.track;
      s.project.tracks[i][key] = val;
      if (key === 'pan') {
        e.target.parentElement.style.setProperty('--turn',(val*136)+'deg');
        e.target.title = 'Pan • ' + balance(val);
      } else e.target.title = 'Volume • ' + db(val);
    }
    s.live();
  }
  function onAction(e) {
    const key = e.target.closest('button')?.dataset.action;
    if (!key) return;
    if (key === 'follow') {
      follow = !follow;
      lastBeat = undefined;
      render();
      return;
    }
    if (key === 'quantize') return quantize();
    if (key === 'close') return s.showPanel('');
    if (key === 'create') return createRegion();
    if (key === 'out' || key === 'in') {
      const origin = piano.scroll.scrollLeft / pianoPx;
      pianoPx = clamp(pianoPx * (key === 'out' ? .75 : 4/3), 12, 300);
      drawPiano();
      piano.scroll.scrollLeft = origin * pianoPx;
      updateCursors(s.beat); return;
    }
    const i = +e.target.closest('[data-track]').dataset.track, t = s.project.tracks[i];
    if (key === 'arm') {
      select(i);
      s.armed = s.armed === i ? -1 : i;
      s.refresh();
    } else {
      t[key] = !t[key]; s.change();
    }
  }
  for (const v of [arrange,piano]) {
    const onScroll = () => { updateCursors(s.beat); labelRuler(v); };
    v.scroll.addEventListener('scroll', onScroll, {passive:true});
    new ResizeObserver(onScroll).observe(v.scroll);
    v.root.addEventListener('mousedown', v === arrange ? arrangeDown : pianoDown);
    v.root.addEventListener('click', onAction);
    v.root.addEventListener('input', onInput);
    v.root.addEventListener('change', e => { if (e.target.dataset.key) s.change(); });
  }
  arrange.root.addEventListener('wheel',e => {
    if ((!e.ctrlKey && !e.metaKey) || !e.deltaY) return;
    e.preventDefault();
    const pivot = e.clientX - arrange.root.getBoundingClientRect().left - HEAD;
    zoom(Math.exp(clamp(-e.deltaY*.01,-.2,.2)),pivot);
  }, {passive:false});
  piano.root.addEventListener('contextmenu',e => {
    const el = e.target.closest('.pg-note');
    if (!el) return;
    e.preventDefault();
    noteIndex = +el.dataset.note;
    remove();
  });
  return {
    render,tick,zoom,fit,split,duplicate,remove,createRegion,quantize,
    focusNote:() => !!note(),
    escape:() => { noteIndex = -1; s.refresh(); },
  };
}
