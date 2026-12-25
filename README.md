# IDM — vlastní download manager (reverse-engineered POC)

Replikace architektury Internet Download Manageru: multi-connection HTTP Range
stahování s resume, native-messaging host pro prohlížeč a MV3 extension.

> **Stav: POC.** Vše níže je ověřené testy (Rust + Node), ale **E2E v reálném
> Chrome ještě není ověřené** — nebylo spuštěno v prohlížeči. Testy ověřují
> protokol, manifesty a cross-language framing, ne běh v Chrome.

## Komponenty

```
content.js ──postMessage──► background.js ──native messaging──► idm-host ──spawn──► idm (engine)
   (MV3)        (opkódy)         (port)         (stdio rámce)      (Rust)         (multi-conn Range)
```

| Cesta | Co to je |
|---|---|
| `engine/` | Rust download engine (`idm`) + native-messaging host (`idm-host`) |
| `extension/` | MV3 extension (manifest, background, content, schema) |
| `PROTOCOL.md` | protokol vytěžený z reverzu IDM |
| `ENGINE_SPEC.md` | spec engine (retry, HLS/DASH roadmapa) |
| `carve/` | soubory vytáhlé z instalátoru IDM |

### Co engine umí

- **Multi-connection Range** stahování + **resume** (offset + ETag/Last-Modified)
- **Retry/backoff** a single-connection fallback (server bez `Accept-Ranges`)
- **Speed limit** (`--limit-rate`), **proxy** (`--proxy http://…` i `socks5://…`)
- **Cookies / Referer** (`--cookie`, `--referer`)
- **Media backend (yt-dlp)** — YouTube/Vimeo/Twitch/… a streamy (`.m3u8`/`.mpd`/`.f4m`):
  `--force-media`, `--format <ID>`, `--list-formats` (JSON se seznamem formátů)
- **Výběr formátů v prohlížeči** — popup (klik na ikonu) načte URL aktivní záložky,
  vypíše formáty a stáhne zvolený
- **Fronta** (`-q FILE -d DIR`), komentáře `#`, každá URL vlastní proces
- **Scheduler** (`--start-in SEC`, `--start-at HH:MM` / `YYYY-MM-DDTHH:MM`)
- **Auto-kategorizace** (`--category-dir BASE`) — Video/Music/Documents/Compressed/Programs/Other
- **Dynamická segmentace** (`--dynamic --min-split BYTES`) — za běhu štěpí pomalé segmenty podle rychlosti (jako IDM)
- **Přepínač „Via aria2"** v GUI i `--aria2` v CLI — když `aria2c` chybí, **sám se
  doinstaluje** (`scripts/ensure-aria2.sh` / `ensure-aria2.ps1`: apt/dnf/pacman,
  winget/choco/scoop). Escape hatch `IDM_ARIA2_NO_INSTALL=1`.
- **Živý graf segmentů** v Download Progress dialogu — pruhy se plní v reálném
  čase z `.idmmeta` (jeden pruh na spojení + celkový), jako IDM
- **aria2 backend** (`--aria2 [--aria2-path BIN]`) — volitelně deleguje stahování na
  hotový `aria2c` (spolehlivý open-source multi-connection downloader); předává
  spojení, resume, limit, cookie, referer i proxy
- **GUI podle skutečného IDM** — toolbar s ikonami, strom kategorií, sloupce včetně **Q**,
  dialogy Add URL / Download File Info / Options / Scheduler / Properties / Complete /
  **Download Progress s grafem segmentů** (ikony i graf se kreslí za běhu přes PIL)
- **GUI správce stahování** (`idm --serve 127.0.0.1:8080`) — webové okno s frontou,
  progresem, pauzou/pokračováním a odebíráním; fronta přežije restart
- **Shell integrace** — IDM schémata `idmdwnlmfv9://` / `idmreg:` (rozbalení v engine),
  desktop launcher, scheme handler a kontextové menu (Nautilus/Thunar)
- **Nativní okno (GUI)** — `gui/idm_gui.py` (Tkinter): seznam stahování s progresem,
  pauza/pokračovat/odebrat; spustí si vlastní `idm --serve` backend (`--autostart`)
