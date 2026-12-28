const paths={
 side:'M3 4h18v16H3z M9 4v16',
 mix:'M5 3v9m0 4v5 M12 3v3m0 4v11 M19 3v11m0 4v3 M2 12h6v4H2z M9 6h6v4H9z M16 14h6v4h-6z',
 roll:'M2 5h20v14H2z M7 5v14m5-14v14m5-14v14 M7 6v6m5-6v6m5-6v6',
 back:'M12 6 3 12l9 6z M21 6l-9 6 9 6z',next:'M3 6l9 6-9 6z M12 6l9 6-9 6z',play:'M6 4l13 8-13 8z',stop:'M5 5h14v14H5z',
 record:'M20 12a8 8 0 1 0-16 0 8 8 0 1 0 16 0',
 cycle:'M16 2l4 4-4 4 M20 6H7q-4 0-4 4v2 M8 22l-4-4 4-4 M4 18h13q4 0 4-4v-2',
 metro:'M4 20 10 4h4l6 16z M10 16 21 4M7 16h10',
 share:'M4 13v7h16v-7 M12 15V3 M7 8l5-5 5 5',
 import:'M4 13v7h16v-7 M12 3v12 M7 10l5 5 5-5',
 plus:'M4 12h16 M12 4v16',
 undo:'M9 5 4 10l5 5 M4 10h10q6 0 6 6v3',redo:'M15 5l5 5-5 5 M20 10H10q-6 0-6 6v3',
 cut:'M8 8l13 12 M8 16 21 4 M9 6a3 3 0 1 0-6 0 3 3 0 1 0 6 0 M9 18a3 3 0 1 0-6 0 3 3 0 1 0 6 0',
 copy:'M8 8h12v13H8z M4 16V3h11',trash:'M4 6h16 M9 6V3h6v3 M6 6l1 15h10l1-15 M10 10v7m4-7v7',
 fit:'M4 4v16m16-16v16 M10 9l-3 3 3 3m4-6 3 3-3 3 M7 12h10',
 help:'M22 12a10 10 0 1 0-20 0 10 10 0 1 0 20 0 M9 9a3 3 0 1 1 5 2q-2 1-2 3 M12 17h.1',
 out:'M16 16l5 5 M18 10a8 8 0 1 0-16 0 8 8 0 1 0 16 0 M7 10h6'
}
paths.in=paths.out+' M10 7v6'
for(const el of document.querySelectorAll('[data-icon]')){
 const id=el.dataset.icon,fill=['back','next','play','stop','record'].includes(id)?'currentColor':'none'
 const size=el.closest('.control')?18:15
 const svg='<svg aria-hidden="true" viewBox="0 0 24 24" width="'+size+'" height="'+size+'" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.8" fill="'+fill+'"><path d="'+paths[id]+'"/></svg>'
 el.insertAdjacentHTML('afterbegin',svg)
}
