import { initializeI18n, t } from "./i18n.js";

const $ = id => document.getElementById(id);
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
}

async function renderStatistics() {
  const { statistics = {} } = await chrome.storage.local.get("statistics");
  $("wins").textContent = statistics.total ?? 0;
  $("today-wins").textContent = statistics.days?.[new Date().toLocaleDateString("en-CA")] ?? 0;
}

async function renderRules() {
  try {
    const status = await chrome.runtime.sendMessage({ command: "status" });
    if (status?.active?.length) $("rules").textContent = t("Protected by {}", status.active.join(" · "));
  } catch {
    // The local explanation remains available while the extension worker is unavailable.
  }
}

const breathe = $("breathe"), breathStatus = $("breath-status");
let timers = [];
function stopBreathing(completed = false) {
  timers.forEach(clearTimeout);
  timers = [];
  breathe.setAttribute("aria-pressed", "false");
  breathStatus.hidden = !completed;
  breathStatus.textContent = completed ? t("A little clearer. Choose your next small step.") : "";
}
breathe.addEventListener("click", () => {
  if (timers.length) return stopBreathing();
  breathe.setAttribute("aria-pressed", "true");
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
