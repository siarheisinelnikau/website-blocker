# Architecture and behavior

## Data flow

```text
Browser studio/popup -> serialized worker mutations -> validated chrome.storage.local state
Browser-owned state -> Intl schedule evaluation -> Chromium dynamic rules (no EXE needed)
Optional native sync <-> revision-checked state.json <-> desktop settings worker/UI
Blocked redirect -> configured-domain counters -> optional per-profile desktop mirror
Applied-rule report -> per-browser connection status -> in-app setup confirmation
HTTP(S) top-level navigation -> higher-priority allow OR redirect -> local block page
```

The desktop uses egui with a cobalt and graphite palette. Focus setup is the primary task. The website editor and settings have separate routes. Closing the window exits the desktop process, and the browser continues enforcing the rules. A file lock limits desktop ownership to one GUI per data directory. Native messaging and updater helper commands use separate entry paths.

Settings I/O and updates use separate bounded worker queues. A slow update does not block editing or starting focus. A settings change or focus action preserves unsaved website drafts; only explicit reload/discard or successful rule saving rebuilds the editor. Progress messages are throttled and bounded.

## Software rendering and scheduling

The executable has no eframe, Glow, wgpu, OpenGL or DirectX rendering path. The verified route is `egui -> egui_software_backend 0.0.2 (CPU) -> retained BGRA bitmap -> softbuffer 0.4.8 Win32 GDI BitBlt`. The pinned softbuffer Win32 source was inspected. PE imports and the running diagnostic's selected loaded-module checks support this path; Windows desktop composition remains an OS responsibility.

A winit event loop uses Wait/WaitUntil and no Poll. Input, changed worker data, resize/DPI, finite transitions and a visible focus countdown can invalidate the scene. The launch composition opens a focus lens, draws in a reticle and sweeps a shutter across the interactive workspace over 1.28 seconds. Input dismisses it immediately. With Windows animations disabled, a composed still gives way on the next frame. The settings worker decodes the embedded illustration before startup presentation. The saved launch preference takes effect before the first visible frame. Focus and connection transitions run for up to 0.85 seconds. Unchanged OS expose events can blit the retained bitmap without layout or rasterization. Visible maintenance reads every 30 seconds, and a visible countdown repaints once per second. Hidden and minimized windows retain dirty state for restoration without rendering. Workers wake the host directly, including while its first window is waiting for settings.

The Win32 winit 0.30 loop may wait immediately after AboutToWait, before observing an exit requested from that callback. The host expires that one final wait and releases the GDI surface/window during exiting. Diagnostic and capture modes have internal limits and independent external timeouts. They are not consumer settings.

`WEBSITEBLOCKER_DATA_DIR` selects an explicit absolute isolated data directory for the desktop and native host. `WEBSITEBLOCKER_CAPTURE=focus|ABSOLUTE.png` (or rules/settings/browser) waits for the selected route to settle, atomically writes the CPU bitmap as PNG and exits. Select `splash`, `splash-reveal`, or `splash-handoff` to save a presented startup frame. `splash-reduced` captures the still from the reduced-motion path. The launch preference must be enabled for these capture routes. Unknown routes, invalid output paths and failures return nonzero. Capture and diagnostic modes require an explicit data directory and suppress startup update checks. `WEBSITEBLOCKER_DIAGNOSTICS` writes aggregate counters, phase CPU samples and targeted module observations during a bounded visible/minimized/restored/hidden test. Set `WEBSITEBLOCKER_RECORD_LAUNCH` to an absolute, new `.frames`
path to record the bitmap and timestamp after each successful presentation until the first Focus frame.
The normal saved launch preference applies. Recording also requires isolated data and suppresses update checks.
The trace starts with `WBLFRAME`. Each record contains little-endian elapsed microseconds (u64),
width and height (u32 each), a one-byte splash flag and width × height BGRA pixels in row order.

## Rules and schedules

Rust and `extension/state.js` validate the same settings schema, list limits, canonical domain/path representation and session policy. Shared fixtures compare their matchers. Browser settings are primary when no EXE exists; the worker regenerates its compiled policy at alarms/startup without any native cache renewal requirement. The extension additionally validates actual IANA support and Chromium RE2 compatibility before replacing DNR/settings. It owns timezone evaluation through `Intl.DateTimeFormat`. Rust `Schedule::active_wall` and the extension implement the same half-open wall-minute predicate. Daylight-saving fixtures run in Node.

