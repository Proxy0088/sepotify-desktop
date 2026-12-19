# Sepotify desktop design preview

An isolated, disposable visual prototype for review before rebuilding the desktop UI with the local `rust-glass` framework. Does not connect to music search, playback services, storage or authentication. No mobile code is imported or changed.

From this directory:

```powershell
npm run dev
```

Open http://127.0.0.1:3001/. Dependencies come from the existing repository's `node_modules`. `npm run build` verifies and bundles the prototype. The preview has no new runtime packages and does not use the root Vite configuration or its backend proxies.

## Review

- Home: yellow artist portrait, left playlist sidebar and floating glass player.
- Artists: directory view; choosing an artist (including a search suggestion) opens the wide photo header and tracks sheet in the same dark material system as Home.
- Explore: left-aligned search with track/artist suggestions, large sample track rows, smaller record player, artwork-driven backdrop, minimal metadata inspector and expandable demo lyrics.
- Record focus mode: click the disc to hide the sidebar, search, result list, queue and inspector. Animated original demo lyrics appear below it. Back, Escape or another disc click exits.
- Sidebar: restored to the attached left layout in review round 3, with hide/restore controls retained. The app has no decorative outer frame; review controls remain outside it.
- Sign in: original form inspired by the requested magic-link flow, with validation, inbox preview, change-email and guest paths. The licensed React Bits Auth 5 block is not included because no license key is available, as agreed with the user.
- Controls: simulated play/pause, seek, skip, volume, like, follow, repeat, shuffle, preview queue and create playlist. State resets on reload.
- Keyboard: Ctrl/Cmd+K focuses search; Ctrl/Cmd+, opens settings; Escape closes overlays; Space toggles simulated playback outside input/button focus.
- Settings: light appearance and Persian UI labels. Desktop layout is the review target; Persian copy does not yet implement a full native RTL layout.

All track metadata, follower/playlist quantities and artwork associations are sample content for design review. The generated artist portraits do not identify the named artists. The playback timer is a simulation; no audio is played. No email is sent. No data leaves this app through forms. Artwork URLs load from Unsplash.

## Glass implementation

The player now floats 18px above the bottom in a borderless capsule. `RefractiveGlass.jsx` generates a capsule displacement map and applies an SVG backdrop filter, bending the actual content behind its curved edges. Foreground playback controls remain sharp. A translucent fallback is used before the filter initializes or where URL backdrop filters are unsupported. Other preview surfaces retain ordinary translucent materials.

This browser implementation is **not the native rust-glass renderer**. The intended native implementation uses the local `rust-glass-0.4.0/rust-glass-0.4.0` crate: REGULAR/CLEAR controls and THICK panels, with refraction, dispersion and spring behavior. No native migration is included before visual approval.

## Assets and provenance

- `assets/yellow-portrait.png`: generated with the built-in imagegen tool. Prompt: editorial square photograph, fictional female singer in left-facing profile, braided ponytail, dark yellow duotone skin, flat golden yellow background, no text or UI.
- `assets/artist-banner.png`: generated with the built-in imagegen tool. Prompt: wide editorial photo, fictional Latin musician with bleached buzzcut and sunglasses on the right, dark knitted shirt, black negative space on the left, no text or UI.
- Other cover thumbnails: Unsplash photography URLs listed in `main.jsx`; illustrative, not original album covers.
- Font files: copied from the existing desktop UI assets.
- Login trail (review round 2): `MusicPixelTrail.jsx`, a lightweight Canvas2D adapter of the user-supplied PixelTrail model. Uses a 50-cell grid, 500ms lifetime and interpolated pointer positions. The three stamps are music notes, a record and headphones; no purple pixels or image trail remain. Respects reduced motion and stops rendering once the trail expires. This is an adaptation, not the original WebGL shader.

The supplied UI reference images were used as visual references and are not shipped as flattened UI screenshots.
