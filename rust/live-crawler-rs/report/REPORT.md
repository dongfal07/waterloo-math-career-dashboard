## `live-crawler-rs` in Rust

![live-crawler-rs report card](card.svg)

| | |
| --- | --- |
| Unit | `scripts/` (Python) |
| Recorded cases matched | 1590 / 1590 |
| Speedup, call included | 3.4x (geometric mean) |
| Fallback to the original | 0.0% (0 of 1590 cases) |
| Switched on | on |
| End state | bindings: the bindings stay as public API: version and document them |

| Function | Cases | Original per call | Rust per call | Speedup |
| --- | ---: | ---: | ---: | ---: |
| `is_canada_location` | 235 | 1.3 µs | 784 ns | 1.7x |
| `clean_html_text` | 257 | 2.4 µs | 341 ns | 7.1x |
| `parse_age_days` | 219 | 1.2 µs | 287 ns | 4.1x |
| `extract_tags` | 295 | 11.0 µs | 4.5 µs | 2.5x |
| `estimate_compensation` | 318 | 2.0 µs | 867 ns | 2.3x |
| `parse_simplify_readme` | 266 | 398.2 µs | 76.1 µs | 5.2x |

### Kept in Python

| Export | Where | Reason |
| --- | --- | --- |
| `notify_scheduler_started` | `scripts/auto_scheduler.py:27` | Telegram HTTP I/O and clock |
| `run_scheduler` | `scripts/auto_scheduler.py:43` | infinite sleep loop daemon |
| `run_git_push` | `scripts/github_push.py:21` | interactive subprocess git push and browser launch |
| `fetch_live_simplify_postings` | `scripts/live_crawler.py:335` | thin HTTP urllib wrapper calling parse_simplify_readme |
| `build_curated_postings` | `scripts/live_crawler.py:346` | non-bottleneck (0.23 ms) curation step |
| `get_official_waterloo_coop_schedule` | `scripts/live_crawler.py:398` | static schedule metadata |
| `verify_uw_dates_page` | `scripts/live_crawler.py:527` | HTTP urllib network check |
| `filter_expired_existing_postings` | `scripts/live_crawler.py:538` | local JSON file I/O |
| `sync_all_data` | `scripts/live_crawler.py:561` | orchestrator performing HTTP and file I/O |
| `get_local_ip` | `scripts/run_server.py:33` | UDP socket I/O |
| `open_browser_delayed` | `scripts/run_server.py:192` | sleep and webbrowser launcher |
| `find_available_server` | `scripts/run_server.py:200` | TCP server bind loop |
| `run_server` | `scripts/run_server.py:211` | HTTP server main loop |
| `DashboardRequestHandler` | `scripts/run_server.py:45` | class: Python HTTP server handler class |
| `load_json` | `scripts/telegram_notifier.py:38` | local JSON file I/O |
| `send_telegram_message` | `scripts/telegram_notifier.py:45` | Telegram Bot API HTTP I/O |
| `today_kst` | `scripts/telegram_notifier.py:108` | system clock helper |
| `compute_d_day` | `scripts/telegram_notifier.py:112` | non-bottleneck small date helper |
| `ensure_live_sync` | `scripts/telegram_notifier.py:126` | orchestrator wrapper |
| `notify_d_day_alerts` | `scripts/telegram_notifier.py:135` | file I/O and Telegram HTTP I/O |
| `notify_job_postings` | `scripts/telegram_notifier.py:195` | file I/O and Telegram HTTP I/O |
| `notify_dashboard_link` | `scripts/telegram_notifier.py:265` | Telegram HTTP I/O |
| `notify_test_ping` | `scripts/telegram_notifier.py:282` | Telegram HTTP I/O |

Measured with `rust-anything report` on x86_64, 16 cores, Windows: `diff` replays every recorded case, `bench` times them on both sides as callers call them. Reproduce: `rust-anything diff` and `rust-anything bench` in the crate folder.
