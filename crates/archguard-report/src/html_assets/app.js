(function () {
  "use strict";
  function boot() {
    var root = document.getElementById("ag-app");
    var core = window.AG_CORE;
    if (!root || !core) {
      return;
    }
    var data = core.parsePayload();
    if (!data) {
      return;
    }
    var lang = (data.meta && data.meta.initial_lang) === "de" ? "de" : "en";
    core.clear(root);
    root.appendChild(
      core.el("header", { className: "ag-header" }, [
        core.el("h1", { text: data.meta ? data.meta.project : core.t(lang, "appTitle") })
      ])
    );
  }
  if (document.readyState === "loading") {
    document.addEventListener("DOMContentLoaded", boot);
  } else {
    boot();
  }
})();