- **Panel u videí v prohlížeči** — malé plovoucí okno s tlačítkem „Download" nad `<video>`
  (opkód 42 → host → engine)

## 0) Jednořádková instalace (nejjednodušší)

```bash
curl -fsSL https://raw.githubusercontent.com/zombiegirlcz/IDM/master/install.sh | bash
```

Stáhne **hotové binárky** z GitHub release (postavené GitHub Actions) — **žádný
git, žádný Rust, žádný kompilátor**, stejně jako když si instaluješ skutečné IDM.
Instaluje se **do uživatelského prostoru** (nikdy systémově), takže nepotřebuje
root a nic nerozbije:

Všechno skončí v **jedné složce**, `$IDM_DIR` (výchozí `~/.idm`):

```
~/.idm/
  bin/        idm  idm-host  ensure-aria2.sh
  gui/        idm_gui.py
  assets/     idm.png  idm.ico
  extension/  instalační skripty + manifesty hostů
  native/     vygenerované wrappery
  state/      settings.json  queue.json  secrets.json
  VERSION
```

Mimo ni jsou jen dvě věci, a obě z nutnosti: symlink `~/.local/bin/idm`
a manifesty hostů v konfiguračních adresářích prohlížečů — jinde je prohlížeč
nehledá.

Do `~/.zshrc` a `~/.bashrc` přibude jeden ohraničený blok: `export IDM_DIR`
a pojistka, která přidá `~/.local/bin` na `PATH`, jen když tam ještě není.

Dál instalátor zaregistruje native-messaging hosta do prohlížečů, desktop
integraci (schémata `idmdwnlmfv9:`/`idmreg:`, kontextové menu) a vytvoří
**ikonu na ploše** „IDM — správce stahování" s vlastní ikonou z `assets/idm.png`.

Proměnné: `IDM_DIR`, `IDM_DOWNLOADS_DIR`, `IDM_LOCAL_SOURCE` (build z lokálního
checkoutu), `IDM_SKIP_GUI_DEPS=1`.

Odinstalace:

```bash
idm uninstall            # stav (fronta, hesla) zůstane
idm uninstall --purge    # včetně stavu
idm uninstall --dry-run  # jen vypíše, co by smazal
```

## 0b) Instalace na Windows (PowerShell)

```powershell
irm https://raw.githubusercontent.com/zombiegirlcz/IDM/master/install.ps1 | iex
```

Nebo si ho nejdřív prohlédni a spusť ručně:

```powershell
irm https://raw.githubusercontent.com/zombiegirlcz/IDM/master/install.ps1 -OutFile install.ps1
powershell -ExecutionPolicy Bypass -File install.ps1
```

Co udělá (vše user-scoped, **bez admina**):

- stáhne **hotové binárky** z GitHub release (žádný Rust, žádný git, žádný kompilátor)
- nainstaluje do `%USERPROFILE%\.idm` (stejný layout jako na Linuxu), uloží `IDM_DIR` a přidá `%IDM_DIR%\bin` na uživatelský `PATH`
- zaregistruje native-messaging hosta do **HKCU** pro Chrome / Edge / Brave / Chromium
- uloží `IDM_ALLOWED_DIR` (host je fail-closed a Windows prohlížeče ho spouštějí bez argumentů)
- vytvoří **ikonu na ploše** a v **menu Start** (`IDM.lnk`) s ikonou `assets\idm.ico` — otevře nativní okno

Parametry: `-DownloadsDir`, `-Prefix`, `-Version`, `-ArchiveUrl`.

> Zástupce míří přímo na `pythonw.exe`, ne na `idm.exe --gui`: `idm.exe` je
> konzolová binárka, takže by zástupce při každém spuštění blikl oknem
> příkazové řádky. `idm --gui` z terminálu funguje na obou systémech.

Odinstalace:

```powershell
powershell -ExecutionPolicy Bypass -File "$env:USERPROFILE\.idm\install.ps1" -Uninstall
```

> Poznámka: host umí `--allowed-dir` i z proměnné `IDM_ALLOWED_DIR` (na Windows není
> shell wrapper). Fail-closed zůstává: bez ani jednoho host skončí chybou a nic nezapíše.


