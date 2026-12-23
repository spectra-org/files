// support.js: a small stand-in for the design canvas runtime (the canvas is private to the original
// account), so a plain browser renders the .dc.html boards: it evaluates the page's
// `class Component extends DCLogic { renderVals() }` and expands {{path}}, <sc-for> and <sc-if>.
class DCLogic { constructor() { this.props = {}; this.state = {}; } setState() {} }
window.DCLogic = DCLogic;
function lookup(path, scope) {
  let v = scope;
  for (const k of path.trim().split('.')) { if (v == null) return ''; v = v[k]; }
  return v == null ? '' : v;
}
const whole = /^\s*\{\{([^}]*)\}\}\s*$/;
function interp(s, scope) {
  return s.replace(/\{\{([^}]*)\}\}/g, (_, e) => lookup(e, scope));
}
function expand(node, scope) {
  if (node.nodeType === 3) { if (node.nodeValue.includes('{{')) node.nodeValue = interp(node.nodeValue, scope); return; }
  if (node.nodeType !== 1) return;
  const tag = node.tagName;
  if (tag === 'SC-FOR') {
    const m = whole.exec(node.getAttribute('list') || '');
    const list = m ? lookup(m[1], scope) : [];
    const as = node.getAttribute('as') || 'item', idx = node.getAttribute('index');
    const out = document.createDocumentFragment();
    Array.from(list || []).forEach((item, i) => {
      const sc = Object.create(scope); sc[as] = item; if (idx) sc[idx] = i;
      for (const c of node.childNodes) { const d = c.cloneNode(true); out.appendChild(d); expand(d, sc); }
    });
    node.replaceWith(out); return;
  }
  if (tag === 'SC-IF') {
    const m = whole.exec(node.getAttribute('value') || '');
    const on = m ? lookup(m[1], scope) : false;
    if (!on) { node.remove(); return; }
    const out = document.createDocumentFragment();
    for (const c of Array.from(node.childNodes)) { expand(c, scope); out.appendChild(c); }
    node.replaceWith(out); return;
  }
  for (const a of Array.from(node.attributes)) if (a.value.includes('{{')) node.setAttribute(a.name, interp(a.value, scope));
  for (const c of Array.from(node.childNodes)) expand(c, scope);
}
document.addEventListener('DOMContentLoaded', () => {
  const code = document.querySelector('script[data-dc-script]');
  let vals = {};
  if (code) {
    try { const C = new Function(code.textContent + '\nreturn Component;')(); vals = new C().renderVals() || {}; }
    catch (e) { document.body.prepend(Object.assign(document.createElement('pre'), { textContent: 'overview viewer: ' + e })); }
  }
  for (const h of document.querySelectorAll('helmet')) { while (h.firstChild) document.head.appendChild(h.firstChild); h.remove(); }
  const style = document.createElement('style'); style.textContent = 'x-dc{display:block}'; document.head.appendChild(style);
  for (const dc of document.querySelectorAll('x-dc')) expand(dc, vals);
});
