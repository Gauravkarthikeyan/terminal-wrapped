# terminal-wrapped

**Spotify Wrapped, but for your terminal.**

Every December my music app tells me I listened to the same three songs 900
times. My terminal knows far more embarrassing things about me: how many times I
typed `gti`, how often I `git push --force` after midnight, and that `ls` is
somehow my second most-used "program". So I'm building the Wrapped it deserves.

<img src="docs/demo.svg" alt="terminal-wrapped revealing, one slide at a time: 160 commands, git as the top program, git status as the favourite git command, a busiest hour of 00:00 with 72% of commands after midnight, Wed 26 Nov 2025 as the most chaotic day, a 137-character docker run one-liner, a 12-minute cargo build, two forgotten sudos, sl as the signature typo, and the persona The Force Pusher." width="565">

That's a real run on the sample history in [`examples/`](examples/), a made-up
week of a student who codes at night, recorded from the terminal and turned
into an SVG by [`scripts/demo_svg.py`](scripts/demo_svg.py). Piped, or with
`--plain`, you get everything at once:

```text
$ terminal-wrapped --plain examples/night-owl.zsh_history
    160 commands  examples/night-owl.zsh_history

160 commands, 160 with timestamps
top programs:
      63  git
      26  ls
      21  cargo
      13  vim
      11  docker
git: status (28), push (12), commit (11)
busiest hour: 00:00
  00 █▆▄▁                  ▁▇ 23
night owl: 72% of commands between 00:00 and 05:00
longest streak: 8 days
most chaotic day: Wed 26 Nov 2025 (31 commands)
longest command: 137 characters
longest wait: cargo, 12 min 34 s
forgot sudo: 2 times
typos: sl → ls (4x), gti → git (1x)

you are The Force Pusher
  History is written by whoever ran `git push --force` last.
  with traces of: The 3 AM Git Pusher, The Fat Finger, The Night Owl

sudo: 2  force pushes: 5  pipes per command: 0.03
```

(Run with `TZ=Asia/Kolkata`; hours are bucketed in your local time zone.)
`--json` prints the same numbers as JSON, aggregates only, never your commands.

`--card wrapped.svg` also writes a card to share. Same rule: program names and
counts, never a full command line.

<img src="docs/card.svg" alt="A shareable card: 'you are The Force Pusher', top programs as bars (git 63, ls 26, cargo 21, vim 13, docker 11), 160 commands, 72% after midnight, an 8 day streak, and the signature typo sl → ls." width="360">

## Try it

```sh
cargo install --git https://github.com/Gauravkarthikeyan/terminal-wrapped
terminal-wrapped
```

Needs Rust 1.88 or newer. Prebuilt binaries for Linux, macOS and Windows go up
on the releases page with each tagged version. From a clone:

```sh
cargo run --release                       # finds your bash, zsh and fish history
cargo run --release -- ~/.zsh_history     # or point it at specific files
cargo run --release -- --plain            # no animation; also --json, --fast, --help
cargo run --release -- --card me.svg      # plus a card to share
cargo run --release -- --year 2026        # just this year, compared with last (needs timestamps)
```

No dependencies, nothing leaves your machine. It reads the files and prints.
Colours come from your terminal's own 16-colour palette, and `NO_COLOR` turns
them off.

## Which shells

| Shell | Where it looks | What it understands |
|---|---|---|
| bash | `$HISTFILE`, `~/.bash_history` | `HISTTIMEFORMAT` timestamp lines (`#1764096000`) |
| zsh | `$HISTFILE`, `$ZDOTDIR/.zsh_history`, `~/.zsh_history`, `~/.histfile` | `EXTENDED_HISTORY`, multi-line commands, metafied bytes |
| fish | `$XDG_DATA_HOME/fish/fish_history` (or `~/.local/share/...`) | `- cmd:` / `when:` / `paths:` records, `\n` and `\\` escapes |

A file is matched by name first and by its first line otherwise, so a renamed
backup like `history-2025.txt` still works.

## How it works

```text
  ~/.bash_history ─┐
  ~/.zsh_history  ─┼─▶ detect ──▶ parse::{bash,zsh,fish} ──▶ Vec<Entry> ──▶ stats ──▶ output
  fish_history    ─┘   name,      one parser per format       command,        │         ▲
                       first line                              timestamp?     ▼         │
                                                               shell       persona ─────┘
```

Every parser produces the same `Entry { command, timestamp, shell }`, so the
stats never care which shell a command came from.

The persona is a list of rules, each scoring how far past its threshold your
history goes (`2.0` = twice the bar). The strongest one is you; the others that
cleared their bar are listed as traits. Generic personas like the Night Owl
have a higher bar so the specific ones get a chance.

### Things I didn't expect

- **zsh history isn't UTF-8.** zsh "metafies" its history file: any byte in
  `0x83..=0x9f` is written as `0x83` followed by the byte XOR `0x20`. Plenty of
  UTF-8 sequences contain those bytes (🚀 is `F0 9F 9A 80`), so reading the file
  naively turns emoji and a lot of CJK text into mojibake. The parser unmetafies the raw bytes before
  decoding (`src/parse/zsh.rs`).
- **fish history looks like YAML but isn't.** fish writes it with its own
  serialiser that only escapes backslashes and newlines. A small line scanner is
  more faithful than a YAML crate that would choke on unquoted `: ` inside
  commands.
- **`git -C ../repo pull` broke my first git stats.** The subcommand isn't the
  first non-flag word: `-C`, `-c`, `--git-dir` and friends take a value.
- **Typo detection needs a frequency check.** `gti` is one edit away from
  `git`, but `cp` is also one edit away from `cd`. A program only counts
  as a typo if the command it's one edit away from is used at least 5× more.
- **`sudo !!` never appears in a history file.** Bash and zsh expand `!!`
  before saving the line, so the history holds `sudo apt install jq` right after
  `apt install jq`. That pair is what gets counted as a forgotten sudo. The
  date on the "most chaotic day" slide comes from Howard Hinnant's
  `civil_from_days`, about ten lines, instead of a date crate.
- **zsh only knows how long a command ran if it waits to save it.** With
  `INC_APPEND_HISTORY` the line is written before the command starts, so the
  elapsed field is always 0 and the "longest wait" slide never shows up.
  `INC_APPEND_HISTORY_TIME` (or the default, saving on exit) records real times.
- **The standard library can't tell you your time zone.** Rather than add a time
  crate for one number, it asks `date +%z`.

## Roadmap

- [x] bash, zsh and fish parsers, auto-detection
- [x] stats: programs, git subcommands, hour of day, streaks, night-owl score, typos, `--force`
- [x] a terminal personality ("The 3 AM Git Pusher", "The Docker Whisperer", ...)
- [x] animated slide-by-slide reveal, plus `--plain` and `--json`
- [x] a shareable SVG card (`--card`)
- [x] more slides: most chaotic day, longest one-liner, forgotten `sudo`
- [x] release workflow: Linux (musl), macOS and Windows binaries on every `v*` tag
- [x] `--year` for histories with timestamps
- [x] a year-over-year slide with `--year`: change in commands, fastest riser, newcomer
- [x] most-touched files, from the `paths:` list fish keeps for each command (local slides only)
- [x] zsh's elapsed-time field: your longest-running command

## License

MIT