> **Chceš build ze zdroje?** Oba instalátory mají opt-in cestu: Linux
> `IDM_LOCAL_SOURCE=/cesta ./install.sh`, Windows `-SourceDir C:\cesta`. Ta
> vyžaduje Rust toolchain. Výchozí cesta je vždy stažení hotových binárek.

## 1) Build

Engine i host se staví z `engine/`:

```bash
cd engine
cargo build --release
# -> target/release/idm       (engine)
# -> target/release/idm-host  (native messaging host)
```

> **DŮLEŽITÉ:** `extension/com.tonec.idm.json` je **šablona** a její `"path"`
> míří na `/root/IDM/engine/target/release/idm-host`. **Release binárku je nutné
> před načtením extension postavit** (`cargo build --release`), jinak ji
> `install-host.sh` nenajde a Chrome hosta nenačte.
>
> `idm-host` navíc **vyžaduje `--allowed-dir`** (fail-closed: bez něj skončí
> s chybou a nic nezapíše). Chrome spouští hosta bez argumentů, takže
> `install-host.sh` vygeneruje wrapper skript, který `--allowed-dir` dodá, a do
> manifestu vloží cestu k tomuto wrapperu (viz krok 2).

## 2) Instalace native hosta

```bash
cd extension
./install-host.sh
```

Skript:

1. vygeneruje wrapper `~/.idm/native/idm-host-wrapper.sh`, který
   spouští `idm-host --engine <idm> --allowed-dir <downloads>`,
2. vygeneruje **instalovaný** manifest `~/.idm/native/com.tonec.idm.json`,
   jehož `"path"` míří na wrapper (a `allowed_origins` převezme ze šablony),
3. symlinkne tento instalovaný manifest do `NativeMessagingHosts` adresářů
   přítomných Chromium prohlížečů (`google-chrome`, `chromium`, `microsoft-edge`,
   `Brave-Browser`).

Download adresář lze změnit: `IDM_DOWNLOADS_DIR=/cesta ./install-host.sh`.

Ověření, že symlink vznikl a wrapper má `--allowed-dir`:

```bash
cat ~/.idm/native/idm-host-wrapper.sh   # obsahuje --allowed-dir
ls -l ~/.config/google-chrome/NativeMessagingHosts/com.tonec.idm.json
# očekáváno: symlink -> ~/.idm/native/com.tonec.idm.json
```

Odinstalace: `./install-host.sh --uninstall`

## 3) Načtení unpacked extension

1. Otevři `chrome://extensions`
2. Zapni **Developer mode** (vpravo nahoře)
3. **Load unpacked** → vyber `extension/`
4. Zkontroluj, že **ID extension je `gnhajaopemmibmjhkaafdebogmkkcljc`**

ID je deterministické — je odvozené z pole `key` v `extension/manifest.json`
(sha256 veřejného klíče → prvních 16 bajtů → písmena a–p). Stejné ID **musí**
být v manifestu hosta v `allowed_origins`, jinak Chrome hosta odmítne.
(Šablona `extension/com.tonec.idm.json` i vygenerovaný
`~/.idm/native/com.tonec.idm.json` mají stejné ID.)

Ověření shody ID:

```bash
cd extension
python3 - <<'PY'
import json, base64, hashlib
m = json.load(open('manifest.json'))
h = json.load(open('com.tonec.idm.json'))
der = base64.b64decode(m['key'])
eid = ''.join(chr(97 + int(c, 16)) for c in hashlib.sha256(der).hexdigest()[:32])
print('derived :', eid)
print('allowed :', h['allowed_origins'][0])
print('MATCH   :', ('chrome-extension://' + eid + '/') in h['allowed_origins'])
PY
# očekáváno: MATCH : True
```

## 3b) Zkratky v příkazové řádce

| Zkratka | Dlouhý název | Význam |
|---|---|---|
| `-o` | `--output` | soubor, nebo složka (existující, či cesta končící `/`) |
| `-d` | `--output-dir` | cílová složka |
| `-f` | `--format` | formát videa |
| `-lf`, `-F` | `--list-formats` | vypíše dostupné formáty |
| `-c` | `--resume` | pokračovat v přerušeném stahování |
| `-n` | `--connections` | počet spojení |
| `-r` | `--limit-rate` | limit rychlosti v bajtech/s |
| `-q` | `--queue` | soubor se seznamem URL |
| `-b` | `--cookies-from-browser` | cookies z prohlížeče |
| `-x` | `--proxy` | proxy |
| `-a` | `--aria2` | stahovat přes aria2c |
| `-y` | `--yt-dlp` | vynutit yt-dlp |
| `-C` | `--category-dir` | třídit do podsložek podle typu |
| `-w` | `--start-in` | počkat zadaný počet sekund |
| `-t` | `--start-at` | začít v daný čas |