Weekly days use Monday = 0. Start is inclusive, end is exclusive. Equal start/end is invalid; add separate nonoverlapping schedules for longer ranges. Overnight schedules are attributed to their start day. At fall-back, repeated matching local minutes block twice; at spring-forward, nonexistent local minutes do not occur. A focus session OR any active schedule activates a list. A global pause overrides both. Disabled lists produce no policy groups.

Focus and pause timestamps use UTC seconds, so their intended durations do not change across DST. The extension evaluates on startup, native sync, and boundary alarms. Chrome's alarms are not exact timers and may be delayed after sleep; applied DNR rules can therefore outlive the logical end until the next wake. Continuous media and already loaded pages are not forcibly interrupted. Clock changes can alter schedules/timers; a rollback more than 60 seconds before the cached policy generation time clears blocking until a fresh policy arrives. This is a voluntary tool and not resistant to deliberate clock manipulation.

All allow patterns have priority 100 and all redirects priority 1. Allowlists are deliberately global; they do not silently override only one selected list. DNR conditions are case-sensitive regexes anchored at HTTP(S) and host boundaries, with canonical lowercase/punycode domains and literal URL path prefixes. At most 1,000 patterns are accepted across all lists and the allowlist, respecting Chromium's regex-rule limit; individual RE2 memory/complexity limits are checked with `isRegexSupported`. Rule replacement is one browser API operation, with unique IDs and removal of previous IDs. On API rejection, the popup reports an apply error; it does not claim enforcement succeeded.

## Persistence and protocol

All runtime data is under the user's WebsiteBlocker directory. State files are bounded to 1 MiB, validated on read, and never overwritten on parse/schema failure. A separate file lock serializes reads/writes; acquisition fails promptly rather than blocking a UI worker forever. Rule saves include their base revision to reject stale editors. Writes use a same-directory temporary file, flush and atomic replacement. Empty initial settings are loaded as an inactive timer-only example list. Tests use temporary fixture directories under `.test-output/`; real `%LOCALAPPDATA%` is never touched by tests.

Native messaging uses native-endian 32-bit framing, bounded to 1 MiB input and less than 1 MiB output. Protocol 1 retains `snapshot` and `applied` and adds typed `sync` requests with an optional source state and expected desktop revision. The store holds its writer lock across comparison/validation/atomic replacement. Mismatched or unknown base revisions return an untouched desktop copy and a conflict flag. The browser preserves its dirty copy and asks which to adopt; resolution retains both originals in `syncBackup`. A locked session on either side cannot be shortened. Desktop startup-update preferences remain local. Unknown native actions are rejected.

All extension mutations, counters and syncs share a promise queue, preventing alarm/UI races. Local DNR validation/application precedes committing a new local state; native unavailability only updates sync status. A successful sync clears dirty metadata and saves the new desktop base revision. The desktop's bounded maintenance worker reads changed revisions; unsaved drafts retain their original revision and require an explicit reload after an external change. Applied-rule receipts are sent after DNR succeeds. Current-rule readiness requires a recent version/revision-matched report, not merely registration or a snapshot.

Optional activity payloads contain a stable random per-profile identifier, total, configured-domain counts and bounded recent domain/timestamp entries. Native validation rejects URLs, paths and invalid domains. At most 32 profile summaries are accepted, with bounded files. Each sync replaces that profile's summary; desktop aggregation does not count the same sync again. The browser retains 100 domain counters, 31 day buckets, 30 recent entries and 200 deduplication tokens. Redirects carry only numeric group/pattern identifiers. The extension records an attempt only from its own matching block document, and reloads reuse a token. No requested URL or page content is persisted.

## In-app browser setup

The Settings/Focus action opens one coherent connection wizard. The EXE embeds a fixed list of companion files using include_bytes; no network download or external extraction utility is involved. An explicit Connect action writes only managed local files and the exact current-user native-host default value through Win32 registry APIs. It never runs PowerShell, changes browser preferences/policies, enables Developer mode or loads an extension silently. File writes are atomic and repeatable. Existing valid origins in app-owned manifests are retained; foreign registrations are preserved with a clear error. A manifest public key makes preview IDs stable and removes manual ID entry.

