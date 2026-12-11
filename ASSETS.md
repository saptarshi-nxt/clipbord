# Asset record

All five requested source PNG assets were produced with the built-in image-generation tool and copied into `assets/`. They use real alpha transparency. `scripts/prepare-assets.mjs` resizes the illustrations to their requested dimensions without cropping and creates the two tray states.

- `icon.png`: 1024 × 1024 tactile macOS-style icon used by the frontend and Tauri icon generation.
- `empty-history.png`: 800 × 600 empty clipboard illustration.
- `empty-folder.png`: 800 × 600 open folder / magnifying-glass illustration.
- `welcome.png`: 1200 × 800 copied items flowing into folders.
- `locked.png`: 800 × 600 padlock and clipboard illustration.

## Final icon prompt

Design one exceptional polished macOS-style 3D app icon for Clipbord, a smart clipboard history app. A complete rounded-square squircle app tile in deep midnight charcoal #161820, front-facing orthographic with softly bevelled edges, centred on a transparent background. Inside the tile a tactile lilac/violet clipboard, slightly rotated counterclockwise 8 degrees, with a small integrated pill-shaped violet clipboard clip across its top. The board has softly rounded corners and looks like premium softly moulded satin resin, not chrome or metal. Two ivory paper slips sit neatly on the board, slightly fanned; front paper has only three short recessed dark violet horizontal strokes and a tiny violet folded bottom corner. Behind it a small saturated periwinkle copy slip peeks out to convey saved clipboard history. Subtle dimensional depth, soft occlusion and diffuse studio lighting from upper left. Restrained lilac highlights and deep violet side surfaces. Clear chunky silhouette at 32 pixels. Tile fills 86 percent of a 1024 × 1024 canvas. No letters, text, C shape, cut-out holes, checkmark, glow, neon, glitter, busy scene, exaggerated perspective or floating decorative objects. Genuine alpha transparency outside the tile.

## Illustration prompts

Empty history: soft minimal flat empty clipboard with dotted outline and a small floating copy icon, violet and slate-grey palette, lots of negative space, friendly modern SaaS illustration, transparent, no text.

Empty folder: soft minimal flat illustration of an open empty folder with a small magnifying glass beside it, violet and slate-grey palette, transparent, modern SaaS style, no text, lots of negative space.

Welcome: modern minimal flat illustration; copied link, code, landscape image and paper text cards flow along a curved path into organised violet and teal folders. Clean geometric shapes, violet/indigo/teal, lots of negative space, no text or letters, transparent background.

Locked: minimal flat padlock over a clipboard, violet and slate with restrained lavender highlights, modern SaaS style, lots of negative space, transparent, no text.

## Windows icon generation

`npm run tauri icon assets/icon.png` creates the ICO and Tauri PNG sizes in `src-tauri/icons/`. Earlier local drafts and development screenshots are excluded from the public source tree.