```bash
idm -lf URL                      # vypíše formáty
idm -f 137+140 -o ~/Videa/ URL   # formát a složka
idm -c -n 8 -o film.mp4 URL      # pokračovat, 8 spojení, konkrétní soubor
idm -q seznam.txt -d ~/Stažené   # fronta ze souboru
```

## 4) Ověření, že host odpovídá (ping)

Otevři service worker extension (v `chrome://extensions` → **Inspect views:
service worker**) a v konzoli:

```js
chrome.runtime.sendMessage({ type: 'ping' }, console.log)
// očekáváno: { ok: true, msg: 'pong', ... }
```

Případně mimo prohlížeč (přímý stdio ping na hosta):

```bash
printf '\x06\x00\x00\x00{"action":"ping"}' | ./engine/target/release/idm-host --engine ./engine/target/release/idm
# odpověď: [4B LE len][JSON] {"ok":true,"msg":"pong"}
```

Zkus stáhnout soubor (spustí engine přes hosta):

```js
chrome.runtime.sendMessage(
  { type: 'download', url: 'https://example.com/soubor.zip', output: '/tmp/soubor.zip' },
  console.log,
)
```

## 4b) GUI správce stahování

Engine umí i okno správce (jako IDM), bez jakýchkoli nových závislostí:

```bash
cd engine
cargo build --release
./target/release/idm --serve 127.0.0.1:8080 \
    --output-dir ~/Downloads --state-dir ~/.idm/state
# -> [*] IDM GUI on http://127.0.0.1:8080
```

Otevři `http://127.0.0.1:8080`:

- nahoře vložíš URL a dáš **Stáhnout**
- tabulka ukazuje **progres**, **stav** (running / paused / done / error) a **velikost**
- u každé položky **Pauza** / **Pokračovat** / **Odebrat**
- fronta se ukládá do `--state-dir/queue.json`, takže **přežije restart** procesu
  (nedokončené položky se po startu objeví jako `paused`)

Progres se bere z `.idmmeta` sidecaru, který si engine vede kvůli resume, takže
pauza je skutečné zabití workeru a pokračování je skutečný `--resume`.

## 4c) Shell integrace (jako IDM v Exploreru)

```bash
cd extension
./install-shell.sh                      # instalace
IDM_DOWNLOADS_DIR=/x ./install-shell.sh # jinam
./install-shell.sh --uninstall          # odinstalace
```

Co se nainstaluje (vše do `$HOME` / XDG, nikdy systémově):

- **GUI launcher** `~/.local/share/applications/idm-download.desktop`
  (spustí `idm --serve`, tedy webový správce stahování)
- **scheme handler** `idm-scheme.desktop` pro reálná IDM schémata
  `x-scheme-handler/idmdwnlmfv9` a `x-scheme-handler/idmreg`
  (+ registrace v `mimeapps.list`)
- **wrapper**, který předá příchozí URL (`%u`) enginu
- **kontextové menu** v souborovém manažeru:
  Nautilus skript i Thunar custom action „Stáhnout s IDM“,
  které výběr obalí jako `idmdwnlmfv9://file://…`

Engine sám tato schémata rozumí: `idm "idmdwnlmfv9://https://x/y.zip"` stáhne
`https://x/y.zip`, a holý `idmreg:` trigger je neškodný no-op (žádný soubor).

## 5) Testy

Vše jedním příkazem (vyžaduje **Node 22+**):

```bash
npm test            # bez Rustu: Node sady (extension, GUI, instalátor)
WITH_RUST=1 npm test  # celá matice včetně cargo
```

