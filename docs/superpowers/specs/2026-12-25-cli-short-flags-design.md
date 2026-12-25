# Krátké přepínače v CLI

**Záměr.** Jednodušší ruční ovládání `idm` z terminálu: zkratky pro nejčastější
volby. Schváleno uživatelem 2026-12-25.

| Zkratka | Přepínač |
|---|---|
| `-o` | `--output` — soubor, nově i složka |
| `-d` | `--output-dir` |
| `-f` | `--format` |
| `-lf`, `-F` | `--list-formats` |
| `-c` | `--resume` |
| `-n` | `--connections` |
| `-r` | `--limit-rate` |
| `-q` | `--queue` |
| `-b` | `--cookies-from-browser` |
| `-x` | `--proxy` |
| `-a` | `--aria2` |
| `-y` | `--yt-dlp` |
| `-C` | `--category-dir` |
| `-w` | `--start-in` |
| `-t` | `--start-at` |

**Chování.**
- `-o` je složka, když cesta existuje jako složka nebo končí oddělovačem;
  jinak soubor. Explicitní `-o SLOŽKA` má přednost před `-d` i `-C`, stejně
  jako ji měl `-o SOUBOR`.
- clap víceznakové zkratky neumí, takže se přesně `-lf` (před `--`) přepíše
  na `--list-formats` ještě před parsováním.
- Médium stahované do složky se jmenuje podle titulku, ne podle URL. Jinak by
  se každé YouTube video jmenovalo `watch` a druhé by se s prvním srazilo.

**Mimo rozsah.** Interní volby (`--serve`, `--secrets-*`, `--api-token`,
`--report`, …) zkratku nemají. Dlouhé názvy se nemění.

**Přístupy.** (1) `-o` pozná soubor i složku — zvoleno. (2) `-o` jen složka —
rozbije okno, frontu i hosta, kteří předávají `-o SOUBOR`. (3) `-o` jen soubor,
`-d` složka — nejjednodušší, ale nesplní požadavek.
