# Native Dialer • Windows x64 test handoff

Test commit `9365321` or record the newer SHA you use. Run on native Windows x64 or a Windows VM with console access. The README reports a CLI lifecycle check under Wine. Linux tests and Wine do not establish native Windows behavior. These are pending verification cases, not known failures or a claim that nobody has ever tested them.

Use a disposable Windows account, trusted binaries and test-only VLESS credentials. Record the Windows build, WebView2 version, core versions and privilege level. Use a snapshot before TUN and firewall tests. Record adapter, route and DNS settings before and after. Keep credentials, full links and personal paths out of reports. Mark unavailable prerequisites **Blocked**.

## Build and launch

From the repository root in PowerShell with Rust MSVC, C++ Build Tools, Windows SDK and WebView2 installed, run each command and record its exit code.

```powershell
cargo test --locked
cargo test --locked --manifest-path desktop/Cargo.toml
cargo build --release --locked
cargo build --release --locked --manifest-path desktop/Cargo.toml --target-dir target
.\target\release\native-dialer-ui.exe
```

| ID | Feature | Test | Expected result |
|---|---|---|---|
| 01 | Packaging | Copy both release executables and WebView2Loader.dll into a folder with spaces and Persian characters. Launch as a standard user. | Dashboard loads and can query the CLI. Proxy mode requires no elevation. |
| 02 | Language | Switch between English and Persian, open Settings and relaunch. | Direction and labels change, controls remain accessible and the language persists. |
| 03 | Xray download | Use Download latest on x64. Inspect the selected location. | Download completes with checksum verification. xray.exe and wintun.dll are available together. |
| 04 | sing-box download | Select TUN and sing-box, download the core and reopen Settings. | The helper path points to sing-box.exe and the Xray path is preserved. |
| 05 | Manual core selection | Browse to a trusted executable, then try a missing path and an interrupted download. | Valid paths work. Failures are visible and leave the working installation intact. |

## Application routing • highest priority

Use two distinct executables such as curl.exe and a browser. Disable browser proxies for TUN. Use the same uncached HTTPS IP endpoint for both. Record the direct IP with the VPN stopped and the VPN IP with Xray TUN and no user rules. If they match, use independent server logs or packet capture to distinguish paths. Close existing connections between runs. Save and restart after every rule change. Do not infer success from Ready or a selected checkbox.

| ID | Feature | Test | Expected result |
|---|---|---|---|
| 06 | Rule editor | Open Settings → Routing → Add rule → Application. | The application list, file picker and multiline field appear. Only Via VPN and Direct are selectable. |
| 07 | Start menu discovery | Check a known executable shortcut in the user Start menu and one in the shared Start menu. | The list shows executable names and target paths, not shortcut files. Missing or inaccessible shortcuts do not break the list. |
| 08 | Running apps | Launch a portable executable without a shortcut. Close and reopen the list. | Its accessible executable path appears once even with multiple instances. |
| 09 | Search | Search by partial name and mixed-case folder text. Try an absent name, then clear the search. | Matching paths remain visible, empty results are clear and clearing restores the list. |
| 10 | Multiple selection | Type one path manually, select two more, then click one selected entry again. | Each selection adds one line. Clicking again removes only that entry. Checkmarks match the field. |
| 11 | Browse | Choose an executable under a path containing spaces, commas and Unicode. Choose it twice, then cancel. | One complete path remains. Cancel preserves all entries. |
| 12 | Persistence | Save two rules with different actions. Close and reopen the UI. | Paths, actions and order survive. Backslashes and spaces remain intact. |
| 13 | Direct by path | In Xray TUN set A to Direct, leave B unmatched and open new connections. | A uses the direct IP and B uses the VPN IP. |
| 14 | Explicit VPN | Put A → Via VPN above a Direct domain rule for the test host. Use both apps. | A uses VPN and B goes direct. This proves the VPN rule overrides a later match. |
| 15 | Priority | Move the Direct domain rule above A’s VPN rule. Restart and retest. | Both go direct. Restoring order restores case 14. |
| 16 | Executable name | Replace A’s full path with its filename including .exe and repeat case 13. | The name matches the originating executable. Record the actual network-owning process if a browser uses helpers. |
| 17 | Proxy mode | Explicitly configure both apps for local SOCKS5 with remote DNS. Set A direct and B via VPN. Repeat with proxy disabled in B. | The two proxied connections follow their rules. B bypasses the app when it stops using SOCKS. |
| 18 | Unsupported engine | Keep an application rule and select sing-box TUN. Validate or start. | A clear error requires Xray TUN. Removing application rules allows sing-box TUN again. |
| 19 | Rule removal | Delete A’s direct rule, save and reconnect with no other matches. | A returns to the default VPN path. |

## Connection and Windows integration

