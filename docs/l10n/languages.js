(function () {
  var order = [
    { id: "fr", label: "Français" },
    { id: "en", label: "English" },
    { id: "de", label: "Deutsch" },
    { id: "nl", label: "Nederlands" },
  ];

  function locate() {
    var path = window.location.pathname;
    var marker = "/scripting";
    var at = path.indexOf(marker);
    if (at < 0) return null;
    var prefix = path.slice(0, at);
    var rest = path.slice(at + marker.length);
    var current = "fr";
    ["en", "de", "nl"].forEach(function (id) {
      var tail = "/" + id;
      if (prefix.endsWith(tail)) {
        current = id;
        prefix = prefix.slice(0, -tail.length);
      }
    });
    return { prefix: prefix, rest: rest, current: current };
  }

  function href(loc, id) {
    var lang = id === "fr" ? "" : "/" + id;
    var rest = loc.rest;
    if (!rest) rest = "/";
    if (rest.charAt(0) !== "/") rest = "/" + rest;
    return loc.prefix + lang + "/scripting" + rest;
  }

  function mount() {
    var loc = locate();
    if (!loc) return;
    var bar = document.createElement("nav");
    bar.className = "aprint-langs";
    bar.setAttribute("aria-label", "Language");
    order.forEach(function (lang) {
      var item;
      if (lang.id === loc.current) {
        item = document.createElement("strong");
        item.textContent = lang.label;
      } else {
        item = document.createElement("a");
        item.href = href(loc, lang.id);
        item.textContent = lang.label;
        item.hreflang = lang.id;
      }
      bar.appendChild(item);
    });
    var menu = document.getElementById("mdbook-menu-bar") || document.getElementById("menu-bar");
    var buttons = menu && menu.querySelector(".right-buttons");
    if (buttons) menu.insertBefore(bar, buttons);
    else if (menu) menu.appendChild(bar);
  }

  if (document.readyState === "loading") {
    document.addEventListener("DOMContentLoaded", mount);
  } else {
    mount();
  }
})();