`npm test` spouští `scripts/test.sh`, který postupně: (1) `cargo build --release`
(kvůli nasazené release binárce a guardu na její čerstvost), (2) `cargo test`,
(3) `node --test` na všechny `extension/test/*.test.mjs` **kromě** `chrome_e2e.test.mjs`
(ten potřebuje funkční Chromium + display, spouští se ručně).

Kroky (1) a (2) jsou **opt-in přes `WITH_RUST=1`** — bez něj se nic nekompiluje
a `release_host.test.mjs` se přeskočí, protože žádná release binárka vzniknout
neměla. S `WITH_RUST=1` ten guard naopak padá, když binárka chybí nebo je stará.

**Požadavky:** Node 22 nebo novější (`node --test`, `zlib.crc32`); Rust
toolchain (`cargo`) jen pro `WITH_RUST=1`. CI:
`.github/workflows/test.yml` volá `WITH_RUST=1 npm test`.

### Rust

```bash
cd engine
cargo test
```

Pokrývá:
- `integration.rs` — multi-connection Range, fallback bez Range, kill+resume, retry při přerušení
- `host_protocol.rs` — rámcování, ping, spawn+CRC
- `host_security.rs` — odmítnutí non-http(s) URL, output mimo `--allowed-dir`, fail-closed bez `--allowed-dir`, `..` traversal, symlink escape
- `host_contract.rs` — host echo `id` (korelace odpovědí)
- `media_backend.rs` — yt-dlp backend se stub binárkou: seznam formátů, download s `-f`, auto-detekce media URL, `--no-media`
- `proxy.rs` — stahování přes **vlastní lokální HTTP forward proxy** (důkaz, že `--proxy` se opravdu použije) + CRC
- `queue.rs` — fronta: 3 URL z jednoho seznamu, CRC všech
- `schedule.rs` — `--start-in` zpozdí první požadavek (měřeno na origin serveru)
- `category.rs` — auto-kategorizace do `Video/`, `Music/`, `Documents/`, `Compressed/`, `Programs/`, `Other/`
- `host_category.rs` — host respektuje `category_dir` a soubor reálně skončí ve správné podsložce
- `aria2_backend.rs` — `--aria2`: reálné stažení přes `aria2c` (CRC) i předání voleb (stub loguje argv)
- `aria2_autinstall.rs` — `--aria2` bez nainstalovaného aria2c spustí ensure skript a použije výsledek
- `gui_aria2.rs` — `/api/add` přijme `aria2:true` a položka si ho pamatuje
- `gui/test/live_graph.test.mjs` — živý graf: pruhy se plní z `.idmmeta` (1.0/0.5/0.0/1.0)
- `scheme.rs` — IDM schémata: `idmdwnlmfv9://<url>` se rozbalí a stáhne (CRC), `idmreg:` trigger je no-op success
- `gui/test/native_gui.test.mjs`
- `gui/test/idm_look.test.mjs` — struktura okna podle IDM (toolbar, strom, sloupce včetně Q, ikony, Download Progress s grafem segmentů) — nativní okno: Tk se postaví pod xvfb, API klient reálně stáhne soubor přes `idm --serve` (CRC)
- `extension/test/panel.test.mjs` — panel nad videem: injektuje se jen u videí, tlačítko emituje opkód 42

### Extension (Node)

```bash
cd /root/IDM
node --test extension/test/
```

Pokrývá:
- `message_schema.test.mjs` — MV3 manifest, opkódy vs `PROTOCOL.md`, frame codec, scheme reject, onConnect/korelace `id`, host manifest + cesta na disku, pinned ID vs `allowed_origins`, `install-host.sh` (existence, wrapper s `--allowed-dir`, vygenerovaný instalovaný manifest)
- `host_e2e.test.mjs` — **cross-language**: `encodeFrame` ze `schema.js` → skutečný `idm-host` → `decodeFrame` (ping, download+CRC, chybový případ)
- `capture_dom.test.mjs` — **funkční DOM** (jsdom): reálné `<video>`/`<a download>`/klik → opkódy `[22]`/`[41]`/`[39]` → `background.js` → skutečný `idm-host` → soubor s CRC32
- `media_ui.test.mjs` — schéma pro `list_formats`/`normalizeFormats`/media download options (+ `category_dir`), manifest `action.default_popup`, popup skript (čte URL záložky, ptá se na formáty, posílá download)
- `shell_integration.test.mjs` — `install-shell.sh` na throwaway `$HOME`: validní desktop soubory, registrace schématu v `mimeapps.list`, wrapper s `%u`, kontextové akce, `--uninstall`
- `release_host.test.mjs` — regresní guard na **nasazenou release binárku** (`target/release/idm-host`, ne `CARGO_BIN_EXE_*`): existence, **čerstvost** (nesmí být starší než `src/bin/idm_host.rs`) a fail-closed bez `--allowed-dir` — bez `WITH_RUST=1` se přeskočí (nic se nekompilovalo)

