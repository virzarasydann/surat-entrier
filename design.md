# Design System Specification (`design.md`)

> Extracted from `screenshotDesign.png` via `antislop-pixel` (`shots.py` PREFLIGHT PASS, `measure.py`, `spec.py`) and adapted as the color + clean-layout specification for SuratEntrier (`eframe` / `egui` desktop app).

## 1. Source & Canvas (Measured)
- **Mode:** Screenshot (single partial top/hero capture)
- **Source:** `screenshotDesign.png` (`1319x609` device px)
- **CSS Viewport:** `1055x487` CSS px @ `dsf 1.25`
- **Excluded artifact:** `x=1307..1319`, `#424242` (12px OS browser scrollbar strip; excluded from palette)
- **Direction scope:** Color system + clean, airy editorial layout applied to SuratEntrier desktop app (`ENERGY 2 / RHYTHM 2 / MOTION 1`).

## 2. Measured Reference Palette (`screenshotDesign.png`)
| Reference Hex | Pixel Count (`.antislop-pixel/spec_data.json`) | Measured Region | Role in SuratEntrier |
|---|---|---|---|
| `#F3F3E9` | 401,416 px (52.4%) | Full canvas `(0, 0, 1307x609)` | Warm editorial cream canvas (`canvas_bg`) |
| `#FEFEFE` | 210,057 px (26.9%) | Center white island `(285, 73, 681x536)` | Crisp elevated white cards & panels (`panel_bg`) |
| `#E33529` / `#E7402B` | 78,694 + 5,103 px (12.2%) | Top-right CTA `(1158, 0, 120x54)`, display headline, nav links | Signature vermilion accent (WCAG AA tuned: `#D12B20` CTA fill, `#C8271D` editorial text) |
| `#1D1D1D` | 5,573 px (2.0%) | Brush ink linework `(590, 220)` | Primary body ink (`text_primary`) and keyboard focus ring (`focus_ring`) |

## 3. Applied Theme Tokens & WCAG AA Contrast (44/44 PASS)

### Light Mode (Default: Editorial Cream, Vermilion & Ink)
| Token | Hex | Usage | Contrast Verified |
|---|---|---|---|
| `canvas_bg` | `#F3F3E9` | Window background, open top bar | Base surface |
| `panel_bg` | `#FEFEFE` | Clean white content cards & table body | Tonal separation on `#F3F3E9` |
| `header_bg` | `#EAE8DC` | Calm parchment table header, PDF mat, secondary button fill | Subtle tonal step from cream |
| `row_alt_bg` | `#FAF9F3` | Soft alternating row tint | Subtle zebra striping |
| `row_selected_bg` | `#FCE8E5` | Selected row blush-vermilion wash | `#1D1D1D` text = `14.30:1` |
| `card_border` | `#D6D3C7` | Airy 1px hairline around passive white cards & header divider | Passive decorative framing |
| `border` | `#767267` | Interactive inputs, checkboxes, secondary button strokes | `4.76:1` on `#FEFEFE`, `3.90:1` on `#EAE8DC` (>= 3.0) |
| `text_primary` | `#1D1D1D` | Body text, table values, active nav link | `15.10:1` on `#F3F3E9`, `16.71:1` on `#FEFEFE` |
| `text_secondary` | `#4F4D46` | Metadata, filenames, helper descriptions | `7.58:1` on `#F3F3E9`, `8.39:1` on `#FEFEFE` |
| `accent` / `accent_hover` | `#D12B20` / `#B52218` | Primary CTA fill (`+ UPLOAD SURAT`, `CATAT KE EXCEL`, `EXPORT WORD`) | `#FFFFFF` text = `5.15:1` / `6.55:1` |
| `brand_title` | `#C8271D` | Wordmark (`SURAT ENTRIER`), nav links, condensed section headings | `5.00:1` on `#F3F3E9`, `5.53:1` on `#FEFEFE` |
| `focus_ring` | `#1D1D1D` | Active/keyboard focus indicator | `16.71:1` on `#FEFEFE` |
| `yellow_*` | `#FEF0B8` / `#9A5B04` / `#5C3404` | Pending validation & ambiguous date highlight | Text `9.43:1`, border `5.38:1` |
| `red_*` | `#FCE4E4` / `#991B1B` / `#7A1414` | Mismatch, scan-only PDF warning, missing required field | Text `8.96:1`, border `8.24:1` |
| `ok_*` | `#DCFCE7` / `#15803D` / `#14532D` | Confirmed valid field & success feedback | Text `8.30:1`, border `4.97:1` |

