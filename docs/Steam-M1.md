# Gameshelf Downloads | Windows validation

Tested 19 December 2026. Installed and rechecked 20 December 2026. This is a local release candidate. Nothing was published.

| Release check | Result | Evidence |
| --- | --- | --- |
| Ordinary Steam install stays in the background | Passed on this PC | Five first requests from separate Gameshelf processes with Steam in the tray, plus two with Steam closed. No unsolicited Steam window or duplicate job observed. |
| Speed and progress keep up | Passed | 319 changing download counters in 359.659 seconds on the final build. The 95th percentile interval was 1.201 s. All 319 matched Steam. |
| Install, queue, pause, resume, completion and removal | Passed | Life is Strange: Reunion and Papers, Please reached Play and were removed using Gameshelf. Steam reported successful removal. |
| Missing Epic launcher and Cancel | Passed | Among Us and Farming Simulator 19 offered setup. Cancel left the queue empty. |
| Full Epic download, mandatory Steam sign-in or license prompt | Untested | The launcher stayed uninstalled. The Steam account was already authorized. |
| Workspace checks | Mixed | 111 tests passed. Release and targeted formatting passed. Workspace formatting and Clippy failed as detailed below. |

## Build and rollback

- Windows 10.0.26300.0 x64. Steam.exe 11.34.72.15, client updater dated 16 December 2026 08:40:38. Times are local to the PC.
- Branch `main`, HEAD `9a942234fdd7465ed6cd9a7cd00aaf0e482e47ac` plus local work. No reset, staging, commit or push.
- The deployed `Gameshelf.exe` in the project root and `target\x86_64-pc-windows-msvc\release\gameshelf.exe` match byte for byte by SHA-256. The executable is 25,299,456 bytes. Checked the embedded icon and launched the project copy without diagnostics. F3 showed an empty queue.
- To roll back, close Gameshelf and extract only `Gameshelf.exe` from `target\pre-M1-20261219-2059.zip` over the project executable. Verify SHA-256 `6762ECF7BFD1C3A835ABB13284B8F102199D470017032BCAA66BE77F85CB3596`. The archive contains pre-session sources as well. `target\pre-hotfix-downloads.zip` predates the Epic and focus follow-ups. Both archives passed integrity checks. Preserve these local archives before running `cargo clean`. The original `Backup1\Backup1.zip` was left intact.
- The previous root executable and the baseline built from the starting checkout were different binaries. Traces are local in `target\downloads-20261219-HHMMSS-PID.tsv`. Each process starts its own monotonic clock.

| Build in target | Trace start | SHA-256 |
| --- | --- | --- |
| M1Baseline.exe | Baseline build | `5CBF3C1E858BC3628A08DC0D9D6C6019E82A4E9DE7CB192228A9539B2FF161B7` |
| A / GameshelfM1.exe | 21:06:11 | `95E4C54E35124D7B515E0BAD9E3595FBD1264272B125E7C765CD6457C443E73B` |
| B / GameshelfTrial.exe | 21:13:24 | `519F1F90E29525ECA897B5E27F2C6BFC154EBF15E25C1E7315E6DB2CF5F2857C` |
| C / GameshelfRC.exe | 21:19:27 | `640E8D448C62D55B02E208ACDE1A26D91A5A1B71E51577BD7402EB564CA84A57` |
| D / GameshelfFinal.exe, deployed | 21:22:43 through 21:26:25 | `15B807364D76456BE09B3CF6852AB6B9BC17664F869ECD3E8086FA64B1DFAD2E` |

## What caused the failures

### Steam taking the foreground

On this client a bare `-silent +app_install` or `-silent +app_update_status` could activate the main window. An earlier Celeste test exposed the window. A status-only check reproduced activation. Handling the install alone left subsequent status requests able to interrupt the user.

The primary action in `src/ui/mod.rs` sends `InstallSteamDesktop(true)` through `src/main.rs` to `begin_steam` in `src/downloads.rs`. Gameshelf records the pending request immediately and checks for an existing job for the same Steam ID across all destinations. The launcher maps the selected library to a volume. In `src/launcher.rs`, `client_command` places `steam://noop/` before the command to keep Steam in the background. This behavior is undocumented and should be retested after Steam updates. Gameshelf does not pin itself on top, repeatedly take focus or dismiss Steam windows.

A cold start launches Steam silently and waits up to 24 seconds for the signed-in process before requesting the install once. Unconfirmed jobs offer Continue in Steam after 30 seconds or earlier on dispatch failure. The separate Steam option opens the native dialog deliberately. Pause and resume affect all desktop Steam downloads. Additional Gameshelf requests wait locally with independent controls. Exiting clears unsent requests. Restarting discovers accepted Steam transfers without resending them.

### Delayed counters

Earlier Reunion console readings at 00:36:01, 00:36:10, 00:36:22, 00:37:41 and 00:37:45 had gaps of 9, 12, 79 and 4 seconds. Steam revised the manifest estimate from 23,634,699,360 to 23,644,349,376 bytes. Requiring an exact total match could discard real progress. In A the worker also stopped requesting live counters while the app was unfocused. One interruption lasted 10.594 seconds.

