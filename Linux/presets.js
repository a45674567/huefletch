// Live Sliders use the same key assignments as the native preset editor.
const layout = /*KEYS*/;
const rails = new Map(Object.entries(layout).map(([id,key]) => [key,{id}]));
let dial;
function dropDial(){dial = null}
window.addEventListener('blur', dropDial);
window.addEventListener('keyup', e => {if (rails.get(e.key.toUpperCase()) === dial) dropDial()});
window.addEventListener('keydown', e => {
 if (tab!=='Sliders' || e.metaKey || e.altKey || e.ctrlKey ||
     /TEXTAREA|SELECT/.test(e.target.tagName) || e.target.type === 'text' || $('dialog').open) return;
 const next = rails.get(e.key.toUpperCase());
 if (!next || (tab === 'Sliders' && !ticket)) return;
 e.stopImmediatePropagation();
 e.preventDefault();
 if (e.repeat || wait) return;
 dropDial();
 dial = next;
 if (tab === 'Sliders' && current().id !== dial.id) {
  queued = [0,0,0];
  $('control').value = dial.id;
  values = []; paint();
 }
}, true);
window.addEventListener('wheel', e=>{
 if (!dial || !e.deltaY || tab!=='Sliders') return;
 e.preventDefault();
 e.stopImmediatePropagation();
 const d = -Math.sign(e.deltaY) * (profile.preferences.reverse ? -1 : 1);
 if (ticket) move(0,0,d,e.shiftKey);
}, {capture:true,passive:false});
