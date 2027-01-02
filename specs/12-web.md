# 12 — Web version (`crates/web`, `ui/src/web/`)

The desktop app in a browser tab, for judges and anyone else who won't compile it. Same screens except Scrims, same Rust code, same suggestions.

## How it works
- **The logic is the desktop app's.** `crates/views` holds everything the screens show. `crates/app` runs it behind Tauri; `crates/web` compiles it to WebAssembly.
- **The interface is the desktop app's too.** `vite build --mode web` swaps the two Tauri modules it imports for `ui/src/web/core.ts` and `event.ts`. The generated bindings stay as they are: `crates/web` takes the same command names and arguments. A test fails if the interface can send a command the web version doesn't know, unless the test lists it as desktop only.
- **No server.** The result is a folder of files. Everything runs in the tab, and nothing the user enters leaves it. The draft is kept in the browser's own storage.
- **The boundary** is four functions that pass JSON through the module's memory (`crates/web/src/exports.rs`, `ui/src/web/backend.ts`). That takes no binding generator and no extra dependency.
- **The notices about the match data** are the desktop app's (specs/06-app.md). The data file keeps the names of unknown champions. The age counts to the visitor's own date, so a page left online starts to warn two weeks after its latest match.

## What differs
| | Desktop | Web |
|---|---|---|
| Opens on | Game 1 of a best of 3 | The same, against the team Cloud9 played last |
| Match data and model | Read from folders on the computer | One file next to the page, made by `cargo setup --web` |
| Icons | Downloaded to the cache | Straight from Riot's Data Dragon |
| Scrims | Saved as files on the computer (specs/14-scrims.md) | No screen, option or button |
| Last screen | Settings | About: what this is, how good the suggestions are, whose data it shows |

Below 1,000 pixels the suggestions come first and the teams below them; below 700 the page is laid out for a phone.

## Making it
`cargo setup --web` writes `target/web` and opens it from this computer. `--no-launch` only makes it. It needs neither WebKit nor the desktop build. On 24 December 2026 the folder was 2.4 MB, and the first suggestions showed 0.2 s after opening it locally. Since 1 January 2027, with how every game went in it, it is 3.9 MB, 2.5 MB of that in the data file.

## In a container
`docker compose up --build` makes and serves the same page with nothing installed but Docker, at `http://localhost:8080`. `BL_PORT` changes the port.

- **No match data goes into the image**, so the image itself may be shared. `.dockerignore` lets only the sources in.
- **The data is read from this computer** when the container starts: the folder next to this one, or `STL_DATA_DIR`. It is mounted read-only. The container doesn't download it.
- The first start trains the model and keeps it in the volume `cache`. Every start reads the matches again, so new ones show after `docker compose restart`. `docker compose down --volumes` removes the model.
- **Only this computer can open the page**, because it shows match data. Opening it to others is publishing: see below.

`crates/setup/src/container.rs` makes the data file, with the same code as `cargo setup --web`. The desktop app isn't in a container: it is a Windows program with a window of its own.

## Publishing it
**The folder contains match data:** `breaking-league.data` holds the draft, line-up, winner, first objectives, gold, deaths and objectives of every game. So:

- It is made in `target/`, which git ignores. Never commit it or build it on GitHub's machines.
- The data licence (4b) lets us show the project to the judges and organisers. It forbids making the data available to others (3a). Unless the organisers say more is allowed, put the site only where we choose who can open it, and give the judges access in the submission.
- Take it down when judging ends (section 6).

## Tests
- `crates/web/tests/web.rs`: every command, bad input, keeping and restoring a draft.
- `ui/src/web/backend.test.ts`: the browser's side of the boundary, with memory that grows in every call.
- `crates/setup/src/container.rs`: what the container says without match data, what may go into the image, and who can open the page.
- `npm --prefix ui run test:web`: the page builds, and the compiled program itself plays a draft on invented games. `scripts/check.sh` makes what it needs.

On 24 December 2026 a best of 3 with the real data, 66 views in all, showed the same champions in the same order with the same reasons as the desktop build. Only the last binary digit of some scores differed.