In B and later, `poll_downloads` coalesces active requests across shelf, Downloads and Alt+Tab. The worker reconciles bounded content and console log tails with read-only manifests. Missing replies increase the request interval from 0.9 to 3.5 and then 8 seconds. `apply_downloads` feeds both views. The rate uses monotonic elapsed time and a smoothing window of about 3.5 seconds. Counter resets, source changes and revised totals reset the baseline. Duplicates cannot inflate peak. After three seconds without fresh data the last confirmed bytes remain visible, speed and ETA clear, and Updating appears. At ten seconds the view reports Limited updates. No graph or disk metrics were added.

A also exposed three rate dips at whole-second boundaries. The sanitized replay retains the earlier observed rates and checks that the monotonic calculation corrects them. C exposed a late zero-byte manifest during a fast download. D prevents that rewind and treats a fully transferred reply with state None as Finishing. Play still requires an installed manifest and files. All four D tray trials reached the full 35,743,872 bytes after a partial reading.

## Live results

### First-click trials

The first five rows used separate fresh Gameshelf processes with Steam signed in and in the tray. Both cold tests followed a full Steam exit. Each row represents a new Papers, Please installation after the preceding one had been removed. The last three columns use Steam's content log. Each trial produced exactly one install request.

| Steam state | Build | Transfer start | Ready | Uninstall confirmed |
| --- | --- | --- | --- | --- |
| Tray 1 | C | 21:20:00 | 21:20:02 | 21:20:41 |
| Tray 2 | D | 21:25:02 | 21:25:04 | 21:25:21 |
| Tray 3, mouse | D | 21:25:35 | 21:25:37 | 21:25:54 |
| Tray 4 | D | 21:26:11 | 21:26:13 | 21:26:22 |
| Tray 5 | D | 21:26:34 | 21:26:36 | 21:26:49 |
| Closed 1 | B | 21:18:41 | 21:18:42 | 21:19:03 |
| Closed 2 | D | 21:24:33 | 21:24:35 | 21:24:44 |

In both cold trials, silent startup preceded one install by 3.232 and 3.041 seconds respectively. The Steam wizard opened when explicitly selected in A. Canceling it created no job. Steam was also opened deliberately to exit before the cold trials. These events are outside the ordinary install intervals. The opt-in observer sampled foreground changes and checked main-window visibility every 10 ms. Very brief flashes or non-activating overlays could escape observation.

### Active transfer accuracy

The library was `C:\Program Files (x86)\Steam`, volume 0. About 1.33 TiB was free, and there was no unrelated transfer at the start. Reunion required about 28.38 GB to unpack. A and B observed a single 23,644,349,376-byte install across a Gameshelf restart. A separate 22,620,514,768-byte Life is Strange: Double Exposure transfer (1874000) appeared later in D's existing diagnostic trace. It was analyzed retrospectively and did not require a repeat download.

| Run | Fresh readings | Median | p95 | Longest active gap | View latency median / p95 / max |
| --- | ---: | ---: | ---: | ---: | ---: |
| A, Reunion, 133.734 s continuously visible | 119 | 1.142 s | 1.211 s | 1.218 s | 0 / 1 / 1 ms |
| B, Reunion, after restart | 99 | 1.125 s | 1.202 s | 1.218 s | 0.5 / 1 / 451 ms |
| D, Double Exposure, 359.659 s | 319 | 1.127 s | 1.201 s | 1.217 s | 0 / 1 / 402 ms |

All 537 selected byte counts matched Steam's per-game console log. Each interval uses consecutive changed per-game network counters during Downloading. A's two focus interruptions were outside its selected continuous window. B excluded only the 13.268-second gap across the deliberate pause and resume. During a separate 10.679-second app switch, B continued sampling. D excluded no active intervals. Latency pairs the worker sample with the first iced row construction for the same sequence, before GPU presentation. There were 119, 68 and 316 such pairs respectively, including return to the view. The approximately one-second status request is already reflected in the sampling interval.

| Steam log time | Exact network bytes, Steam and Gameshelf | Smoothed speed in decimal MB/s |
| --- | ---: | ---: |
| 21:10:52 | 5,731,473,616 | 70.4 |
| 21:11:25 | 7,993,781,568 | 69.4 |
| 21:11:58 | 10,162,535,648 | 66.5 |
| 21:14:24 | 19,954,869,856 | 69.0 |
| 21:15:03 | 21,722,850,272 | 65.8 |
| 21:29:33 | 5,759,925,648 | 65.6 |
| 21:31:02 | 11,530,199,360 | 68.3 |
| 21:32:32 | 16,872,509,120 | 66.4 |

The earlier gaps came from historical Steam logs and the focus-gated A build. The tests did not repeat the same large transfer on the old executable. The final D sample set comes from a different game.