### Dark Mode (Warm Charcoal Ink, Cream & Coral-Vermilion)
| Token | Hex | Usage | Contrast Verified |
|---|---|---|---|
| `canvas_bg` / `panel_bg` / `header_bg` | `#151412` / `#1F1D1A` / `#2A2723` | Warm dark ink surfaces | Base dark stack |
| `row_alt_bg` / `row_selected_bg` | `#1A1816` / `#4A1D19` | Zebra & selected row tint | `#F5F3EA` text = `15.93:1` / `12.76:1` |
| `card_border` / `border` | `#35322C` / `#858074` | Passive card hairline / interactive control borders | Interactive `>= 3.78:1` (>= 3.0) |
| `text_primary` / `text_secondary` | `#F5F3EA` / `#BDB8A9` | Warm cream primary & secondary ink | `>= 7.50:1` across all dark surfaces |
| `accent` / `brand_title` / `focus_ring` | `#D12B20` / `#FF6B5E` / `#FF6B5E` | Vermilion CTA (`5.15:1` white) & coral-vermilion headings | `>= 6.02:1` on `#1F1D1A` / `#151412` |

## 4. Typography (Bundled SIL-OFL Single-Binary Fonts)
Measured visual voice from `screenshotDesign.png`: heavy condensed grotesque uppercase display (`A TIRED DOG IS A HAPPY DOG!`, `DON'T BOARD ME`) paired with clean bold sans navigation and crisp CTA label (`BOOK NOW`).

| Role | Bundled Font (`assets/fonts/`) | Size | Treatment |
|---|---|---|---|
| Display / Wordmark / Empty Hero | `BarlowCondensed-ExtraBold.ttf` (SIL OFL 1.1) | `44px` hero, `26px` wordmark, `16px` section titles | Uppercase, vermilion `#C8271D` / ink `#1D1D1D` |
| Nav / Table Headers / Buttons | `LiberationSans-Bold.ttf` (SIL OFL 1.1) | `12.5px` CTA & nav, `11px` table headers & chips | Crisp uppercase nav/CTAs, clean mixed-case secondary controls |
| Body / Table Data / Inputs | `LiberationSans-Regular.ttf` (SIL OFL 1.1) | `13px-14px` body, `11.5px-12.5px` dense cells | High-legibility neo-grotesque |
| Document Codes & Dates | Built-in `Hack` monospace | `11.5px-12.5px` | Used only on Nomor Surat, Tanggal Masuk, and page counters |

## 5. Clean Layout, Spacing & Radius Hierarchy
- **Zero heavy wireframe cages:** Passive cards (`#FEFEFE` on `#F3F3E9`) rely on crisp tonal contrast + airy `1px` soft warm-sand hairline (`#D6D3C7`), matching the clean openness of `screenshotDesign.png`.
- **Intentional radius scale (R-11):**
  - `12px`: Primary vermilion CTA buttons (echoing the measured `120x54` rounded `BOOK NOW` button in `screenshotDesign.png`)
  - `10px`: White content cards (`editorial_card`)
  - `8px`: Secondary parchment buttons (`secondary_button`)
  - `4px`: Inputs, checkboxes, and compact validation status chips
- **Top header composition:** Sits seamlessly on `#F3F3E9` cream (`20px x 12px` padding), subtle `1px` bottom hairline, wordmark + `"made by virzarasydan"` left, flat uppercase vermilion step links center (active step underlined `3px` in vermilion + ink weight), theme toggle + single `+ UPLOAD SURAT` vermilion CTA far right.
- **Workspace rhythm:** `18px x 14px` outer canvas margin, `12px` column gap between dual panes, `10px-12px` card padding, flush pane-width card alignment, pinned `#EAE8DC` parchment table headers, and unclipped bottom row editor.

## 6. States & Motion (`MOTION 1`)
- **#1 (`ref.png`):** Base static reference (`scroll_y = 0.0`).
- **Interactive feedback:** Instant hover/active border & background transitions only; zero continuous loops or decorative animations.
- **Required states (R-27):** Editorial empty states (Step 1 poster card + `"PDF TIDAK DITEMUKAN"`), loading indicator, separate yellow warning / red error / green success banners dismissible via `Escape` or `Tutup`.
