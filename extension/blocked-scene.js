export function installBlockScene(element, labels) {
  element.classList.add("focus-scene", "block-scene");
  element.innerHTML = '<div class="block-floor"></div>' +
    '<div class="block-gate"><i></i><i></i><i></i></div><div class="block-impact"></div>' +
    '<div class="block-work"><i></i><i></i><i></i><strong>✓</strong></div>' +
    [0, 1, 2].map(n => '<div class="block-tab block-tab-' + n + '">' +
      '<div class="block-tab-bar"><i></i><span></span><b>×</b></div>' +
      '<div class="block-tab-body"><i></i><i></i><i></i></div><div class="block-stopped"></div>' +
      '</div>').join("");
  const fallback = ["example.com", "example.org", "example.net"];
  element.querySelectorAll(".block-tab-bar span").forEach((node, i) => {
    node.textContent = labels[i] || fallback[i];
  });

  const reduced = matchMedia("(prefers-reduced-motion: reduce)");
  let timer;
  function stop() {
    clearTimeout(timer);
    element.classList.remove("block-playing");
  }
  function play() {
    stop();
    if (reduced.matches || document.hidden) return;
    void element.offsetWidth;
    element.classList.add("block-playing");
    timer = setTimeout(stop, 2060);
  }
  document.addEventListener("visibilitychange", () => { if (document.hidden) stop(); });
  reduced.addEventListener("change", stop);
  play();
  return { play };
}
