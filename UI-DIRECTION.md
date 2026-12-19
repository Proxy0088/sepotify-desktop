# Desktop UI direction

Mode: Operate. Scope: desktop UI only; Android, search providers, resolution and persistence APIs remain unchanged.

## Direction contract

THESIS: A music collection presented like a record sleeve, with artwork leading and controls staying familiar.

OWN-WORLD: Warm black, mustard yellow and ivory; Ubuntu and Vazirmatn; thin icons, compact playlist navigation, quiet dividers.

STORY: Browse a featured selection, explore artists and records, and keep playback within reach. Use actual library metadata and cover art, without invented biographies or popularity claims.

FIRST VIEWPORT: Compact left sidebar; artwork and oversized artist name beside a track list on Home. Artist uses a dark artwork header over an ivory track sheet. Discover uses a diagonal black/ivory split and a vinyl record. Playback spans the bottom.

FORM: seed: none (pinned). User: “میخوام دقیقا مثل اینا در بیاری”. References: home and slide bar on left.webp, artis artis ui.webp, discover page.jpg.

FINISH: "unreviewed and undocumented is unfinished; this build ends with the finish review, the verdict, DESIGN.md, and every shipping raster carrying its provenance".

Current delivery: isolated React/Vite prototype under `desktop/prototype/`, per the user's later request to review a lightweight version before a native rewrite. The application and mobile UI remain unchanged. After visual approval, rebuild the desktop UI using the actual local rust-glass framework while preserving music core APIs. Browser backdrop filters in this preview are a simulation, not rust-glass rendering.

Login is a UI prototype approved by the user, with email validation, an explicitly labeled inbox preview, edit-email and guest paths. No email is sent and no authentication is asserted. React Bits Pro key is absent; the licensed Auth 5 block is not installed. ImageTrail behavior is adapted from the user-supplied source to React with native Web Animations to avoid another dependency in the preview.