## Bezpečnost

- **Instalátor `idman643build15.exe` se NIKDY nespouští** — je `requireAdministrator`,
  Windows-only; na této mašině hrozí bootloop. Analýza je pouze statická.
- Host je trust boundary: validuje schéma URL (jen http/https) a output cestu
  **před** spuštěním procesu. `--allowed-dir` je **povinný** — bez něj host
  fail-closed skončí s chybou a nezapíše nic; v produkci ho dodává wrapper
  z `install-host.sh`.

### Hesla k serverům (Site Logins)

Heslo zadané v Options → Site Logins **není na disku v plaintextu**. Leží
v `STATE_DIR/secrets.json`, zašifrované ChaCha20-Poly1305; v `settings.json`
a `queue.json` zůstává jen `password_ref` / `auth_ref` ve tvaru
`secret:<16 hex>` a uživatelské jméno.

- **Klíč** je 32 bajtů z OS CSPRNG. Při buildu s `--features keyring` jde do
  OS keyringu (služba `idm`, účet `secrets-key`); jinak do
  `STATE_DIR/secrets.key` s právy 0600. Options → Site Logins vždy ukazuje,
  která z těch dvou možností platí — „encrypted, key in system keyring" vs.
  „key in a local file (no system keyring available)". Feature je **opt-in**,
  protože backendy keyringu vyžadují systémovou knihovnu (Secret Service /
  libdbus) a default-on by znamenal, že `cargo build` na stroji bez ní spadne.
- **Do enginu** se heslo dostane proměnnou prostředí (`--auth-env`), nikdy
  argumentem: `argv` je čitelné z `ps` a `/proc/<pid>/cmdline`, `environ` jen
  pro vlastníka. yt-dlp ani aria2c proměnnou nedědí.
- **Z API se heslo nedá přečíst.** `POST /api/secrets` ho uloží a vrátí jen
  referenci, `GET /api/items` `auth` neposílá a z proxy URL vyřízne heslo.
  Čtecí endpoint neexistuje — engine si heslo odemyká sám ve chvíli stahování.
- **Migrace** starých souborů proběhne při prvním *zápisu* (OK v Options,
  uložení fronty), ne při čtení. Předtím se udělá záloha
  `settings.json.pre-secrets` / `queue.json.pre-secrets` (0600), která se
  nemaže. Když se do trezoru zapsat nepodaří, **plaintext zůstane** a migrace
  se zkusí znovu — ztratit heslo je horší než ho mít ještě den v plaintextu.
- **Co to neřeší:** útočník s přístupem k tvému účtu si klíč přečte (z
  keyringu po odemčení session, nebo ze `secrets.key`) a trezor otevře.
  Šifrování chrání zálohy, kopie `STATE_DIR` a cizí uživatele téhož stroje,
  ne tebe před sebou samým.

Design: `docs/superpowers/specs/2026-10-14-auth-at-rest-design.md`.

## Co ještě NENÍ hotové

- **E2E v reálném Chrome** — neověřeno v prohlížeči (testy ověřují protokol, ne běh)
- **Plné GUI** — jen CLI + popup; chybí seznam stahování s progresem, pozastavit/pokračovat, odebrat
- **Shell integrace** — pravé tlačítko → „Stáhnout s IDM“
- **Dynamická segmentace podle rychlosti** — segmenty jsou statické
- **Windows / Android build** — engine je teď Linux (aarch64/x86_64)
- **Dynamická analýza `idmcchandler2_64.dll`** — blokováno (nutný Windows/Wine; zde jen statická analýza)
- HLS/DASH, proxy, throttle v engine (jen v `ENGINE_SPEC.md`)