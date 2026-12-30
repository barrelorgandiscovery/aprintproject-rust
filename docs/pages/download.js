(function () {
  var api = "https://api.github.com/repos/barrelorgandiscovery/aprintproject-rust/releases/latest";
  fetch(api)
    .then(function (response) {
      if (!response.ok) {
        throw new Error("release");
      }
      return response.json();
    })
    .then(function (release) {
      (release.assets || []).forEach(function (asset) {
        var name = asset.name || "";
        var key = "";
        if (name.indexOf("linux-x86_64") !== -1) {
          key = "linux";
        } else if (name.indexOf("windows-x86_64") !== -1) {
          key = "windows";
        } else if (name.indexOf("macos-aarch64") !== -1) {
          key = "macos";
        }
        if (!key || !asset.browser_download_url) {
          return;
        }
        var link = document.querySelector('[data-download="' + key + '"]');
        if (link) {
          link.href = asset.browser_download_url;
        }
      });
    })
    .catch(function () {});
})();
