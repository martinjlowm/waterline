# Waterline

Waterline identifies your houseplants from a photo, looks up how often each one drinks, and
groups them into shared watering visits. The visits are events with reminders in your own
Google Calendar. The app is Rust compiled to WebAssembly, and there is no Waterline server.
Photos never leave your device, because the recognition model runs in the browser.

This repository builds and releases the app.
[`martinjlowm/aws`](https://github.com/martinjlowm/aws) hosts it, under `waterline/`.

---

## Tutorial

Run the app on your computer.

1. Install Nix, direnv and devenv.
2. Enter the directory and run `direnv allow`.
3. Run `just serve`.
4. Open `localhost:8080`, press "Add your first plant" and search for `pothos`.

The plant now has a watering plan. Without the client ID in the next section, the app saves
it only in this browser.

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

### Refresh the watering data

1. Run `just data <commit>` with a commit of Plantfolio Common Plants.
2. Run `just embed`, which gives the new plant names their embeddings.
3. Run `just test` and commit the three files in `data`.

### Change the recognition model

1. Change `MODEL` in `recognition/assets.mjs`, and its source and SHA-256 in
   `recognition/stage.mjs`.
2. Change the text encoder in `recognition/embed.mjs` to the one of the same model.
3. Run `just embed`.
4. Measure the thresholds in `crates/garden/src/recognition.rs` again. They hold for one model.

### Release a version

1. Raise `version` under `[workspace.package]` in `Cargo.toml`, run `just build`, and commit
   `Cargo.toml` and `Cargo.lock`.
2. Tag the commit with that version, for example `git tag v0.3.0`, and push the tag.

CI publishes the package once every check passes. The live site changes when
`martinjlowm/aws` pins the new version.

### Host the app

1. Add the package from a release as a dependency.
2. Serve the files in `dist` over HTTPS, with `index.html` at the root.
3. Serve `/config.json` beside them, as the reference section describes.
4. If you send a `Permissions-Policy` header, allow `camera=(self)` and `geolocation=(self)`.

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
| `crates/garden` | Plants, watering catalogue, recognition, calendar events and the sync plan, without I/O |
| `app` | The Leptos interface, the camera and Google |
| `recognition` | The worker that runs the model, and the script that embeds the plant names |
| `data/watering.json` | Watering intervals, written by `just data` |
| `data/plants.json`, `data/plants.i8` | The plants a photo can match and their embeddings, written by `just embed` |
| `.github/cdk` | The source of `.github/workflows` |

### What Verus proves

| Function | Property |
|---|---|
| `schedule::plan` | No plant is watered before the shortest gap of that day, or later than the first day it is due |
| | A visit takes every plant that is ready |
| | At least one plant is due on every visit, so none can move later |
| | Every plant that falls due by the horizon has a visit |
| `schedule::Gap::new` | Any interval of at least one day gives a valid gap, never longer than the interval |
| `chunks::split`, `chunks::join` | Joining the parts restores the bytes, and each part fits a property |
| `reconcile::reconcile` | Each existing event is either reused or deleted, never both |
| `revisions::newest` | The result is the highest revision |
| `revisions::resolve` | A change that exists on one side only is never discarded |

Serde, the browser and Google Calendar are outside the proofs. Tests cover the shipped data, Serde
and the solar energy, through `just test`.

### Where data lives

| Data | Place | Lifetime |
|---|---|---|
| Plants, settings with the latitude, name and email address | `localStorage` | Until the browser data is cleared |
| Photo thumbnails | `localStorage` | The same. The calendar does not hold them |
| Google access token | `sessionStorage` | Until the tab closes or the token expires |
| Plants and settings | Every scheduled event | Until the event is deleted |

### Google scopes

| Scope | Use |
|---|---|
| `openid`, `email`, `profile` | Show who is signed in, and detect a change of account |
| `calendar.app.created` | Create the Waterline calendar and its events. No other calendar is reachable |
| `calendar.calendarlist.readonly` | Find the Waterline calendar after the browser is cleared |

### The release package

`waterline-<version>.tgz` is an npm package named `@martinjlowm/waterline`. Its `dist`
directory holds the page, the WebAssembly, the styles, the fonts, the watering data and the
recognition model.

| Files in `dist` | Caching |
|---|---|
| `index.html`, `favicon.svg`, `watering.json`, `plants.json`, `plants.i8`, `recognise.mjs`, `recognition-assets.mjs` | Check on every load. The names stay when the content changes |
| Every other file | Keep for good. The name changes with the content |

### `/config.json`

| Field | Value | While it is empty or missing |
|---|---|---|
| `googleClientId` | The OAuth client ID | Sign-in is off. Plants stay in the browser |

The page downloads this file, so the value is public. `just serve` writes it from
`WATERLINE_GOOGLE_CLIENT_ID` in `.env`.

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

A plant is due on the first day when the days since its last watering reach the interval of that
day. A plan made in winter therefore uses shorter intervals as spring comes closer.

A plan waits until some plant is due, then waters every plant that is ready. The
"Water early to save a trip" setting decides how early a plant is ready. The proofs bound every
gap. They do not claim that the number of visits is the smallest possible.

### Why the interval follows the sun

A plant drinks more when it gets more light. The watering data has one interval for each season,
but a season says little without a place. In December, the sun can deliver 4 MJ/m² a day in
Copenhagen, 12 in Rome and 35 in Singapore. The app calculates that energy from the date and the
latitude, with the equations of
[FAO paper 56](https://www.fao.org/4/x0490e/x0490e07.htm). They combine the length of the day with
the angle of the sun.

The energy of a day selects an interval between those of the data. The middle of each season at
40° north has exactly the interval of that season, and the days between them change gradually. The
data names no climate, so 40° is an assumption. Outside the range of energies at 40°, the
interval of winter or summer holds.

The browser supplies the latitude if the person agrees. Longitude adds nothing to a daily total,
so the app drops it. It rounds the latitude to a degree, because every event in the calendar
carries it. Without a location, the app uses 40° in the hemisphere that the settings name.

The energy ignores clouds, windows, lamps and heating. "Soil still moist" and
"Soil was dry" correct for those.

### Why photos are recognised in the browser

A recognition service needs a key, a cost limit and a server that holds both. A model in the page
needs none of them, and the photo stays on the device. The price is a download of 104 MB before
the first photo, and lower accuracy than a large model gives.

The model is BioCLIP with int8 weights. It compares a photo with the names of the plants in the
watering data, so every answer has a watering interval. The figures come from 100 photos of
potted plants that iNaturalist users published in 2026, two for each of 50 houseplants. The right
plant was first for 61 of them in Chrome, and among the four choices for 76. The app
therefore offers four choices and a search, and never decides alone.

Two other models were measured or considered. BioCLIP 2.5 Mobile is 24 MB, but it knows only 8 of
those 50 houseplants. BioCLIP 2 is about 308 MB, which is too large for a phone.

### Why the watering data is bundled

The live services were a poor fit. Perenual limits its free tier to 100 requests a day,
Trefle has no watering advice, and OpenFarm shut down. Plantfolio Common Plants has intervals
in days for each season. Its authors are not horticulturists, so the interval is a starting
point. Two reports fit it to your home.

"Soil still moist" makes the interval reach two days past today. "Soil was dry" makes it end the day
before today. Each report stretches or shrinks the intervals of the whole year by the same factor.
A fixed number of days would go wrong there. A cactus that waits 90 days in winter and 14 in summer
would lose its whole summer interval to a winter report of 30 days.

A dry report on a plant that was watered late changes nothing, because the delay explains the dry
soil. One dry report takes at most half of the interval, so a wrong tap does limited harm. No
interval grows past 120 days.

---

## Licences

The code is MIT. `data/watering.json` is an adaptation of
[Plantfolio Common Plants](https://github.com/Luminoid/plantfolio-common-plants) by Luminoid,
under CC BY-NC-SA 4.0. That licence forbids commercial use. `data/trim.mjs` is the adaptation.
`data/plants.json` and `data/plants.i8` derive from it, under the same licence.

[BioCLIP](https://huggingface.co/imageomics/bioclip) and ONNX Runtime Web are MIT. Their notices
are in `recognition/LICENSE-third-party`.
