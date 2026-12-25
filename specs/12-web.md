# 12 — Web version (`crates/web`, `ui/src/web/`)

The desktop app in a browser tab, for judges and anyone else who won't compile it. Same screens, same Rust code, same suggestions.

## How it works
- **The logic is the desktop app's.** `crates/views` holds everything the screens show. `crates/app` runs it behind Tauri; `crates/web` compiles it to WebAssembly.
- **The interface is the desktop app's too.** `vite build --mode web` swaps the two Tauri modules it imports for `ui/src/web/core.ts` and `event.ts`. The generated bindings stay as they are: `crates/web` takes the same command names and arguments. A test fails if the interface can send a command the web version doesn't know.
- **No server.** The result is a folder of files. Everything runs in the tab, and nothing the user enters leaves it. The draft is kept in the browser's own storage.
- **The boundary** is four functions that pass JSON through the module's memory (`crates/web/src/exports.rs`, `ui/src/web/backend.ts`). That takes no binding generator and no extra dependency.

## What differs
| | Desktop | Web |
|---|---|---|
| Opens on | Game 1 of a best of 3 | The same, against the team Cloud9 played last |
| Match data and model | Read from folders on the computer | One file next to the page, made by `cargo setup --web` |
| Icons | Downloaded to the cache | Straight from Riot's Data Dragon |
| Third screen | Settings | About: what this is, how good the suggestions are, whose data it shows |

Below 1,000 pixels the suggestions come first and the teams below them; below 700 the page is laid out for a phone.

## Making it
`cargo setup --web` writes `target/web` and opens the page in it (`target/web/public`) from this computer. `--no-launch` only makes it. It needs neither WebKit nor the desktop build. On 24 December 2026 the folder was 2.4 MB, and the first suggestions showed 0.2 s after opening it locally.

## Publishing it
**The folder contains match data:** `breaking-league.data` holds the draft, line-up, winner and first objectives of every game. So:

- It is made in `target/`, which git ignores. Never commit it or build it on GitHub's machines.
- The data licence (4b) lets us show the project to the judges and organisers. It forbids making the data available to others (3a). Unless the organisers say more is allowed, the site stays behind a password that only they get. The address may be public, the password not.
- Take it down when judging ends (section 6).

**The lock** (`ui/hosting/`, copied into `target/web` before any match data is). `middleware.js` runs on Vercel before every file, whatever its path, and asks for the password with the browser's own dialog. It compares digests, and it stays shut when `SITE_PASSWORD` isn't set or is shorter than 12 characters. `vercel.json` serves nothing but `public/`, tells search engines to stay away, and lets the page load only its own files and Riot's icons.

**To Vercel**, from `target/web` after `cargo setup --web`. The first command asks which project to use:

```bash
npx vercel link
```

```bash
npx vercel env add SITE_PASSWORD production --sensitive
```

```bash
npx vercel build --prod
```

```bash
npx vercel deploy --prebuilt --prod
```

`--prebuilt` uploads only what `vercel build` made. `cargo setup --web` empties `public/` and leaves the project link, so the last two commands are enough for an update. Then check from a private window that the page and `/breaking-league.data` both ask for the password.

## Tests
- `crates/web/tests/web.rs`: every command, bad input, keeping and restoring a draft.
- `ui/src/web/backend.test.ts`: the browser's side of the boundary, with memory that grows in every call.
- `ui/hosting/middleware.test.ts`: opens with the password only, on every path, and for nobody when none is set.
- `npm --prefix ui run test:web`: the page builds, and the compiled program itself plays a draft on invented games. `scripts/check.sh` makes what it needs.

On 24 December 2026 a best of 3 with the real data, 66 views in all, showed the same champions in the same order with the same reasons as the desktop build. Only the last binary digit of some scores differed.