| ID | Feature | Test | Expected result |
|---|---|---|---|
| 20 | CLI lifecycle | From the release directory run native-dialer.exe with validate, start, status, restart and stop. Pass --config config.json to validate, start and restart using a private test profile. | Valid settings connect, status agrees with the UI, restart uses edits and stop releases the SOCKS port. |
| 21 | Port conflict | Occupy the configured SOCKS port with a test listener before starting. | Startup fails visibly without killing the unrelated listener or reporting Ready. |
| 22 | Background control | Start Proxy, close the dashboard, reopen and stop. | Traffic continues while closed. The reopened UI controls the same supervisor without duplicate processes. |
| 23 | UAC cancellation | Start TUN from an unelevated dashboard and decline UAC. | No new tunnel or filters remain. The profile stays usable. |
| 24 | UAC approval | Approve TUN startup and repeat for restart with a non-default configuration file. | Elevated dashboard resumes the intended action with the selected file and no repeated prompts in the elevated session. |
| 25 | Xray TUN | Start with Xray and wintun.dll. Use an app without SOCKS settings. | ndtun0 appears, normal web traffic uses the VPN and the server connection avoids a routing loop. |
| 26 | sing-box TUN | Remove process rules, switch engines and repeat case 25. | sing-box forwards traffic through Xray. Stop releases both managed cores. |
| 27 | Cleanup on failure | In a disposable VM terminate the test supervisor unexpectedly during each TUN mode. Inspect children, adapters, routes and DNS. | Managed children exit, temporary protection releases and normal connectivity returns. Record any residue before recovery. |
| 28 | System DNS | Leave DNS blank and resolve a fresh hostname. | No custom Xray resolver is forced. Record observed DNS behavior separately for each engine. |
| 29 | Custom DNS | Enter a controlled resolver IP, restart and issue an uncached port 53 query. Repeat with malformed input. | Intercepted queries reach the chosen resolver via VPN. Invalid input is rejected. Ordinary SOCKS domain requests are a separate case. |
| 30 | DNS protection | With each TUN engine active, test TCP and UDP on ports 53 and 853 through a physical interface against controlled reachable listeners. Compare before, during and after. | Off-tunnel connections are blocked during protection. Loopback and tunnel traffic remain usable. Baseline connectivity returns on stop. DoH is outside this check. |
| 31 | IPv6 and UDP | On a dual-stack test network with server support, repeat direct and VPN checks using IPv6 and a controlled UDP echo service. | Confirm each path independently. Record leaks, timeouts and unsupported scenarios separately. |

For case 30 also run the existing ignored filter test separately in elevated PowerShell **with all VPNs stopped**. It briefly blocks external DNS and requires free loopback ports 53 and 853. It does not cover every live TUN case.

```powershell
$env:ND_TEST_DNS = Read-Host 'Reachable external IPv4 DNS server'
cargo test --locked --bin native-dialer temporary_dns_filters -- --ignored --nocapture
Remove-Item Env:ND_TEST_DNS
```

## Remaining desktop features

| ID | Feature | Test | Expected result |
|---|---|---|---|
| 32 | Manual config | Add one valid VLESS link with a fragment name and select it. | The name appears and selection saves settings and starts or restarts the connection. |
| 33 | Clipboard import and copy | Import two test links on separate lines. Copy one and compare locally, then clear the clipboard. | Both entries appear and the copied link preserves all fields. |
| 34 | Structured editing | Change Host, path and SNI in Edit fields. Reopen the link. | Changed fields persist and unrelated parameters survive. Editing an inactive entry leaves the connection running. |
| 35 | Text editing | Edit the selected link using Edit text and Apply to link. Cancel once, then save a valid change. | Cancel discards the draft. Saving updates the selected profile and restarts a running connection. |
| 36 | Delete | Cancel deletion, then confirm removal of the selected test link. | Cancel preserves it. Confirm clears the current link and stops the connection. |
| 37 | Domain routing | Block a controlled domain and request it and a subdomain with visible hostnames. Try an unrelated site. | Both matches are blocked and unrelated traffic follows the next rule or default. |
| 38 | IP routing | Route a controlled IPv4 CIDR direct. Test inside and outside the range, then enter an invalid prefix. | Only matching traffic goes direct. Invalid networks fail validation. |
| 39 | Geo data | Run Update now, search GeoSite and GeoIP groups, select a known match for each and reconnect. Repeat with a custom asset folder. | Lists load, matching destinations follow the selected action and custom files take precedence. |
| 40 | WebSocket TLS | Use a known working WS profile with Rustls. Transfer data, then test a controlled certificate mismatch without an override. | Valid TLS works using Windows trust. Invalid identity fails. |
| 41 | XHTTP | Connect to a compatible packet-up endpoint and upload and download test data. | Both directions work without a browser. Record server compatibility separately. |
| 42 | Performance | Toggle Performance with a WS profile and compare file hashes after transfers. | Both transfers are intact. No speed increase is required. |
| 43 | Fragment | Test size 64 and interval 2 ms on WS, then sizes 7 and 16385 and delay 51 ms. | Valid settings connect. Out-of-range values are rejected. |
| 44 | Mux | On a compatible server enable Mux, use concurrent streams and try concurrency 0 and 129. | Supported streams work. TCP and XUDP limits accept only 1–128. |
| 45 | Reset advanced | Change all advanced settings, reset, save and reopen. | Performance, Fragment and Mux are off. Size and delay return to 64 and 2, concurrency to 8 and 16. |
| 46 | Dashboard | Transfer data, refresh latency and exit information, pause and resume the event view. | Traffic counters respond, probes show results or errors and pausing display does not interrupt traffic. |

## Return a report

Give one row per ID with **Pass / Fail / Blocked / Not run**, actual behavior, environment and redacted evidence. Split results by engine or protocol where they differ. For each failure include minimal reproduction steps, expected versus actual behavior and recovery steps. Highlight unexpected direct traffic, persistent filters, lost settings and orphaned processes first. Stop test connections and verify the original network state before finishing.