A bounded worker handles preparation, status inspection and explicit browser launching; no disk/registry work is performed by the paint callback. While setup waits, it reads status about once a second for at most two minutes; stable status/errors do not publish repaint events. Otherwise inspection is every 30 seconds while visible. Hidden windows still perform no UI rendering. Diagnostic/capture fixtures ignore real keyboard/mouse input to prevent accidental connection actions, and count ignored input separately. Normal mode continues processing input; it skips raster/present when shapes, dimensions, scale and texture deltas show the scene is unchanged. Native expose/restore still blits the retained bitmap.

Installation opens the standalone studio. Old welcome links redirect there. Browser Settings exposes optional sync, independent-edit conflict choices and language/theme. An installed EXE alone grants no native registration; connecting remains an explicit desktop action. Chrome/Edge consent and unpacked-extension loading are explicit browser steps. Production uses no DevTools flags; those exist only in isolated developer fixtures.

The legacy handshake remains for compatibility. Applied records live under `connections/`. Native requests are short-lived and have no GUI. The browser keeps editable source settings indefinitely and regenerates a bounded compiled policy locally. Only pre-0.5 caches lacking source settings retain their original eight-day expiry; they migrate on first contact with the updated desktop. They are never silently replaced by empty/default lists. Focus end times do not extend on disconnect.

## Updates and distribution

Update checking uses the public latest-release endpoint of `siarheisinelnikau/website-blocker`, no credentials or Codex connector. Drafts/prereleases and non-newer semantic versions are excluded. The only supported install target is Windows x64 with `WebsiteBlocker-vVERSION.exe` and `checksums.txt`. URLs must point to release assets in the canonical repository. Missing compatible assets, network errors, missing checksums and invalid bodies are errors, not up-to-date results. Startup checks honor the saved toggle before making a request and report quietly inside Settings. Only an available-update banner appears outside Settings.

Download/install starts only after the user's explicit button click. Downloads stream to a temporary file with a 200 MiB cap, timeout, length check, SHA-256 and PE `MZ` header check. A copy of the current EXE acts as a helper, waits for the UI process to exit, copies the staged asset to a temporary file on the installation volume, preserves the old EXE, replaces it, and requests relaunch. Staging/replacement/relaunch failures preserve or restore the old EXE where possible and write `updates/install-result.txt`. A successful process spawn is not proof the new GUI booted; no post-launch health handshake is implemented. There is no code-signature validation or unattended install. A protected installation directory requires a manual update to a writable folder; elevation is never requested.

Settings remain outside the install directory. Helper copies can remain in `updates/` because Windows cannot delete the running helper itself; remove old `apply-*.exe` files after a successful update when no helper is running. Companion extension updates are separate and manual in this first version; desktop protocol version 1 is required. A future incompatible extension protocol must require a coordinated companion update.

## Application identity and compact UI

The shared SVG generates committed ICO/PNG assets with Build-Icons.py (Pillow is needed only for regeneration/proofs). Cargo embeds a nine-size Windows icon group and matching VERSIONINFO through winresource. Winit loads group 1 at the current window DPI for ICON_SMALL/ICON_BIG and refreshes icons on DPI changes. The portable package inspector compares every embedded image with the source ICO. Check-Icons.py maps the EXE as resource data without executing it, renders native DrawIconEx output and can compare WM_GETICON handles on one exact diagnostic PID. These prove resources/assignment, not Explorer/taskbar screenshots.

The default client area is 740 × 520 with a 680 × 460 minimum. Fields that belong together share a row; larger website/schedule content scrolls. Setup reveals later actions only after preparation. The worker canonicalizes and validates the copyable companion directory, returns a normal Windows drive/UNC path, and the UI emits a plain CopyText command plus a selectable path. It does not copy the EXE directory or a manifest filename.

The block page has no external assets. Its query contains numeric rule identifiers, never the requested URL. The static notice shows the configured domain, active list names and actual local attempt counts. The optional breathing exercise uses text prompts and stops in a hidden tab. The browser studio shows session controls, website lists, activity and preferences. Studio and popup timers run only while there is an active session or break.

Diagnostic/capture windows are labeled, input-disabled and omitted from the taskbar to avoid confusing them with the user’s working instance. Only those disposable windows exercise minimize/restore/hide internally; normal windows retain regular activation and taskbar behavior.
