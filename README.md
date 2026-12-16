<div align="center">

<p>
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/header-dark.webp">
  <img src="docs/header-light.webp" width="1000" alt="SmoothCat. Smooth wheel scrolling for every app on Windows. A line of hard stair-steps eases into a wave, and a white cat surfs it on a page.">
</picture>
</p>

<img src="docs/compare.webp" width="1000" alt="A gallery page scrolled with the same 24 wheel clicks. In plain Windows the page jumps. With SmoothCat it glides.">

The same 24 wheel clicks, first in plain Windows, then with SmoothCat.

<a href="../../releases/latest"><img src="docs/button-download.webp" height="52" alt="Download for Windows"></a>
&nbsp;
<a href="#see-it-in-31-seconds"><img src="docs/button-watch-demo.webp" height="52" alt="Watch the 31-second demo"></a>

Free and open source under the [MIT license](LICENSE). For Windows 10 and 11.

</div>

<br>

A normal mouse wheel moves the page in jumps. SmoothCat catches each wheel click and plays it back as a short, eased glide, like a laptop trackpad or a phone. It works in your browser, your editor, Explorer, Office and chat apps, because it works at the wheel and not inside any one program.

It lives in the tray. Set it up once and forget about it.

## See it in 31 seconds

https://github.com/user-attachments/assets/8990525f-ce1d-424f-b26a-055c81097021

## Features

<table>
<tr>
<td width="50%" valign="top">
<img src="docs/feature-glide.webp" width="480" alt="The cat surfing above a glide length slider set to 320 ms">
<h3>A glide you can tune</h3>
<p>Start from Gentle, Default or Snappy. Then set how far a click moves, how long the glide lasts, how much fast flicks speed up, and how long it coasts to a stop.</p>
</td>
<td width="50%" valign="top">
<img src="docs/feature-profiles.webp" width="480" alt="The cat holding two app windows, a code editor with a short glide and a browser with a long one">
<h3>A profile for each app</h3>
<p>Give your code editor a short glide and your browser a long one. Every other app uses the default profile.</p>
</td>
</tr>
<tr></tr>
<tr>
<td width="50%" valign="top">
<img src="docs/feature-games.webp" width="480" alt="The cat asleep on a game controller">
<h3>Asleep while you play</h3>
<p>SmoothCat steps aside by itself while a game from Steam, Epic, Xbox, Riot or another launcher is running. Your wheel feels the way the game intended.</p>
</td>
<td width="50%" valign="top">
<img src="docs/feature-private.webp" width="480" alt="The cat holding a padlock, next to the words No telemetry and No account">
<h3>Private</h3>
<p>No telemetry and no account. It goes online only to ask GitHub whether a new version exists, and you can turn that off.</p>
</td>
</tr>
</table>

It also leaves alone what already works. Touchpads and high-resolution wheels are smooth to begin with, so they pass through untouched, and <kbd>Ctrl</kbd> + wheel still zooms click by click.

## Download

1. Get `smoothcat.exe` from the [latest release](../../releases/latest).
2. Run it. There is no installer, it goes straight to the tray.
3. Click the tray icon to open the settings. To have it ready every time you sign in, turn on **Start with Windows** on the **System** tab.

> [!NOTE]
> The exe is not code-signed, so Windows SmartScreen warns you the first time. Click **More info**, then **Run anyway**.

### Is it safe?

You shouldn't have to take my word for it. Here is what you can check yourself.

