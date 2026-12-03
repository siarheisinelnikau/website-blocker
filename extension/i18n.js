import { catalogs } from "./catalog.js";
import { selectedTheme } from "./state.js";

export const languages = ["en", "ru", "fr", "de", "es", "it"];
let language = "en";

export function translate(key, selected = language) {
  return catalogs[key]?.[Math.max(0, languages.indexOf(selected))] ?? key;
}
export function t(key, ...values) {
  let index = 0;
  return translate(key).replace(/\{\}/g, () => String(values[index++] ?? "{}"));
}
export function currentLanguage() { return language; }

/** Translate known error templates while preserving browser/OS diagnostic details. */
export function statusMessage(value) {
  if (!value) return "";
  if (catalogs[value]) return t(value);
  for (const key of Object.keys(catalogs).filter(key => key.endsWith("{}"))) {
    const prefix = key.slice(0, -2);
    if (prefix && value.startsWith(prefix)) return t(key, value.slice(prefix.length));
  }
  return value;
}

export function applyPreferences(policy = {}) {
  language = languages.includes(policy.language) ? policy.language : "en";
  document.documentElement.lang = language;
  document.documentElement.dataset.theme = selectedTheme(policy.theme);
  document.querySelectorAll("[data-i18n]").forEach(element => {
    element.textContent = t(element.dataset.i18n);
  });
  document.querySelectorAll("[data-i18n-label]").forEach(element => {
    element.setAttribute("aria-label", t(element.dataset.i18nLabel));
  });
  if (document.title && document.querySelector("title[data-i18n]")) {
    document.title = t(document.querySelector("title[data-i18n]").dataset.i18n);
  }
  delete document.documentElement.dataset.themePending;
}

export async function initializeI18n(onChange = () => {}) {
  let saved = {};
  const apply = () => {
    const { policy, localState } = saved;
    // A cached policy from an older add-on may contain the old default. A current
    // local state supplies the choice, including the absence of a saved choice.
    applyPreferences(localState
      ? { language: localState.language ?? policy?.language, theme: localState.theme }
      : policy ?? {});
  };
  try { saved = await chrome.storage.local.get(["policy", "localState"]); }
  catch { /* The default remains usable when storage is unavailable. */ }
  apply();
  chrome.storage.onChanged?.addListener((changes, area) => {
    if (area !== "local" || !(changes.policy || changes.localState)) return;
    if (changes.policy) saved.policy = changes.policy.newValue;
    if (changes.localState) saved.localState = changes.localState.newValue;
    apply();
    onChange();
  });
}
