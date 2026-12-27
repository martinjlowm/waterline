# Waterline

Waterline identifies your houseplants from a photo, looks up how often each one drinks, and
groups them into shared watering visits. The visits are events with reminders in your own
Google Calendar. The app is Rust compiled to WebAssembly, and there is no Waterline server.

The hosting is in [`martinjlowm/aws`](https://github.com/martinjlowm/aws), under `waterline/`.

---

## Tutorial

Run the app on your computer.

1. Install Nix, direnv and devenv.
2. Enter the directory and run `direnv allow`.
3. Run `just serve`.
4. Open `localhost:8080`, press "Add your first plant" and search for `pothos`.

The plant now has a watering plan. Without the two identifiers in the next section, the app
saves it only in this browser.

---

## How-to guides

### Connect Google Calendar

1. Create a project in the [Google Cloud console](https://console.cloud.google.com/).
2. Enable the Google Calendar API.
3. On the consent screen, add the scopes that `app/src/google.rs` lists.
4. Create an OAuth client of type "Web application".
5. Add `http://localhost:8080` and `https://waterline.martinjlowm.dk` as JavaScript origins.
6. Copy `.env.example` to `.env` and set `WATERLINE_GOOGLE_CLIENT_ID`.

While the consent screen is in testing mode, only the test users you list can sign in.

### Turn on photo recognition

1. Create an account at [my.plantnet.org](https://my.plantnet.org/).
2. In the settings, expose the API key and list the same two origins.
3. Set `WATERLINE_PLANTNET_KEY` in `.env`.

### Deploy from GitHub Actions

1. Deploy the hosting once by hand, as `waterline/README.md` in `martinjlowm/aws` describes.
2. In this repository's Actions settings, set the variables and the secret from the table in
   the reference section.
3. Push to `main`.

### Change a workflow

Edit `.github/cdk/main.ts`, run `just synth` and commit both. The "Validate cdkactions
manifests" workflow fails if they differ.

### Upgrade Verus

1. Change the version and both hashes in `nix/verus.nix`.
2. Change the Rust release in `devenv.nix` to the one the Verus release notes name.
3. Change `vstd` in `Cargo.toml` to the version of the same date.
4. Run `just verify`.

---

## Reference

### Layout

| Path | Holds |
|---|---|
| `crates/planner` | Decisions, each proved by Verus |
| `crates/garden` | Plants, watering catalogue, calendar events and the sync plan, without I/O |
| `app` | The Leptos interface, the camera, Google and Pl@ntNet |
| `data/watering.json` | Watering intervals, written by `just data` |
| `.github/cdk` | The source of `.github/workflows` |

### What Verus proves

| Function | Property |
|---|---|
| `schedule::plan` | No plant is watered before its shortest gap or after its longest gap |
| | A visit takes every plant that is ready |
| | Every visit is on the deadline of at least one plant, so none can move later |
| | Every plant that falls due by the horizon has a visit |
| `schedule::Cadence::new` | Any input gives a valid cadence, never longer than the interval |
| `chunks::split`, `chunks::join` | Joining the parts restores the bytes, and each part fits a property |
| `reconcile::reconcile` | Each existing event is either reused or deleted, never both |
| `revisions::newest` | The result is the highest revision |
| `revisions::resolve` | A change that exists on one side only is never discarded |

Serde, the browser and Google Calendar are outside the proofs. Three tests cover the first,
through `just test`.

### Where data lives

| Data | Place | Lifetime |
|---|---|---|
| Plants, settings, name and email address | `localStorage` | Until the browser data is cleared |
| Photo thumbnails | `localStorage` | The same. The calendar does not hold them |
| Google access token | `sessionStorage` | Until the tab closes or the token expires |
| Plants and settings | Every scheduled event | Until the event is deleted |

### Google scopes

| Scope | Use |
|---|---|
| `openid`, `email`, `profile` | Show who is signed in, and detect a change of account |
| `calendar.app.created` | Create the Waterline calendar and its events. No other calendar is reachable |
| `calendar.calendarlist.readonly` | Find the Waterline calendar after the browser is cleared |

### GitHub Actions settings

| Name | Kind | Value |
|---|---|---|
| `WATERLINE_GOOGLE_CLIENT_ID` | Variable | The OAuth client ID |
| `WATERLINE_PLANTNET_KEY` | Variable | The Pl@ntNet key |
| `AWS_DEPLOY_ROLE_ARN` | Variable | The output of the `waterline-deployment` stack. The deploy job is skipped while it is empty |
| `AWS_ORG` | Secret | The JSON that `just org` prints in `martinjlowm/aws` |

---

## Explanation

### Why every event carries the whole garden

The calendar is the backup of the browser. A garden stored once would depend on one event that
a person can delete. Each scheduled event holds a complete copy in its private properties, so
any single event restores everything. The highest revision wins, which makes an interrupted
sync harmless. An event holds 32 kB of properties, so a garden has a limit of 30,000 bytes.
Sync reports an error before that limit cuts anything.

### Why the sign-in lasts one hour

Google issues refresh tokens only to an application with a server. Waterline has none, so it
uses the token model of Google Identity Services. When the token ends, the app keeps working
in the browser, and the next sign-in updates the calendar.

### Why visits are planned this way

A plan waits until some plant reaches its deadline, then waters every plant that is ready. The
"Water early to save a trip" setting decides how early a plant is ready. The proofs bound every
gap. They do not claim that the number of visits is the smallest possible.

### Why the watering data is bundled

The live services were a poor fit. Perenual limits its free tier to 100 requests a day,
Trefle has no watering advice, and OpenFarm shut down. Plantfolio Common Plants has intervals
in days for each season. Its authors are not horticulturists, so the interval is a starting
point. "Soil still moist" lengthens it for your home.

---

## Licences

The code is MIT. `data/watering.json` is an adaptation of
[Plantfolio Common Plants](https://github.com/Luminoid/plantfolio-common-plants) by Luminoid,
under CC BY-NC-SA 4.0. That licence forbids commercial use. `data/trim.mjs` is the adaptation.
