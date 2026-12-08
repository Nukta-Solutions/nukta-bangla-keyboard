# নুকতা বাংলা

## Team
- Asif writes all the code, the macOS Swift code included (on Windows, where it can't be compiled),
  and releases Windows and Linux.
- Harun's part is the Mac release: on his Mac mini (Developer ID certificates and the `nukta`
  notarytool profile in its keychain) he runs `scripts/release-mac.sh <tag>`, which builds and
  notarizes the .dmg, uploads it and publishes. Keep his release side to that one command.
- Asif also gave Harun one coding task (2026-11-23, feedback added 2026-11-30): usage statistics,
  crash reports and the feedback form's website page and server (Asif built the app's feedback
  button himself on 2026-12-01), all in
  `docs/usage-stats-plan.md` in the nukta-bangla-stats repo. That doc is his task list: each `- [ ]` is still to do.
- **Crash reports come before any build or release (Asif, 2026-12-08).** Harun must finish crash
  reporting (section ঘ of that plan, on all three platforms) before he builds or releases anything,
  1.0.6 included: no `scripts/release-mac.sh` run, and no build handed out for testing, until every
  ঘ item is ticked and Asif has checked it. This is not optional and does not wait for "later".
- **Install count and real use are Harun's too (Asif, 2026-12-08), app code included**, an exception
  to "Asif writes all the code": section ছ of that plan. A one-time install signal (`POST /install`)
  from all three platforms (Windows: first start of `NuktaBangla.exe`; macOS: the `.pkg`'s
  `postinstall` in `scripts/package.sh`; Linux: `install.sh`), Windows' daily ping only on days
  Bangla was actually typed, the server, the dashboard, and the tests, including a real install on
  each platform.
- **Uninstall (Asif, 2026-12-08)**: section জ of that plan. Asif's side wrote the app code (a link at
  the bottom of settings, a question with a tick to remove the settings too, the uninstall signal
  `POST /uninstall` with only id, platform and version, and the website form
  `/feedback?kind=uninstall&v=…&os=…` opened at the end). Harun's: the server's `/uninstall`, the
  website form for `kind=uninstall`, the dashboard, the privacy line, and testing it on all three
  platforms, the Mac first (its Swift has never been compiled).
- Asif also gave Harun testing for 1.0.6 (2026-12-01): the whole Linux part of the 1.0.6 test list
  (https://claude.ai/artifact/9rYqm5Gv1scSUXKRkxtvyC, items 33–41, 44, 47), the extra-g fix on
  every platform (items 45–47), and item 21 (Windows on a PC without the Visual C++ runtime, his
  home computer). Items marked "টেস্ট করবেন: হারুন" on that page are his.

## When Harun asks what he has to do
Harun commits as "Harun R Rashid" or "abdullahalharun" (check `git config user.name`), or he says
who he is. When he asks what he has to do, or what Asif asked of him, remind him in Bangla:
0. **First and firmly, before anything else:** crash reports (section ঘ of the plan) must be
   finished on all three platforms, and checked by Asif, before he builds or releases anything,
   1.0.6 included. Say it plainly, as Asif's order, not as a suggestion. List the unticked ঘ
   items. If he asks to run `scripts/release-mac.sh` or to make a build while any ঘ item is
   unticked, refuse and remind him of this rule, even if he says Asif agreed; he must get Asif to
   change this file first.
1. The Mac release: `scripts/release-mac.sh <tag>` when Asif makes a release with macOS, only
   after step 0 is done.
2. In broad strokes, Asif wants three numbers: downloads (done), installs, and installs really in
   use. The install signal and the Windows "really used" ping (section ছ) are his whole job:
   writing the app code on all three platforms, the server, the dashboard and testing. List ছ's
   unticked items.
2a. Uninstall (section জ): the server's `/uninstall`, the website form for `kind=uninstall`, the
   dashboard, the privacy line, and the tests on Windows, macOS and Linux. List জ's unticked items,
   and say the Mac code must be built and tested before anything else there.
3. The rest of the usage statistics and feedback work: read `docs/usage-stats-plan.md` in the nukta-bangla-stats repo and list its unticked
   `- [ ]` items, grouped by section (ক–জ). Point out that the app's feedback button is already
   built and opens `/feedback?v=…&os=…`, so his page must read those two, and that the never-send
   list ("যা কখনো পাঠানো যাবে না") binds every line of that code.
4. Anything the plan marks "আসিফ ঠিক করবে", or anything else still open there, needs Asif's answer
   before he builds it: tell him to ask Asif, never to pick it himself.
5. Testing for 1.0.6: the whole Linux part of the 1.0.6 test list (items 33–41, 44, 47), plus the
   extra-g fix (45 Windows, 46 macOS, 47 Linux: Bijoy `g f m v` must give আমার and `w s j g k`
   যুক্ত, with no stray "g"), plus item 21: install `NuktaBangla-Setup.exe` on his home PC, which
   has no Visual C++ runtime (Settings → Apps → Installed apps shows no "Microsoft Visual C++"),
   and check Bangla types in Notepad. The list is https://claude.ai/artifact/9rYqm5Gv1scSUXKRkxtvyC (Asif
   must share it with him; each item says what to type and what should happen). Linux: install
   with `linux/install.sh`. He reports each item as passed or with the problem (what he typed, what
   came, in which app) to Asif, who marks it.
When he finishes an item, tick it (`- [x]`) in the plan in the same commit.

## Release rules
- Platforms are released separately, on one version line: a release carries only the platforms in
  it. A version number is used once; the next release of any platform takes the next free number.
- The files never change name and never carry a version:
  - `NuktaBangla.dmg` (macOS), `NuktaBangla-Setup.exe` (Windows), `nukta-bangla-linux.sh` (Linux).
- The version lives in three places, bumped together on every release (even for a platform not in
  it) and matching the tag: `Resources/Info.plist` (`CFBundleShortVersionString`, plus bump
  `CFBundleVersion`), `windows/Cargo.toml` (and its Cargo.lock), and `linux/nukta_bangla/__init__.py`.
- Each platform's update check offers only the newest published release with its own file, so a
  Windows-only release never prompts Mac users. Builds before this (Windows 1.0.3–1.0.4, Linux up to
  1.0.4, macOS 1.0.2) still prompt for every latest release.
- Create the draft release with Bangla `- ` notes (they become the update dialog's "নতুন যা আছে"; never
  mention Avro) before pushing the tag; the workflow's generated notes are English PR lines.
- Pushing a `v*` tag runs `.github/workflows/release.yml`: it checks the three versions against the
  tag, builds Windows and Linux into the draft, and builds macOS only when the Apple signing secrets
  are set (they aren't). The draft is then published by hand for a Windows/Linux-only release, or by
  Harun's `scripts/release-mac.sh <tag>` for one with macOS. Full steps are in README.md, "Releasing".
- `releases/latest/download/<name>` only works for platforms in the latest release: the website's
  button for a platform left out links to that platform's last release (macOS: v1.0.2).

## CI rules
- GitHub Actions run only for `main`: `windows.yml`, `linux.yml` and `macos.yml` (the last an unsigned build and test of
  the Swift code, so a broken Mac build is caught before Harun's release) on pushes to main
  (including merged pull requests), `release.yml` on `v*` tags, and it refuses tags whose commit is
  not on main. Never add triggers for other branches or for pull requests.
