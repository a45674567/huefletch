// Keep the Linux preset workspace entirely separate from live edits.
const layout = /*KEYS*/;
const rails = new Map();
for (const spec of cfg.controls.filter(c => layout[c.id])) {
 const row = document.createElement('div');
 row.className = 'rail';
 const include = document.createElement('input');
 include.type = 'checkbox';
 include.setAttribute('aria-label', 'Include ' + spec.label);
 const title = document.createElement('label');
 title.textContent = spec.label;
 const keycap = document.createElement('kbd');
 keycap.textContent = layout[spec.id];
 const slider = document.createElement('input');
 slider.id = title.htmlFor = 'rail-' + spec.id;
 slider.type = 'range';
 slider.min = spec.id === 'Exposure' ? -5 : -100;
 slider.max = -Number(slider.min);
 slider.step = spec.id === 'Exposure' ? 0.01 : 1;
 const output = document.createElement('output');
 output.htmlFor.add(slider.id);
 const render = () => {
  output.textContent = Number(slider.value).toFixed(spec.id === 'Exposure' ? 2 : 0);
  row.classList.toggle('included', include.checked);
 };
 slider.value = 0;
 slider.oninput = () => { include.checked = true; render() };
 include.onchange = render;
 row.append(include, keycap, title, slider, output);
 const presence = ['Texture','Clarity','Dehaze','Vibrance','Saturation'].includes(spec.id);
 $(presence ? 'presenceGroup' : 'toneGroup').append(row);
 rails.set(layout[spec.id], {spec, row, slider, include, render});
 render();
}
let dial;
function dropDial(){
 if (dial) dial.row.classList.remove('held');
 dial = null;
}
window.addEventListener('blur', dropDial);
window.addEventListener('keyup', e => {if (rails.get(e.key.toUpperCase()) === dial) dropDial()});
window.addEventListener('keydown', e => {
 if (!['XMP','Sliders'].includes(tab) || e.metaKey || e.altKey || e.ctrlKey ||
     /TEXTAREA|SELECT/.test(e.target.tagName) || e.target.type === 'text' || $('dialog').open) return;
 const next = rails.get(e.key.toUpperCase());
 if (!next || (tab === 'Sliders' && !ticket)) return;
 e.stopImmediatePropagation();
 e.preventDefault();
 if (e.repeat || wait) return;
 dropDial();
 dial = next;
 next.row.classList.add('held');
 if (tab === 'Sliders' && current().id !== dial.spec.id) {
  queued = [0,0,0];
  $('control').value = dial.spec.id;
  values = []; paint();
 }
}, true);
window.addEventListener('wheel', e=>{
 if (!dial || !e.deltaY || !['XMP','Sliders'].includes(tab)) return;
 e.preventDefault();
 e.stopImmediatePropagation();
 const d = -Math.sign(e.deltaY) * (profile.preferences.reverse ? -1 : 1);
 if (tab === 'Sliders') { if (ticket) move(0,0,d,e.shiftKey); return }
 const {slider,spec} = dial;
 slider.value = Number(slider.value) + d * (e.shiftKey ? spec.coarse : spec.normal);
 slider.oninput();
}, {capture:true,passive:false});
on('clearXmp', async ()=>{
 if (!await ask('Clear all preset adjustments?', 'Reset')) return;
 for (const {slider, include, render} of rails.values()){
  slider.value = 0; include.checked = false; render();
 }
 note('Preset adjustments cleared.');
});
on('writeXmp', async ()=>{
 const values = {};
 for (const {spec,slider,include} of rails.values()) if (include.checked) values[spec.id]=Number(slider.value);
 ensure(Object.keys(values).length,'Select at least one adjustment.');
 note((await send({native:'xmp',title:$('presetTitle').value,values})).message);
});
