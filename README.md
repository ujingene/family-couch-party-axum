# 🎉 Family Couch Party (Axum + WebSockets)

A self-hosted, single-binary LAN party game built in **Rust** with **Axum** and **WebSockets**. Turn your living-room TV or laptop into a shared game board while family members join from their phones or share a device in **Pass & Play** mode—with zero internet dependency, zero external databases, and zero audio asset files.

![Terminal QR Startup](docs/screenshots/terminal-qr.png)

## ✨ Features

* **Two Family Game Modes:**
  * **🧠 Family Quiz (25 Rounds):** Curated questions covering Bible heroes & stories, Kenyan history & wildlife, and kid-friendly riddles, complete with fun facts on reveal and `+25` streak bonuses.
  * **🎭 Family Charades (8 Acts):** Rotates an Actor each round and displays a secret acting prompt and tip exclusively on the Actor's device while everyone else guesses on theirs.
* **Shared-Device Pass & Play:** Two players (such as younger kids sharing a laptop or tablet) can play on the same screen with sequential turns, hidden choices between turns, individual undo (`↩ Change`), and separate leaderboard scores.
* **Zero-Config LAN Join + Terminal QR Code:** Automatically detects your local Wi-Fi IP on startup and prints a scannable Unicode QR code directly in the terminal.
* **Zero-Dependency Web Audio Synthesizer:** Generates crisp arcade button taps, turn-switch chimes, reveal chords, and championship podium fanfares via the browser Web Audio API—baked directly into the binary.
* **Host TV Remote & Keyboard Controls:** Full host toolbar (`⬅ Prev`, `👀 Reveal Answer`, `🏆 Scoreboard`, `Next ➔`) plus `ArrowLeft`, `ArrowRight`, and `Enter` shortcuts for Google TV remotes and keyboards.

## 📸 Screenshots

| Mode Selector | Quiz Stage (Host TV) | Charades Stage (Host TV) |
| :---: | :---: | :---: |
| ![Mode Selector](docs/screenshots/mode-select.png) | ![Quiz Stage](docs/screenshots/quiz-stage.png) | ![Charades Stage](docs/screenshots/charades-stage.png) |

---

## 🛠️ Setup & Installation

### Prerequisites
* **Rust toolchain** (`cargo` / `rustc` 1.85+ with Edition 2024 support)
* All devices (Host laptop, Google TV, phones/tablets) connected to the **same home Wi-Fi network**

### 1. Clone & Compile
```bash
git clone git@github.com:ujingene/family-couch-party-axum.git
cd family-couch-party-axum
cargo build --release

```

### 2. Open Port `3030` on Linux Firewall (Fedora / RHEL)

Fedora's `firewalld` blocks incoming LAN traffic by default. Open TCP port `3030` permanently so phones and your TV can connect over Wi-Fi:

```bash
sudo firewall-cmd --permanent --add-port=3030/tcp
sudo firewall-cmd --reload

```

### 3. Install as a Standalone Binary & Desktop App (Optional)

Copy the compiled binary into `~/.local/bin` and create a Fedora desktop entry so you can launch family game night directly from your app grid:

```bash
mkdir -p ~/.local/bin ~/.local/share/applications
cp target/release/wanjiras-fun-time ~/.local/bin/

cat << 'EOF' > ~/.local/share/applications/wanjiras-fun-time.desktop
[Desktop Entry]
Name=Wanjira Family Party
Comment=Launch the local family quiz and charades server
Exec=/home/<hostname>/.local/bin/wanjiras-fun-time
Icon=applications-games
Terminal=true
Type=Application
Categories=Game;
EOF

update-desktop-database ~/.local/share/applications

```

---

## 🚀 How to Launch

1. **Start the Server:**
* **From Terminal:** Run `wanjiras-fun-time` (or `cargo run --release` inside the project folder).
* **From Fedora App Grid:** Press `Super`, search **Wanjira Family Party**, and press `Enter`.


2. **Note the Join Details:**
* The terminal prints the **Host TV URL** (`http://localhost:3030`), the **Phone Join URL** (`http://<your-lan-ip>:3030`), and a **scannable QR code**.


3. **Open the Main Screen (Google TV or Laptop):**
* **Option A (Google TV Browser):** Open a TV browser such as **TV Bro** on your Google TV, navigate to `http://<your-lan-ip>:3030`, and click **📺 TV / Host Screen**.
* **Option B (Cast from Laptop):** Open `http://localhost:3030` in Brave/Chrome on your laptop, click **📺 TV / Host Screen**, and cast the tab to your TV.
* *(Tip: Clicking **📺 TV / Host Screen** directly unlocks the browser's Web Audio API so TV speakers play all game chimes and fanfares.)*



---

## 🎮 How to Play

### Step 1: Join on Player Devices

1. On each phone, tablet, or shared laptop, scan the terminal QR code or open `http://<your-lan-ip>:3030`.
2. Tap **🎮 Player Controller**.
3. Select a quick-join player button (e.g., **👨 Dad**, **👩 Mom (Maggie)**), enter a custom name, or tap **👦👧 Share: Joshua & Anna** to register two players on a single shared device.

### Step 2: Choose a Game Mode & Start

On the **TV / Host Screen**, toggle between **🧠 Quiz** and **🎭 Charades** in the top bar, verify everyone appears in the lobby, and press **Start Game ▶**.

### Step 3: Playing Each Round

* **🧠 In Quiz Mode:**
* Everyone reads the question on the TV and taps their colored shape (`▲`, `◆`, `●`, `■`) on their controller.
* **Shared-Device Turn Order:** On a shared device, Player 1 taps first while Player 2's choice stays hidden; the screen then chimes and switches to Player 2's turn.
* **Change Pick (`↩ Change`):** Before everyone locks in, players can tap **↩ Change** to fix an accidental tap.
* **Scoring:** `+100 pts` per correct answer, plus a `+25 pt` streak bonus (`🔥`) for 2 or more correct answers in a row.


* **🎭 In Charades Mode:**
* One player is chosen as the **🎭 Actor** each round (rotating automatically).
* Only the Actor's device displays the secret card and acting tip—everyone else sees 4 guess buttons.
* The Actor acts out the prompt without speaking while family members lock in their guesses.
* **Scoring:** `+100 pts` (plus streak bonuses) for each correct guesser, and `+50 pts` to the Actor for every family member who guesses right.



### Step 4: Host Controls & Keyboard Shortcuts

The Host TV screen provides persistent controls at the bottom of every stage:

* **`⬅ Prev` (`ArrowLeft`):** Go back to the previous question/act.
* **`👀 Reveal Answer` (`Enter` / `ArrowRight` during play):** Reveal the answer early and show the fun fact.
* **`🏆 Scoreboard`:** Jump to the medal podium leaderboard at any point.
* **`Next ➔` (`Enter` / `ArrowRight` after reveal):** Advance to the next round.
* **`🔄 Play Again (Reset Scores)`:** Return to the lobby with all player names kept and scores reset to `0`.

---

## 🏗️ Project Structure

```text
├── Cargo.toml          # Dependencies: axum (ws), tokio, serde, serde_json, qr2term
├── docs/
│   └── screenshots/    # Terminal QR and gameplay UI screenshots
└── src/
    ├── main.rs         # Axum HTTP/WS server, broadcast state machine & round scoring
    └── index.html      # Embedded Host TV & Controller UI + Web Audio synthesizer

```

## 📄 License

MIT

```

```