| Check | What you can see |
|:--|:--|
| **Built in public** | GitHub Actions builds every release from the source in this repository. Read [the workflow](.github/workflows/release.yml), or open the exact run linked on each release page. |
| **Checksum** | Each release lists the SHA-256 of the exe and includes a `SHA256SUMS.txt`. |
| **Antivirus** | On [VirusTotal](https://www.virustotal.com/gui/file/24cffbeb5698a2c5a3cbe2fc159025f41fda2aeff027e75522841feeaa3f6770), **1 of 69** engines flags the 1.0.0 exe. Microsoft, Kaspersky, BitDefender, ESET and Malwarebytes find nothing. Each release page links its own report. |
| **Source** | All of it is here, including the part that reads your mouse wheel. |

To check your download, run this in PowerShell and compare the result with the hash on the release page:

```powershell
Get-FileHash .\smoothcat.exe
```

<details>
<summary><b>Why does one engine flag it?</b></summary>
<br>

The one is Elastic, which marks it "Malicious (moderate confidence)". That is a confidence score, not the name of a known virus.

The likely reason is how SmoothCat works. It uses a low-level mouse hook, because that is how it sees wheel clicks in every app, and the exe is not code-signed. Some heuristic scanners distrust any unsigned program that does this, whatever the program is for. The source is here if you want to check, and you can build the exe yourself.

</details>

## Settings

<p align="center"><img src="docs/settings-tabs.webp" width="1000" alt="The SmoothCat settings window, with the Feel tab in front and the Behavior and Apps tabs behind it"></p>

**Try it**, at the bottom of the **Feel** tab, is a small page where you can feel each change as you make it. Click it for a full-size version.

| To do this | Do this |
|:--|:--|
| Open the settings | Click the tray icon |
| Pause or resume | Press <kbd>Ctrl</kbd> + <kbd>Alt</kbd> + <kbd>Z</kbd>, or use the switch at the top. The shortcut makes no sound, and you can change it on **System**. |
| Scroll sideways | Hold <kbd>Shift</kbd> and turn the wheel |
| Tune one app | Add it on the **Apps** tab, then adjust it on **Feel** and **Behavior** |
| Quit | Choose **Quit** from the tray menu or in the window. Closing the window keeps SmoothCat running. |

<details>
<summary><b>What every setting does</b></summary>
<br>

**Feel**

| Setting | What it changes | Default |
|:--|:--|:--|
| Preset | A starting point: Gentle, Default or Snappy | Default |
| Distance per notch | How far one wheel click moves the page | 120 px |
| Glide length | How long each glide lasts | 320 ms |
| Speed-up window | How close together clicks must be to count as a fast flick | 70 ms |
| Max speed-up | The most a fast flick can multiply the distance | 7× |
| Coast | How long the page drifts before it stops | 3× |

**Behavior**

| Setting | What it changes | Default |
|:--|:--|:--|
| Smooth scrolling | Turns the glide on or off for this profile | On |
| Ease in and out | Starts and ends each glide softly. Off moves at a steady speed. | On |
| Shift + wheel scrolls sideways | Useful in wide sheets and timelines | On |
| Smooth sideways scrolling | Glides left and right too | On |
| Reverse wheel direction | Wheel down moves the page up | Off |

Your settings are a small JSON file in `%APPDATA%\smooth-scroll`.

</details>

<details>
<summary><b>See all four tabs</b></summary>
<br>

<table>
<tr>
<td width="50%"><img src="docs/tab-feel.webp" width="480" alt="Feel tab, with presets, five sliders and the Try it card"></td>
<td width="50%"><img src="docs/tab-behavior.webp" width="480" alt="Behavior tab, with five switches and a reset button"></td>
</tr>
<tr></tr>
<tr>
<td width="50%"><img src="docs/tab-apps.webp" width="480" alt="Apps tab, with a list of app profiles and a field to add one"></td>
<td width="50%"><img src="docs/tab-system.webp" width="480" alt="System tab, with Start with Windows, Pause in games, the shortcut and the About row"></td>
</tr>
</table>

</details>

### Updates

SmoothCat asks GitHub for a new version a minute after it starts, then once a week. When there is one, the About page shows **Update available**. Press **Update now**, then **Restart and update**.

It checks each download against the release's SHA-256 before installing. Nothing installs until you press the button, and you can turn the check off on the About page.

## Build from source

You need [Rust](https://rustup.rs) with the GNU toolchain (`x86_64-pc-windows-gnu`) and MinGW on your `PATH`.

```powershell
cargo build --release
cargo test --release
```

The exe is `target\release\smoothcat.exe`.

Found a bug, or an app where scrolling feels wrong? [Open an issue](../../issues).

## Credits

SmoothCat is written in Rust with [egui / eframe](https://github.com/emilk/egui), [tray-icon](https://github.com/tauri-apps/tray-icon) and [windows-sys](https://github.com/microsoft/windows-rs). The fonts are [Figtree](https://github.com/erikdkennedy/figtree) and [Fraunces](https://github.com/undercasetype/Fraunces), both under the SIL Open Font License.

Released under the [MIT license](LICENSE).

<br>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/footer-dark.webp">
  <img src="docs/footer-light.webp" width="1000" alt="The cat standing on its page as the wave settles into a flat line">
</picture>