### Completion and cleanup

- Reunion (2624870) began at 21:09:27, resumed at 21:14:36, finished at 21:15:35 and was uninstalled at 21:16:08. Restarting Gameshelf partway through recovered the same transfer at about 69% without another install command. The existing 100 mod and ReShade files totaling 11,579,490 bytes remain in the game folder.
- Papers, Please (239030) waited in Gameshelf while Reunion ran. Steam finished the queued game at 21:15:48 and removed it at 21:16:15. Another direct run finished at 21:17:27 and was removed at 21:17:39. These two runs are separate from the first-click count.
- The later Double Exposure trace shows one install and one uninstall request. Steam confirmed completion at 21:34:06 and removal at 21:34:22. No additional cleanup was needed.
- The Gameshelf uninstall dialog identified the game and directory and defaulted to Cancel. Both mouse and keyboard confirmation were tested. The last rescan showed eight installed games out of 206. All three Steam titles above are marked uninstalled in the refreshed Gameshelf cache and their Steam manifests are absent. The five original Steam manifests remain. No manual game directory or manifest removal was used.
- After removal of Epic Games Launcher through Windows, its program and launcher data directories were absent. Epic Online Services was left alone. Detection now requires the launcher executable in a standard location or behind the registered protocol. Residual folders cannot satisfy that check. The installed build was checked again with Among Us on 20 December. Canceling **Download Launcher & Queue Game** created no job. No Epic reinstall, sign-in or game transfer was attempted.

## Verification and coverage

Run these commands from the project root using the Windows MSVC toolchain and a populated Cargo cache.

```powershell
cargo test --workspace --locked --offline --target x86_64-pc-windows-msvc
cargo build --release --locked --offline --target x86_64-pc-windows-msvc
rustfmt --edition 2021 --check src/downloads.rs src/download_trace.rs src/ui/downloads.rs
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked --offline --target x86_64-pc-windows-msvc
```

The baseline had 97 passing tests. The final workspace has 111 passing tests, zero failures and zero ignored, repeated on 20 December. The release completed with 43 warnings. The three dedicated download files passed rustfmt. Workspace formatting reported differences across 31 files, beginning in build.rs. Clippy reports six errors in files unchanged from the baseline snapshot. They are approximate constants in `src/overlay.rs` (858), `src/ui/details.rs` (1613 and 1620) and `src/ui/studio.rs` (1799), plus an immutable loop condition in `src/sound.rs` (368). These were left outside the Downloads change.

| ID | Coverage and remaining work |
| --- | --- |
| D01 | Passed repeated install, pending and discovered job suppression, timeout without retry and live recovery after Gameshelf restart. |
| D02-D04 | Passed duplicate and out-of-order samples, 4 MiB/s example, 79-second simulated outage, recovery, revised totals, old scan and counter reset checks. Replay uses production rate logic and the sanitized Reunion fixture. |
| D05-D06 | Passed checks for verification before Play, one completion record, safe uninstall and explicit global pause and resume. Live queue used one active Steam job and one waiting Gameshelf request. |
| D07 | Passed malformed Steam reply fallback. Simultaneous Epic progress remains untested. |
| D08 | Passed offline external-job and reconnect replay. Live Gameshelf restart passed. Steam restart during a live transfer remains untested. |
| L01 | Passed missing Epic executable and stale-directory fixture, registered protocol validation and live Cancel. |
| W01-W03 | Passed the measured foreground, freshness, ready and cleanup checks above. Page changes and Alt+Tab were exercised. An actual minimize/restore cycle was not confirmed. |
| L02, S01-S02, W04 | The full offline controller, secrets and installer audits, and ten-cycle memory/CPU/GPU profiling are untested in this change. |

No live disk-full, network-loss, mandatory license, fresh login, SteamCMD or physical gamepad test was performed. The live controls used keyboard and mouse. The provider-independent architecture and full Epic transfer adapter are separate roadmap work. Current per-game live tracking is Steam-specific.

## Files and repeatability

- `src/launcher.rs` handles cold starts, non-activating commands, Steam uninstall validation and Epic detection.
- `src/main.rs`, `src/state.rs` and `src/model.rs` handle actions, lifecycle and row state.
- `src/downloads.rs` reconciles jobs and measurements. `src/download_trace.rs` records optional bounded diagnostics. `src/ui/downloads.rs` and `src/ui/topbar.rs` display the status and actions.
- `tests/fixtures/reunion-steam.tsv` contains a sanitized sample. `README.md`, `Gameshelf-INSTRUCTIONS.md` and this report document usage and verification.

To repeat a measurement, start `.\Gameshelf.exe --trace-downloads` in a writable location. Use one owned uninstalled game and check the queue and free space first. Compare the per-game console counters with the TSV beside the executable. Filter by operation and game, keep changed Downloading samples and pair source and view by sequence. Record pauses and window changes separately. Remove only the test installation through the Gameshelf confirmation. Diagnostics are off by default. The test marker was removed.
