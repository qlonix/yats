# YATS (Yet Another Touchpad Shortcut)

タッチパッドに触れながらキーを押すと、マウスボタン押下やキーマクロ、ウィンドウ操作などを実行できます。

## もう少し詳しく

このアプリケーションは、[ThumbSense](https://www.sonycsl.co.jp/projects/thumbsense/) の影響を強く受けています。

最近の Windows では ThumbSense がまともに動作しなくなってしまったため、代替案として作成しました。

YATS のトリガー検出には「接触検出」と「移動検出」の2方式があります。詳しくは「トリガー検出」の章（後述）を参照してください。

## 機能

- **カスタマイズ可能なアクション**:
  - マウスクリック (左、右、中、ダブルクリック)
  - キーボードマクロ
  - ウィンドウ操作 (閉じる、最大化/元に戻す、最小化、ドラッグ移動)
  - ブラウザの「戻る」「進む」
  - スクロール
- **トリガー検出方式 (Trigger Detection)**:
  - 接触検出 / 移動検出 / 自動（両方）を、Windows / Linux のどちらでも切り替え可能
- **スクロール調整 (Scroll Tuning)**:
  - 加速度カーブをグラフで編集でき、出力軸 (Min/Max Scroll Output Speed) と入力軸の上限 (Max Input Speed) を変更すると、カーブが形を保ったまま伸縮します
  - 入力速度の上限の初期値は、接続中のモニタ幅から自動決定されます
  - 調整中は、現在のスクロール速度に対応する点がグラフ上にリアルタイムで表示されます
- **更新通知**: GitHub Releases を確認し、新しいバージョンがあれば設定画面、トレイ、システム通知でお知らせします。設定で無効にできます

## 動作環境

| 項目 | Windows | Linux |
|---|---|---|
| OS | Windows 10 / 11（64bit） | 通常版は 64bit ディストリビューション（glibc 2.35 以降。Ubuntu 22.04 以降相当）。32bit (i386) 向けは軽量版（yats-light、Debian 12 系） |
| アーキテクチャ | x86_64 | x86_64（通常版）／ i386（軽量版） |
| その他 | Microsoft Edge WebView2 ランタイム（通常版のみ。通常は OS に含まれています） | X11（Xorg）セッション必須（Wayland では動作しません。下記「既知の制限」参照） |

- Windows のパームリジェクションは Precision Touchpad（PTP）搭載機種で動作します。それ以外のポインティングデバイスでも、カーソル移動をトリガーとする基本機能は利用できます。
- Linux ではデバイスアクセス権限の設定が必要です（下記「必須要件」参照）。

## インストール

### Windows

インストーラー（.exe）をダウンロードして実行してください。

WebView2 がない環境や、オフラインまたは管理者権限のないアカウントでインストールする場合は、YATS Light（`YATS_<version>_light_x64-setup.exe`）をご利用ください。設定ファイルは通常版と共通です。

> [!NOTE]
> **「Windows によって PC が保護されました」と表示される場合**  
> 本ソフトは個人開発のオープンソースソフトウェアであり、デジタル署名を施していないため、Windows SmartScreen によって警告が表示されることがあります。
> インストールを続行するには、画面上の**「詳細情報」**をクリックし、表示された**「実行」**ボタンを押してください。

### Linux

#### 必須要件

**重要**: Linuxでは、キーボード入力の監視と仮想デバイスの作成（リマップ）を行うために、適切なデバイスアクセス権限が必要です。

1. **ユーザーグループの追加**:
   現在のユーザーを `input` グループに追加してください。
   ```bash
   sudo usermod -a -G input $USER
   ```
   変更を反映するには、**一度ログアウトして再ログイン**（または再起動）してください。

2. **ランタイム依存パッケージのインストール**:
   ウィンドウ操作機能（閉じる、最大化など）を利用するには、以下のツールが必要です。
   ```bash
   # Debian/Ubuntu系
   sudo apt install xdotool wmctrl
   ```

3. **udev ルールの設定**:
   仮想キーボードの機能を利用するためには、各デバイスおよび `/dev/uinput` へのアクセス権限が必要です。（`.deb` パッケージを利用する場合は自動的に設定されますが、`.AppImage` の場合は手作業での導入が必要です）。

#### インストール方法

**Debian/Ubuntu系 (.deb)**:
```bash
sudo dpkg -i yats_*.deb
```

**その他のディストリビューション (.AppImage)**:

AppImage版を実行するには、事前に以下の udev ルールを手動でセットアップしてください。

```bash
# リポジトリからudevルールをダウンロード
sudo curl -o /etc/udev/rules.d/99-yats.rules \
  https://raw.githubusercontent.com/qlonix/yats/main/src-tauri/resources/99-yats-touchpad.rules

# udevルールを再読み込み
sudo udevadm control --reload-rules && sudo udevadm trigger
```

セットアップが完了したら、AppImageを実行可能にして起動します。
```bash
chmod +x yats_*.AppImage
./yats_*.AppImage
```

#### 既知の制限 (Linux)
- **パームリジェクション（発展途上）**: Linux 版のパームリジェクションは現在も改善中です。接触面積による手のひら判定と、タイピング直後のキー押下の抑止（Palm Delay）を組み合わせていますが、デバイスや使い方によっては、意図した操作が抑止されたり、タイピング中の誤発火が残ったりする場合があります。
- **Wayland 環境**: クリック・スクロール・ウィンドウ操作の送信は X11 前提のため、Wayland セッションでは動作しません。ログイン画面で Xorg（X11）セッションを選んでください。
- **権限**: デバイスへのアクセス権限が不足していると、キーのリマップが機能しません。必ず上記の udev ルールまたはグループ設定を確認してください。

## 軽量版（yats-light）― 32bit 版

32 ビット Linux 向けの配布物は、この軽量版（yats-light）です。低スペックの Linux マシン向けに、WebKit を使わない GTK3 ベースの設定 UI を提供します。通常版と同じ設定ファイル（`~/.config/com.yats.app/config.json`）を使うため、通常版の設定を引き継げます。

起動するとシステムトレイに常駐します。設定画面はトレイメニューから、または `yats-light --settings` で開けます。i386 向けの `.deb` は [Releases ページ](https://github.com/qlonix/yats/releases)で配布しています。

## トリガー検出

YATS のトリガー検出には「接触検出」と「移動検出」の2方式があり、Windows / Linux のどちらでも両方を使えます。設定の「Trigger Detection」で切り替えます。既定は Windows / Linux ともに移動検出です。

### 接触検出 (Contact, 実験的)

タッチパッドへの接触そのものを検出します。カーソルが止まっていても、指が触れている間（および指を離してから Release Delay の間）のキー押下でトリガーが発火します。ThumbSense と同じ方式です。

Linux では標準の evdev インターフェース経由で検出するのでベンダーに依存せず、接触状態を evdev で取得できるタッチパッドであれば動作します。パームリジェクションとして、接触面積による手のひら判定も行いますが、タッチパッドに手のひらを置いたままにすると、誤発火することがあります。

Windows では Precision Touchpad 搭載機種でのみ使え、接触情報はパームリジェクションにも利用します。

### 移動検出 (Movement)

マウスカーソルが動いているかどうか（+止まってから Release Delay の猶予）をトリガーとします。精度では接触検出に及びませんが、タッチパッドである必要がなく、マウスやトラックポイント、[Nape Pro](https://www.gizmodo.jp/2025/11/gizmart-nape-pro.html) などあらゆるポインティングデバイスで使えます。

### 自動 (Auto)

接触検出と移動検出の併用です。その場で使える方で動作します。

## プラットフォームによる違い

- **パーム判定の材料**: Windows の Precision Touchpad は、接触ごとに Confidence（本物の指かどうかの確信）ビットを付けて報告し、手のひらのような接触は Windows 側でポインタ操作から除外されます。YATS の Windows 版モニタも Confidence ありの接触だけを数えます。一方、Linux の evdev には Confidence 相当の情報がないため、YATS が接触面積の生値やタイピングの状況から自前で判定しています。
- **タップでクリックとの関係**: Windows では Confidence のない接触はタップとしても扱われないため、「タップでクリック」を有効にしていてもタイピング中の誤タップはほとんど起きません。Linux では、置いた手のひらの動きを libinput がタップと判定してしまうことがあり、タイピング中にキャレットが飛ぶなどの誤動作の原因になります。YATS の利用時は、OS 側の「タップでクリック」を無効にするか、「入力中はタッチパッドを無効にする」（dwt）の併用を推奨します。
- **操作感**: 接触検出では「触れている間」が条件なので、カーソルが静止していても指を置いたままキー操作ができます。移動検出では「動かした直後」が条件なので、完全に止まった状態からの押下は発火しませんが、その代わりタッチパッド以外のポインティングデバイスでも同じ操作ができます。どちらの方式も Windows / Linux の両方で使えます（Windows の接触検出は Precision Touchpad 搭載機種のみ）。
- **ブラウザのスクロール**: Linux では仮想ホイールデバイスで滑らかにスクロールします。現行の Zen Browser と Chrome は仮想ホイールのイベントを無視するため、「Browser Scrolling」（Auto / Smooth / Clicks）の既定値 Auto では、両ブラウザにボタンクリックを送ります。他のブラウザでスクロールできない場合は Clicks を選んでください。

## 開発

このプロジェクトの初期のコード、ドキュメント等は **Antigravity** によって生成されました。その後は複数の AI 支援ツールを活用して開発しています。

## ライセンス

[MIT](LICENSE)

---

# YATS (Yet Another Touchpad Shortcut)

Press keys while touching the touchpad to perform mouse button clicks, key macros, window operations, and more.

## More Details

This application is heavily inspired by [ThumbSense](https://www.sonycsl.co.jp/projects/thumbsense/).

It was created as an alternative because ThumbSense no longer works properly on modern Windows.

YATS has two trigger detection methods, contact detection and movement detection. See the "Trigger Detection" section below for details.

## Features

- **Customizable Actions**:
  - Mouse clicks (Left, Right, Middle, Double Click)
  - Keyboard macros
  - Window operations (Close, Maximize/Restore, Minimize, Drag)
  - Browser Back / Forward
  - Scrolling
- **Trigger Detection**:
  - Contact detection / movement detection / Auto (both) can be switched on either Windows or Linux
- **Scroll Tuning**:
  - Edit the acceleration curve on a graph; changing the output axis range (Min/Max Scroll Output Speed) or the input axis limit (Max Input Speed) rescales the curve while preserving its shape
  - The input speed limit is initially determined automatically from your monitor width
  - While tuning, a live marker shows the point on the curve for your current scroll speed in real time
- **Update notifications**: YATS checks GitHub Releases and announces new versions in the settings window, in the tray, and via a system notification. You can disable these checks in settings

## System Requirements

| Item | Windows | Linux |
|---|---|---|
| OS | Windows 10 / 11 (64-bit) | Regular edition: 64-bit distribution (glibc 2.35 or later, equivalent to Ubuntu 22.04 or later). For 32-bit (i386), the light edition (yats-light, Debian 12 family) is the build to use |
| Architecture | x86_64 | x86_64 (regular) / i386 (light) |
| Other | Microsoft Edge WebView2 Runtime (regular edition only, normally included with the OS) | X11 (Xorg) session required (does not work on Wayland; see "Known Limitations" below) |

- Palm rejection on Windows works on machines with a Precision Touchpad (PTP). The basic features, which use cursor movement as the trigger, also work with other pointing devices.
- On Linux, device access permissions must be configured (see "Requirements" below).

## Installation

### Windows

Download and run the installer (.exe).

For offline installation, a non-admin account, or a system without WebView2, use YATS Light (`YATS_<version>_light_x64-setup.exe`). It shares its settings file with the regular edition.

> [!NOTE]
> **If "Windows protected your PC" appears**  
> Since this is an open-source project by an individual developer without an expensive digital signature, Windows SmartScreen may show a warning.
> To proceed, click **"More info"** on the warning screen and then click the **"Run anyway"** button.

### Linux

#### Requirements

**Important**: On Linux, appropriate device access permissions are required to monitor keyboard input and create virtual devices (remapping).

1. **Add User Groups**:
   Add the current user to the `input` group.
   ```bash
   sudo usermod -a -G input $USER
   ```
   To apply changes, **log out and log back in** (or restart).

2. **Install Runtime Dependencies**:
   To use window operation functions (close, maximize, etc.), the following tools are required.
   ```bash
   # For Debian/Ubuntu-based
   sudo apt install xdotool wmctrl
   ```

3. **Configure udev Rules**:
   Access permissions to each device and `/dev/uinput` are required to use the virtual keyboard functionality. (It is automatically configured when using the `.deb` package, but manual setup is required for `.AppImage`).

#### Installation Method

**Debian/Ubuntu-based (.deb)**:
```bash
sudo dpkg -i yats_*.deb
```

**Other Distributions (.AppImage)**:

To run the AppImage version, set up the following udev rules manually beforehand.

```bash
# Download udev rules from the repository
sudo curl -o /etc/udev/rules.d/99-yats.rules \
  https://raw.githubusercontent.com/qlonix/yats/main/src-tauri/resources/99-yats-touchpad.rules

# Reload udev rules
sudo udevadm control --reload-rules && sudo udevadm trigger
```

After setup is complete, make the AppImage executable and launch it.
```bash
chmod +x yats_*.AppImage
./yats_*.AppImage
```

#### Known Limitations (Linux)
- **Palm Rejection (work in progress)**: Palm rejection on Linux is still being improved. It combines contact-size classification with suppression of key presses right after typing (Palm Delay), but depending on your device and usage, intended actions may occasionally be suppressed, or stray triggers may still slip through while typing.
- **Wayland Environment**: Click, scroll, and window operations are sent through X11, so YATS does not work in a Wayland session. Choose an Xorg (X11) session at the login screen.
- **Permissions**: If access permissions to the device are insufficient, key remapping will not function. Be sure to check the above udev rules or group settings.

## Light Edition (yats-light) — the 32-bit build

The 32-bit Linux download is this light edition (yats-light): a GTK3 settings UI without WebKit for low-spec machines. It shares the regular edition's configuration file (`~/.config/com.yats.app/config.json`), so your settings carry over.

It starts in the system tray. Open settings from the tray menu or run `yats-light --settings`. The i386 `.deb` is available on the [Releases page](https://github.com/qlonix/yats/releases).

## Trigger Detection

YATS has two trigger detection methods — contact detection and movement detection — and both are available on both Windows and Linux. Switch between them in the "Trigger Detection" setting. Movement detection is the default on both Windows and Linux.

### Contact Detection (Contact, Experimental)

Detects actual contact with the touchpad. A key press triggers while your finger is touching (and for the Release Delay after you lift it), even when the cursor is perfectly still. This is the same method as ThumbSense.

On Linux, detection goes through the standard evdev interface, so it is vendor-independent: any touchpad that exposes its contact state via evdev works. Contacts are also classified by size for palm rejection, but resting your palm on the touchpad can still cause false triggers.

On Windows, contact detection is available only on machines with a Precision Touchpad, and contact information is used for palm rejection as well.

### Movement Detection (Movement)

Uses mouse cursor movement (plus the Release Delay after it stops) as a trigger. It cannot match the precision of contact detection, but it does not need a touchpad at all: it works with any pointing device, such as a mouse, a TrackPoint, or [Nape Pro](https://www.gizmodo.jp/2025/11/gizmart-nape-pro.html).

### Auto (Both)

Combines contact and movement detection; it works with whichever method is available in the situation.

## Platform Differences

- **Basis for palm rejection**: A Windows Precision Touchpad reports each contact with a Confidence bit (whether it is a real finger); palm-like contacts are excluded from pointer operation by Windows itself, and YATS's Windows monitor likewise counts only contacts with Confidence set. Linux evdev has no equivalent of Confidence, so YATS classifies contacts itself from raw contact size and typing context.
- **Interaction with tap-to-click**: On Windows, a contact without Confidence is never treated as a tap, so tap-to-click can stay enabled with almost no stray taps while typing. On Linux, a resting palm that shifts can be classified as a tap by libinput, which moves the text caret mid-typing and garbles input. When using YATS, we recommend disabling OS tap-to-click, or combining it with "disable while typing" (dwt).
- **Feel**: With contact detection the condition is "while touching", so you can operate with the cursor perfectly still, finger resting on the pad. With movement detection the condition is "right after moving", so a press from a complete standstill does not trigger — but the same operation works with any pointing device, not just touchpads. Both methods are available on both Windows and Linux (contact detection on Windows requires a Precision Touchpad).
- **Browser scrolling**: On Linux, YATS uses a virtual wheel device for smooth scrolling. Current versions of Zen Browser and Chrome ignore its events, so the default Auto mode in Browser Scrolling (Auto / Smooth / Clicks) sends button clicks to those browsers. If scrolling fails in another browser, choose Clicks.

## Development

The initial code, documentation, etc. for this project were generated by **Antigravity**. Since then, development has continued with the help of multiple AI-assisted tools.

## License

[MIT](LICENSE)

