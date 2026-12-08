(function () {
  "use strict";
  var SVG_NS = "http://www.w3.org/2000/svg";

  function parsePayload() {
    var node = document.getElementById("archguard-data");
    if (!node) {
      return null;
    }
    return JSON.parse(node.textContent || "{}");
  }

  function el(tag, attrs, children) {
    var node = document.createElement(tag);
    applyAttrs(node, attrs);
    appendChildren(node, children);
    return node;
  }

  function svgEl(tag, attrs, children) {
    var node = document.createElementNS(SVG_NS, tag);
    applyAttrs(node, attrs);
    appendChildren(node, children);
    return node;
  }

  function applyAttrs(node, attrs) {
    if (!attrs) {
      return;
    }
    var keys = Object.keys(attrs);
    for (var i = 0; i < keys.length; i += 1) {
      var key = keys[i];
      var val = attrs[key];
      if (val === null || val === undefined || val === false) {
        continue;
      }
      if (key === "className") {
        node.setAttribute("class", String(val));
      } else if (key === "text") {
        node.textContent = String(val);
      } else {
        node.setAttribute(key, val === true ? "" : String(val));
      }
    }
  }

  function appendChildren(node, children) {
    if (!children) {
      return;
    }
    var list = Array.isArray(children) ? children : [children];
    for (var i = 0; i < list.length; i += 1) {
      var child = list[i];
      if (child === null || child === undefined || child === false) {
        continue;
      }
      if (typeof child === "string" || typeof child === "number") {
        node.appendChild(document.createTextNode(String(child)));
      } else {
        node.appendChild(child);
      }
    }
  }

  function clear(node) {
    while (node.firstChild) {
      node.removeChild(node.firstChild);
    }
  }

  function t(lang, key) {
    var dict = (window.AG_I18N && window.AG_I18N[lang]) || {};
    if (Object.prototype.hasOwnProperty.call(dict, key)) {
      return dict[key];
    }
    var fallback = (window.AG_I18N && window.AG_I18N.en) || {};
    return Object.prototype.hasOwnProperty.call(fallback, key) ? fallback[key] : key;
  }

  window.AG_CORE = {
    parsePayload: parsePayload,
    el: el,
    svgEl: svgEl,
    clear: clear,
    t: t
  };
})();
