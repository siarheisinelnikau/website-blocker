import { initializeI18n, t } from "./i18n.js";

const $ = id => document.getElementById(id);
const calm = matchMedia("(prefers-reduced-motion: reduce)");
$("back").addEventListener("click", () => {
  if (history.length > 1) history.back();
  else location.replace("about:blank");
});

const { localState } = await chrome.storage.local.get("localState");
const route = new URLSearchParams(location.search);
const group = localState?.groups?.find(entry => entry.id === Number(route.get("group")));
const site = route.get("site");
const domain = site === null ? undefined : group?.patterns[site]?.domain;
if (domain) {
  $("blocked-site").textContent = domain;
  $("blocked-site").hidden = false;
  $("scene-domain").textContent = domain;
}

/** Counts a statistic up from zero, unless the browser asks for reduced motion. */
function countUp(element, value) {
  const target = Number(value) || 0;
  if (calm.matches || target <= 0) {
    element.textContent = target;
    return;
  }
  const start = performance.now(), duration = Math.min(1100, 500 + target * 25);
  const step = now => {
    const progress = Math.min(1, (now - start) / duration);
    element.textContent = Math.round(target * (1 - (1 - progress) ** 3));
    if (progress < 1) requestAnimationFrame(step);
  };
  requestAnimationFrame(step);
}

async function renderStatistics() {
  const { statistics = {} } = await chrome.storage.local.get("statistics");
  countUp($("wins"), statistics.total ?? 0);
  countUp($("today-wins"), statistics.days?.[new Date().toLocaleDateString("en-CA")] ?? 0);
}

async function renderRules() {
  try {
    const status = await chrome.runtime.sendMessage({ command: "status" });
    if (status?.active?.length) $("rules").textContent = t("Blocked by your list: {}", status.active.join(" · "));
  } catch {
    // The local explanation remains available while the extension worker is unavailable.
  }
}

const breathe = $("breathe"), breathStatus = $("breath-status"), notice = document.querySelector(".block-notice");
let timers = [];
function stopBreathing(completed = false) {
  timers.forEach(clearTimeout);
  timers = [];
  breathe.setAttribute("aria-pressed", "false");
  delete notice.dataset.breathing;
  breathStatus.hidden = !completed;
  breathStatus.textContent = completed ? t("A little clearer. Choose your next small step.") : "";
}
breathe.addEventListener("click", () => {
  if (timers.length) return stopBreathing();
  breathe.setAttribute("aria-pressed", "true");
  // The orb grows for each breath in and settles for each breath out, three seconds apiece.
  notice.dataset.breathing = "";
  breathStatus.hidden = false;
  [
    "Breathe in. Let your shoulders soften.",
    "Breathe out. You have time.",
    "One more breath in. Just be here.",
    "And breathe out. One thing at a time.",
  ].forEach((text, index) => {
    if (!index) breathStatus.textContent = t(text);
    else timers.push(setTimeout(() => { breathStatus.textContent = t(text); }, index * 3000));
  });
  timers.push(setTimeout(() => stopBreathing(true), 12000));
});
document.addEventListener("visibilitychange", () => { if (document.hidden) stopBreathing(); });

await initializeI18n(() => { void renderRules(); });
let visit = sessionStorage.getItem("blocked-visit");
if (!visit || performance.getEntriesByType("navigation")[0]?.type !== "reload") visit = crypto.randomUUID();
sessionStorage.setItem("blocked-visit", visit);
try {
  await chrome.runtime.sendMessage({ command: "attempt", visit });
} catch {
  // The notice remains usable if the extension worker cannot record this visit.
}
await Promise.all([renderStatistics(), renderRules()]);
