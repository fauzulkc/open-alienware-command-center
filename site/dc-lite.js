// dc-lite: renders the site's page template with React, standalone (no build step, no editor runtime).
//
// The page (site/page.dc.html) is a template plus a `Component` class:
//   {{path}}                      a value from renderVals() (or a loop variable), in text or in an attribute
//   <sc-for list="{{xs}}" as="x"> its children once per item, with `x` in scope
//   <sc-if value="{{flag}}">      its children only when the value is truthy
//   onClick="{{fn}}"              a whole-attribute hole passes the value itself (a function, a boolean)
// `Component extends DCLogic` is a React class component: state, setState, forceUpdate, props, and
// componentDidMount / componentWillUnmount as usual; render() is this file's, from renderVals().
(function () {
  'use strict';
  var R = window.React;

  var ATTR = {
    class: 'className', for: 'htmlFor', tabindex: 'tabIndex', colspan: 'colSpan', rowspan: 'rowSpan',
    crossorigin: 'crossOrigin', readonly: 'readOnly', maxlength: 'maxLength', srcset: 'srcSet',
    datetime: 'dateTime', autocomplete: 'autoComplete', contenteditable: 'contentEditable',
    spellcheck: 'spellCheck', autoplay: 'autoPlay', playsinline: 'playsInline', allowfullscreen: 'allowFullScreen',
    fetchpriority: 'fetchPriority', referrerpolicy: 'referrerPolicy', onclick: 'onClick',
    onmouseenter: 'onMouseEnter', onmouseleave: 'onMouseLeave', onkeydown: 'onKeyDown', oninput: 'onInput',
    onchange: 'onChange', onfocus: 'onFocus', onblur: 'onBlur', onpointerdown: 'onPointerDown',
    onpointerup: 'onPointerUp', onpointermove: 'onPointerMove'
  };
  var camel = function (s) { return s.replace(/-([a-z])/g, function (_, c) { return c.toUpperCase(); }); };
  var propName = function (n) {
    if (ATTR[n]) return ATTR[n];
    if (n.indexOf('aria-') === 0 || n.indexOf('data-') === 0) return n;
    if (n.indexOf('-') >= 0 || n.indexOf(':') >= 0) return camel(n.replace(':', '-'));
    return n;
  };

  // "a: b; c: calc(1px; 2px)" → { a: 'b', c: '...' }; custom properties keep their name. Memoised: the same
  // strings come back on every render.
  var styleCache = new Map();
  function styleObj(str) {
    var hit = styleCache.get(str);
    if (hit) return hit;
    var o = {}, depth = 0, cur = '';
    var add = function (d) {
      var i = d.indexOf(':');
      if (i < 0) return;
      var k = d.slice(0, i).trim(), v = d.slice(i + 1).trim();
      if (k) o[k.indexOf('--') === 0 ? k : camel(k)] = v;
    };
    for (var j = 0; j < str.length; j++) {
      var ch = str[j];
      if (ch === '(') depth++;
      else if (ch === ')') depth--;
      if (ch === ';' && depth === 0) { add(cur); cur = ''; } else cur += ch;
    }
    add(cur);
    if (styleCache.size > 4000) styleCache.clear();
    styleCache.set(str, o);
    return o;
  }

  var HOLE = /\{\{([^}]*)\}\}/g, WHOLE = /^\{\{([^}]*)\}\}$/;
  function get(scope, path) {
    path = path.trim();
    if (path === 'true') return true;
    if (path === 'false') return false;
    var v = scope, parts = path.split('.');
    for (var i = 0; i < parts.length; i++) { if (v == null) return undefined; v = v[parts[i]]; }
    return v;
  }
  function interp(str, scope) {
    var m = WHOLE.exec(str);
    if (m) return get(scope, m[1]);
    return str.replace(HOLE, function (_, p) { var v = get(scope, p); return v == null ? '' : String(v); });
  }

  // The template, compiled once into plain objects.
  function compile(node) {
    var out = [];
    node.childNodes.forEach(function (c) {
      if (c.nodeType === 3) { out.push({ t: 'text', raw: c.nodeValue, hole: c.nodeValue.indexOf('{{') >= 0 }); return; }
      if (c.nodeType !== 1) return;
      var tag = c.localName;
      if (tag === 'sc-for') { out.push({ t: 'for', list: c.getAttribute('list'), as: c.getAttribute('as'), kids: compile(c) }); return; }
      if (tag === 'sc-if') { out.push({ t: 'if', value: c.getAttribute('value'), kids: compile(c) }); return; }
      var attrs = [];
      for (var i = 0; i < c.attributes.length; i++) {
        var a = c.attributes[i];
        if (a.name.indexOf('hint-') === 0) continue;
        attrs.push({ name: propName(a.name), raw: a.value, hole: a.value.indexOf('{{') >= 0, style: a.name === 'style' });
      }
      out.push({ t: 'el', tag: tag, attrs: attrs, kids: compile(c) });
    });
    return out;
  }

  function render(nodes, scope) {
    var out = [];
    for (var i = 0; i < nodes.length; i++) {
      var n = nodes[i];
      if (n.t === 'text') { out.push(n.hole ? String(interp(n.raw, scope) ?? '') : n.raw); continue; }
      if (n.t === 'if') { if (interp(n.value, scope)) out.push(R.createElement(R.Fragment, { key: i }, render(n.kids, scope))); continue; }
      if (n.t === 'for') {
        var list = interp(n.list, scope) || [];
        out.push(R.createElement(R.Fragment, { key: i }, list.map(function (item, k) {
          var inner = Object.create(scope);
          inner[n.as] = item;
          return R.createElement(R.Fragment, { key: k }, render(n.kids, inner));
        })));
        continue;
      }
      var props = { key: i };
      for (var j = 0; j < n.attrs.length; j++) {
        var a = n.attrs[j], v = a.hole ? interp(a.raw, scope) : a.raw;
        if (v === undefined || v === null) continue;
        props[a.name] = a.style ? styleObj(String(v)) : v;
      }
      out.push(n.kids.length ? R.createElement(n.tag, props, render(n.kids, scope)) : R.createElement(n.tag, props));
    }
    return out;
  }

  var TPL = null;
  class DCLogic extends R.Component {
    render() { return R.createElement(R.Fragment, null, render(TPL, this.renderVals ? this.renderVals() : {})); }
  }

  window.DCLogic = DCLogic;
  window.DCLite = {
    mount: function (Component, props, templateId, rootId) {
      TPL = compile(document.getElementById(templateId || 'dc-template').content);
      window.ReactDOM.createRoot(document.getElementById(rootId || 'app')).render(R.createElement(Component, props || {}));
    }
  };
})();
